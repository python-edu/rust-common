mod folder_picker;
use eframe::egui;
use rust_common_filesystem as fs_provider;
use rust_common_search::{CandidateCorpus,Mode,Settings};
use rust_common_test_lab::{datasets::{self, Kind, KINDS, SIZES}, default_report_dir, mode_name, run_with_corpus, word_data, session::SessionLog, summarize, Run, RunInput, MODES, STANDARD_REPEATS};
use serde::Serialize;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc}, thread, time::{Duration, Instant}};

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Source {
    Synthetic { size: usize },
    Real { #[serde(serialize_with = "serialize_path")] root: PathBuf, revision: u64, skip_noise:bool },
}

fn serialize_path<S: serde::Serializer>(path: &PathBuf, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&path.to_string_lossy())
}

struct Request {
    id: u64,
    kind: Kind,
    source: Source,
    mode: Mode,
    query: String,
    standard: bool,
    page:Option<(usize,usize)>,
    cancel: Arc<AtomicBool>,
    scan_cancel: Arc<AtomicBool>,
    scan_options:fs_provider::ScanOptions,
}

enum Event {
    Progress(u64, String),
    Scan(u64, Value),
    Index(u64,usize,f64,usize),
    Error(u64, String),
    Result(u64, Source, Option<Value>, Run),
    Preview(u64, usize, Vec<String>),
    Comparison(u64, Mode, String, Vec<rust_common_test_lab::comparison::ExternalRun>),
    ComparisonTools(Value),
    Done(u64),
}

struct Corpus {
    kind: Kind,
    source: Source,
    values: CandidateCorpus,
    bytes: usize,
    scan: Option<Value>,
    word_meta: Option<Vec<rust_common_words::WordMeta>>,
    comparison: rust_common_test_lab::comparison::ComparisonCorpus,
}

fn worker(rx: mpsc::Receiver<Request>, tx: mpsc::Sender<Event>, ctx: egui::Context) {
    let mut corpus: Option<Corpus> = None;
    let send = |event| { let _ = tx.send(event); ctx.request_repaint(); };
    let tools=rust_common_test_lab::comparison::Tools::detect();
    send(Event::ComparisonTools(tools.versions()));
    // Read once per window, not per keystroke. Standard tests ignore local
    // overrides so results stay comparable between machines.
    let config=match rust_common_test_lab::filesystem_config_path(){
        Some(path)=>match std::fs::read_to_string(path){
            Ok(text)=>Ok(text),
            Err(error) if error.kind()==std::io::ErrorKind::NotFound=>Ok(String::new()),
            Err(error)=>Err(error.to_string()),
        },
        None=>Ok(String::new()),
    };
    while let Ok(req) = rx.recv() {
        if req.cancel.load(Ordering::Relaxed) { send(Event::Done(req.id)); continue; }
        let settings=if req.standard{None}else{
            let value=config.as_ref().map_err(|e|e.to_string()).and_then(|text|
                {
                    let mut defaults=Settings::preset(req.kind.profile());
                    if matches!(req.kind,Kind::Files|Kind::Directories){defaults.limit=Settings::MAX_LIMIT;}
                    Settings::from_toml(text,defaults).map_err(|e|e.to_string())
                });
            match value{
                Ok(settings) if settings.profile==req.kind.profile()=>Some(settings),
                Ok(_)=>{send(Event::Error(req.id,"Profil wynika z wybranej kategorii; usuń search.profile z TOML laboratorium".into()));send(Event::Done(req.id));continue;}
                Err(error)=>{send(Event::Error(req.id,error));send(Event::Done(req.id));continue;}
            }
        };
        let mut build_ms = None;
        if !corpus.as_ref().is_some_and(|c| c.kind == req.kind && c.source == req.source) {
            drop(corpus.take());
            let start = Instant::now();
            let (values, scan, word_meta) = match &req.source {
                Source::Synthetic { size } => {
                    send(Event::Progress(req.id, "Przygotowywanie danych…".into()));
                    if req.kind==Kind::Words {
                        let data=word_data::synthetic(*size);
                        (data.values,Some(data.info),Some(data.meta))
                    } else {(datasets::generate(req.kind, *size), None,None)}
                }
                Source::Real { root,.. } => {
                    send(Event::Progress(req.id, format!("Skanowanie: {}", root.display())));
                    if req.kind==Kind::Words {
                        match word_data::project(root,&req.scan_cancel){
                            Ok(data)=>{
                                send(Event::Scan(req.id,data.info.clone()));
                                (data.values,Some(data.info),Some(data.meta))
                            }
                            Err(fs_provider::ScanError::Cancelled)=>{send(Event::Done(req.id));continue;}
                            Err(fs_provider::ScanError::Io(e))=>{
                                send(Event::Error(req.id,format!("Nie można zindeksować projektu: {e}")));
                                send(Event::Done(req.id));continue;
                            }
                        }
                    } else {
                    let kind = if req.kind == Kind::Directories { fs_provider::Kind::Directories } else { fs_provider::Kind::Files };
                    let limits = fs_provider::Limits::default();
                    let options=&req.scan_options;
                    match fs_provider::scan_with_options(root, kind, limits, options, &req.scan_cancel) {
                        Ok(scan) => {
                            let s = &scan.stats;
                            let info = json!({
                                "root": scan.root.to_string_lossy(), "visited":s.visited,
                                "candidates":s.candidates,"candidate_bytes":s.candidate_bytes,
                                "inaccessible":s.inaccessible,"symlinks_skipped":s.symlinks,
                                "excluded_dirs":s.excluded_dirs,"optional_excluded_dirs":s.optional_excluded_dirs,"skip_technical_dirs":options.skip_technical_dirs,"excluded_dir_names":options.excluded_dir_names,"include_technical_dirs":options.include_technical_dirs,"mount_boundaries":s.mount_boundaries,
                                "non_unicode":s.non_unicode,"depth_skipped":s.depth_skipped,
                                "limit":s.limit,"scan_ms":start.elapsed().as_secs_f64()*1000.0,
                            });
                            send(Event::Scan(req.id, info.clone()));
                            (scan.values, Some(info),None)
                        }
                        Err(fs_provider::ScanError::Cancelled) => { send(Event::Done(req.id)); continue; }
                        Err(fs_provider::ScanError::Io(e)) => {
                            send(Event::Error(req.id, format!("Nie można przeskanować {}: {e}", root.display())));
                            send(Event::Done(req.id)); continue;
                        }
                    }
                    }
                }
            };
            let bytes = values.iter().map(String::len).sum();
            send(Event::Progress(req.id,"Przygotowywanie indeksu wyszukiwania…".into()));
            let index_start=Instant::now();
            let prepared=if let Some(meta)=word_meta.as_ref(){
                let ranking=meta.iter().map(|m|rust_common_search::CandidateMeta{priority:m.priority,frequency:m.frequency}).collect();
                CandidateCorpus::new_with_metadata(values,ranking,&req.scan_cancel)
            }else{CandidateCorpus::new_cancellable(values,&req.scan_cancel)};
            let values=match prepared{
                Ok(values)=>values,
                Err(_)=>{send(Event::Done(req.id));continue;}
            };
            send(Event::Index(req.id,values.values().len(),index_start.elapsed().as_secs_f64()*1000.0,values.index_bytes()));
            build_ms = Some(start.elapsed().as_secs_f64()*1000.0);
            send(Event::Progress(req.id,"Przygotowywanie porównania (jednorazowy katalog tymczasowy fd)…".into()));
            let comparison=tools.prepare(req.kind,values.values(),&req.scan_cancel);
            if req.scan_cancel.load(Ordering::Relaxed){send(Event::Done(req.id));continue;}
            corpus = Some(Corpus { kind:req.kind, source:req.source.clone(), values, bytes, scan, word_meta, comparison });
        }
        let corpus = corpus.as_ref().expect("prepared");
        let jobs: Vec<(&str, Mode, Option<&str>)> = if req.standard {
            datasets::standard_jobs(req.kind).into_iter().map(|(query,mode,target)|(query,mode,Some(target))).collect()
        } else { vec![(&req.query, req.mode, None)] };
        let count = jobs.len();
        for (i,(query, mode, target)) in jobs.into_iter().enumerate() {
            if req.cancel.load(Ordering::Relaxed) { break; }
            send(Event::Progress(req.id, format!("{}/{} · {} · {}", i+1, count, mode_name(mode), query)));
            let mut run=||{
                let input=RunInput {
                    settings,request_id:req.id, kind:req.kind, mode, query, target, standard:req.standard,
                    candidates:corpus.values.values(), candidate_bytes:corpus.bytes, dataset_build_ms:build_ms.take(),
                    repeats:if req.standard { STANDARD_REPEATS } else { 1 }, cancel:&req.cancel,
                };
                let result=if let Some((after,offset))=req.page{
                    rust_common_test_lab::run_next_page(input,corpus.word_meta.as_deref(),&corpus.values,after,offset)
                }else if !req.standard&&mode==Mode::Smart{
                    rust_common_test_lab::run_with_preview(input,corpus.word_meta.as_deref(),&corpus.values,&mut |results|{
                        send(Event::Preview(req.id,results.total_matches,results.hits.iter().take(50).map(|h|h.value.to_owned()).collect()));
                    })
                }else{run_with_corpus(input,corpus.word_meta.as_deref(),&corpus.values)};
                match result {
                    Ok(result) => {
                        send(Event::Result(req.id, req.source.clone(), corpus.scan.clone(), result));
                        true
                    },
                    Err(rust_common_test_lab::RunError::InvalidQuery(message)) => {send(Event::Error(req.id,message));false},
                    Err(rust_common_test_lab::RunError::Cancelled) => false,
                }
            };
            // Every interactive query is compared, regardless of selected
            // mode. For the standard suite only Smart is compared: the other
            // modes would rerun identical native queries six times.
            let ok=if req.page.is_none()&&(!req.standard||mode==Mode::Smart){
                let (ok,mut comparison)=corpus.comparison.parallel(corpus.values.values(),req.kind,query,target,&req.cancel,run);
                if req.standard{comparison.push(rust_common_test_lab::comparison::legacy_baseline(corpus.values.values(),req.kind,query,target,&req.cancel));}
                send(Event::Comparison(req.id,mode,query.to_owned(),comparison));
                ok
            }else{run()};
            if req.cancel.load(Ordering::Relaxed)||!ok{break;}
        }
        send(Event::Done(req.id));
    }
}

struct History {
    run: Run,
    source: Source,
    scan: Option<Value>,
}

struct Lab {
    kind: Kind,
    size: usize,
    mode: Mode,
    query: String,
    real: bool,
    skip_noise:bool,
    scan_options:fs_provider::ScanOptions,
    config_error:Option<String>,
    root: PathBuf,
    root_draft: String,
    roots: Vec<fs_provider::RootChoice>,
    picker: folder_picker::FolderPicker,
    revision: u64,
    scan_cancel: Arc<AtomicBool>,
    notes: String,
    log: Option<SessionLog>,
    log_status: String,
    progress: String,
    history: Vec<History>,
    selected: Option<usize>,
    preview:Option<(usize,Vec<String>)>,
    pending: bool,
    dirty_at: Option<Instant>,
    id: u64,
    cancel: Arc<AtomicBool>,
    tx: Option<mpsc::Sender<Request>>,
    worker: Option<thread::JoinHandle<()>>,
    rx: mpsc::Receiver<Event>,
}

impl Lab {
    fn new(ctx: egui::Context) -> Self {
        let (tx, requests) = mpsc::channel();
        let (events, rx) = mpsc::channel();
        let picker=folder_picker::FolderPicker::new(ctx.clone());
        let worker=thread::spawn(move || worker(requests, events, ctx));
        let root = fs_provider::home_dir().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
        let (log, log_status) = match SessionLog::create(&default_report_dir()) {
            Ok(log) => {
                let message = format!("Autozapis: {}", log.path().display());
                (Some(log), message)
            }
            Err(e) => (None, format!("BŁĄD autozapisu: {e}")),
        };
        let (scan_options,config_path,config_error)=rust_common_test_lab::load_filesystem_options();
        let mut lab = Self {
            kind:Kind::Files,size:100,mode:Mode::Smart,query:"config".into(),
            real:false,skip_noise:scan_options.skip_technical_dirs,scan_options,config_error,root_draft:root.to_string_lossy().into_owned(),root,
            roots:fs_provider::roots(),picker,revision:0,scan_cancel:Arc::new(AtomicBool::new(false)),
            notes:String::new(),log,log_status,progress:String::new(),history:Vec::new(),
            selected:None,preview:None,pending:false,dirty_at:Some(Instant::now()),id:0,
            cancel:Arc::new(AtomicBool::new(false)),tx:Some(tx),worker:Some(worker),rx,
        };
        let config_event=json!({
            "path":config_path.map(|p|p.to_string_lossy().into_owned()),
            "error":lab.config_error,"skip_technical_dirs":lab.scan_options.skip_technical_dirs,
            "excluded_dir_names":lab.scan_options.excluded_dir_names,
            "include_technical_dirs":lab.scan_options.include_technical_dirs
        });
        lab.record("filesystem_config",&config_event);
        lab.log_controls("initial_controls");
        lab
    }
    fn source(&self) -> Source {
        if self.real { Source::Real { root:self.root.clone(), revision:self.revision,skip_noise:self.skip_noise } }
        else { Source::Synthetic { size:self.size } }
    }
    fn record(&mut self, event:&str, data:&impl Serialize) {
        if let Some(log) = self.log.as_mut() {
            if let Err(e) = log.event(event,data) {
                self.log_status = format!("BŁĄD autozapisu ({}): {e}", log.path().display());
                // Avoid corrupting a partially written final line.
                self.log = None;
            }
        }
    }
    fn log_controls(&mut self, event:&str) {
        let data = json!({"kind":self.kind.id(),"source":self.source(),"root_draft":(if self.real { Some(self.root_draft.as_str()) } else { None }),
            "mode":mode_name(self.mode),"query":self.query});
        self.record(event,&data);
    }
    fn stop_query(&mut self) {
        if self.pending { self.record("cancel_requested",&json!({"request_id":self.id})); }
        self.cancel.store(true,Ordering::Relaxed);
        self.id += 1;
        self.pending=false;
        self.preview=None;
        self.dirty_at=None;
    }
    fn invalidate_scan(&mut self) {
        self.scan_cancel.store(true,Ordering::Relaxed);
        self.scan_cancel=Arc::new(AtomicBool::new(false));
        self.revision+=1;
    }
    fn changed(&mut self) {
        self.stop_query();
        self.selected=None;
        self.dirty_at=Some(Instant::now());
        self.progress="Oczekiwanie na zapytanie…".into();
        self.log_controls("controls_changed");
    }
    fn start(&mut self,standard:bool) {self.start_page(standard,None);}
    fn start_page(&mut self,standard:bool,page:Option<(usize,usize)>) {
        self.stop_query();
        self.selected=None;
        if self.real && self.query.trim().is_empty() {
            self.progress="Wpisz zapytanie, aby przeszukać katalog.".into();
            return;
        }
        self.cancel=Arc::new(AtomicBool::new(false));
        self.pending=true;
        self.progress="Wyszukiwanie…".into();
        let source=self.source();
        self.record("search_requested",&json!({"request_id":self.id,"source":source,
            "kind":self.kind.id(),"mode":mode_name(self.mode),"query":self.query,"standard":standard,"page":page}));
        let mut scan_options=self.scan_options.clone();
        scan_options.skip_technical_dirs=self.skip_noise;
        if self.tx.as_ref().expect("active worker").send(Request{id:self.id,kind:self.kind,source,mode:self.mode,
            query:self.query.clone(),standard,page,cancel:self.cancel.clone(),scan_cancel:self.scan_cancel.clone(),scan_options}).is_err() {
            self.pending=false;
            self.progress="Błąd: worker zakończył działanie.".into();
        }
    }
    fn poll(&mut self) {
        while let Ok(event)=self.rx.try_recv() {
            match event {
                Event::Progress(id,text) if id==self.id => self.progress=text,
                Event::Scan(id,info) => { self.record("scan_completed",&json!({"request_id":id,"scan":info})); }
                Event::Index(id,count,ms,bytes)=>{self.record("corpus_index",&json!({"request_id":id,"candidates":count,"index_prepare_ms":ms,"index_bytes_approx":bytes}));}
                Event::Error(id,text) => {
                    self.record("search_error",&json!({"request_id":id,"message":text}));
                    if id==self.id { self.progress=text; self.pending=false; }
                }
                Event::Preview(id,count,rows)=>{
                    self.record("search_preview",&json!({"request_id":id,"provisional_matches":count,"top_hits":rows}));
                    if id==self.id{self.preview=Some((count,rows));}
                }
                Event::Result(id,source,scan,run) => {
                    self.record("search_result",&json!({"source":source,"scan":scan,"run":run}));
                    // Preserve only the newest expanded list; past searches
                    // retain their logged top 50 and matching statistics.
                    for h in &mut self.history{h.run.display_hits=Vec::new();}
                    self.history.push(History{run,source,scan});
                    if id==self.id { self.preview=None;self.selected=Some(self.history.len()-1); self.progress=if self.history.last().unwrap().run.page_start>0{"Następna strona gotowa.".into()}else{"Wynik rust-common; oczekiwanie na porównanie…".into()}; }
                }
                Event::Comparison(id,mode,query,comparisons) => {
                    self.record("comparison_result",&json!({"request_id":id,"mode":mode_name(mode),"query":query,"comparisons":comparisons,
                        "timing_context":"concurrent_native_processes; includes spawn and I/O; fd mirror setup separate"}));
                    if let Some(h)=self.history.iter_mut().rev().find(|h|h.run.request_id==id&&h.run.query==query&&h.run.mode==mode_name(mode)){
                        h.run.comparisons=comparisons;
                    }
                }
                Event::ComparisonTools(versions)=>{self.record("comparison_tools",&versions);}
                Event::Done(id) => {
                    self.record("request_done",&json!({"request_id":id}));
                    if id==self.id && self.pending { self.pending=false; self.progress="Zakończono.".into(); }
                }
                _=>{}
            }
        }
    }
    fn close(&mut self,ctx:&egui::Context) {
        self.stop_query();
        self.invalidate_scan();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        self.poll();
        self.stop_query();
        self.scan_cancel.store(true,Ordering::Relaxed);
        // Close the request channel, cancel and reap native children before
        // exiting; the private fd mirror is removed by the worker.
        self.tx.take();
        if let Some(worker)=self.worker.take(){let _=worker.join();}
        self.poll();
        let runs:Vec<_>=self.history.iter().map(|h|h.run.clone()).collect();
        self.record("session_end",&json!({"completed_searches":runs.len(),
            "notes":self.notes,"quality_summary":summarize(&runs),"comparison_summary":rust_common_test_lab::summarize_comparisons(&runs)}));
        if let Some(log)=&self.log { let _=log.sync(); }
    }
}

impl eframe::App for Lab {
    fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame) {
        self.poll();
        if ctx.input(|i|i.key_pressed(egui::Key::Escape)) {
            if self.picker.is_open(){self.picker.close();}
            else{self.close(ctx);return;}
        }
        if let Some(path)=self.picker.show(ctx,&self.roots,self.kind==Kind::Words){
            self.root=path;
            self.root_draft=self.root.to_string_lossy().into_owned();
            self.invalidate_scan();
            self.changed();
        }
        if let Some(at)=self.dirty_at {
            if at.elapsed()>=Duration::from_millis(180) { self.start(false); }
            else { ctx.request_repaint_after(Duration::from_millis(30)); }
        }
        egui::TopBottomPanel::top("controls").show(ctx,|ui|{
            ui.horizontal(|ui|{
                ui.heading("Search Test Lab");
                if ui.button("Zamknij (Esc)").clicked(){ self.close(ctx); }
            });
            if let Some(error)=&self.config_error {
                ui.colored_label(egui::Color32::RED,format!("Konfiguracja TOML: {error}. Użyto wartości domyślnych."));
            }
            let previous=(self.kind,self.size,self.mode,self.real);
            ui.horizontal_wrapped(|ui|{
                ui.label("Źródło:");
                ui.selectable_value(&mut self.real,false,"Dane testowe");
                ui.selectable_value(&mut self.real,true,"Prawdziwy katalog / dysk");
                if self.real && !matches!(self.kind,Kind::Files|Kind::Directories|Kind::Words) { self.kind=Kind::Files; }
                ui.label("Test:");
                egui::ComboBox::from_id_salt("kind").selected_text(self.kind.label()).show_ui(ui,|ui|{
                    for kind in KINDS {
                        if !self.real || matches!(kind,Kind::Files|Kind::Directories|Kind::Words) {
                            ui.selectable_value(&mut self.kind,kind,kind.label());
                        }
                    }
                });
                if !self.real {
                    ui.label("Dane:");
                    egui::ComboBox::from_id_salt("size").selected_text(self.size.to_string()).show_ui(ui,|ui|{
                        if self.kind==Kind::Words{
                            let full=datasets::full_dictionary_size();
                            ui.selectable_value(&mut self.size,full,format!("Pełny słownik ({full})"));
                        }
                        if matches!(self.kind,Kind::Commands|Kind::Extensions){
                            let full=self.kind.base().len();
                            ui.selectable_value(&mut self.size,full,format!("Pełny katalog ({full})"));
                        }
                        for size in SIZES { ui.selectable_value(&mut self.size,size,size.to_string()); }
                    });
                }
            });
            let mut root_changed=false;
            if self.real {
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Wybierz katalog…").clicked(){
                        self.stop_query();
                        self.invalidate_scan();
                        self.picker.open(self.root.clone());
                    }
                    let mut chosen=None;
                    egui::ComboBox::from_id_salt("root_choices").selected_text("Home / dyski / woluminy").show_ui(ui,|ui|{
                        for choice in &self.roots {
                            if ui.selectable_label(self.root==choice.path,&choice.label).clicked(){ chosen=Some(choice.path.clone()); }
                        }
                    });
                    if let Some(path)=chosen {
                        self.root=path;
                        self.root_draft=self.root.to_string_lossy().into_owned();
                        root_changed=true;
                    }
                    if ui.button("Odśwież dyski").clicked(){self.roots=fs_provider::roots();}
                    let response=ui.add(egui::TextEdit::singleline(&mut self.root_draft).hint_text("Ścieżka katalogu").desired_width(300.0));
                    if response.changed(){self.log_controls("root_edited");}
                    if ui.button("Użyj katalogu / odśwież").clicked() || (response.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter))) {
                        let draft=self.root_draft.trim();
                        if !draft.is_empty(){self.root=PathBuf::from(draft);root_changed=true;}
                    }
                });
                if self.kind!=Kind::Words && ui.checkbox(&mut self.skip_noise,"Pomiń cache i katalogi techniczne").on_hover_text(format!("Wykluczenia: {}; wyjątki TOML: {}",self.scan_options.excluded_dir_names.join(", "),self.scan_options.include_technical_dirs.join(", "))).changed(){root_changed=true;}
                if self.kind==Kind::Words {
                    ui.colored_label(egui::Color32::YELLOW,"Uzupełnianie: wybierz konkretny projekt. Czytamy ograniczoną liczbę plików tekstowych; raport zawiera znalezione słowa. Nie wybieraj poufnych projektów.");
                } else { ui.small("Raport zawiera wpisane zapytania i względne nazwy znalezionych plików. Nie odczytujemy zawartości."); }
            }
            if !self.real && (previous.0!=self.kind||previous.3!=self.real){
                if self.kind==Kind::Words{self.size=datasets::full_dictionary_size();}
                else if matches!(self.kind,Kind::Commands|Kind::Extensions){self.size=self.kind.base().len();}
                else if !SIZES.contains(&self.size){self.size=100;}
                self.picker.close();
            }
            if self.real && self.kind==Kind::Words && (previous.0!=self.kind||previous.3!=self.real){
                // Prompt for actual project instead of attempting a whole-home
                // word scan based on a previously selected file-search scope.
                self.query.clear();
                self.stop_query();
                self.picker.open(self.root.clone());
            }
            if previous.3!=self.real {
                self.query=if self.real{String::new()}else{self.kind.scenarios()[0].query.to_owned()};
            } else if previous.0!=self.kind && !self.real {
                self.query=self.kind.scenarios()[0].query.to_owned();
            }
            if root_changed || previous.3!=self.real || (self.real&&previous.0!=self.kind) {
                self.invalidate_scan();
            }
            ui.horizontal_wrapped(|ui|{
                ui.label("Tryb:");
                for mode in MODES{ui.selectable_value(&mut self.mode,mode,mode_name(mode));}
            });
            let edited=ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Zapytanie").desired_width(f32::INFINITY)).changed();
            if edited||root_changed||previous!=(self.kind,self.size,self.mode,self.real){self.changed();}
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(!self.real,egui::Button::new("Testy standardowe (wszystkie tryby)")).clicked(){self.start(true);}
                if ui.button("Powtórz zapytanie").clicked(){self.start(false);}
                if ui.add_enabled(self.pending||self.dirty_at.is_some(),egui::Button::new("Przerwij")).clicked(){
                    self.stop_query();self.invalidate_scan();self.progress="Przerwano.".into();
                }
                if self.pending{ui.spinner();}
                ui.label(&self.progress);
            });
        });
        egui::TopBottomPanel::bottom("report").show(ctx,|ui|{
            if self.log.is_none() {ui.colored_label(egui::Color32::RED,&self.log_status);}
            else {ui.label(&self.log_status);}
            if ui.add(egui::TextEdit::singleline(&mut self.notes).hint_text("Opcjonalne uwagi (autozapis)").desired_width(f32::INFINITY)).changed(){
                self.record("notes_changed",&json!({"notes":self.notes}));
            }
            ui.label(format!("Zakończone wyszukiwania: {}",self.history.len()));
        });
        let mut next_page=None;
        egui::CentralPanel::default().show(ctx,|ui|{
            if !self.history.is_empty(){
                ui.horizontal(|ui|{
                    ui.label("Wynik:");
                    let previous=self.selected;
                    egui::ComboBox::from_id_salt("history").width(420.0)
                        .selected_text(self.selected.and_then(|i|self.history.get(i)).map(|h|format!("{} · {} · {}",h.run.kind,h.run.mode,h.run.query)).unwrap_or_else(||"—".into()))
                        .show_ui(ui,|ui|{
                            for (i,h) in self.history.iter().enumerate().rev(){
                                ui.selectable_value(&mut self.selected,Some(i),format!("{} · {} · {} · {}",i+1,h.run.kind,h.run.mode,h.run.query));
                            }
                        });
                    if previous!=self.selected{self.record("history_selected",&json!({"index":self.selected}));}
                });
            }
            if self.pending{
                if let Some((count,rows))=&self.preview{
                    ui.label(format!("Wyniki wstępne: {count} · wyszukiwanie trwa"));
                    egui::ScrollArea::vertical().show(ui,|ui|{
                        for row in rows{ui.label(row);}
                    });
                    return;
                }
            }
            let Some(h)=self.selected.and_then(|i|self.history.get(i)) else {
                if let Some((count,rows))=&self.preview{
                    ui.label(format!("Wyniki wstępne: {count} · wyszukiwanie trwa (kolejność może się zmienić)"));
                    egui::ScrollArea::vertical().show(ui,|ui|{
                        for row in rows{ui.label(row);}
                    });
                }else{ui.label("Brak wyniku. Wpisz zapytanie.");}
                return;
            };
            let result=&h.run;
            if let Source::Real{root,..}=&h.source {ui.label(format!("Katalog: {}",root.display()));}
            if let Some(s)=&h.scan {
                if s["type"]=="synthetic_word_index" {
                    ui.small(format!("Indeks słów: {} źródeł · słownik: {} · identyfikatory obciążeniowe: {}",s["sources"],s["dictionary_entries"],s["synthetic_stress_entries"]));
                }else if s["type"]=="project_word_index"{
                    ui.small(format!("Indeks słów: {} plików, {} unikalnych słów, {} bajtów",s["sources"],s["unique_words"],s["source_bytes"]));
                    if s["word_limit"]==true||s["text_budget_hit"]==true||!s["scan_limit"].is_null(){
                        ui.colored_label(egui::Color32::YELLOW,"Osiągnięto limit indeksowania projektu.");
                    }
                }else{
                ui.small(format!("Skan: {} wpisów · niedostępne: {} · pominięte dowiązania: {} · granice dysków: {} · wykluczone katalogi: {}",
                    s["visited"],s["inaccessible"],s["symlinks_skipped"],s["mount_boundaries"],s["excluded_dirs"]));
                if !s["limit"].is_null()||s["depth_skipped"].as_u64().unwrap_or(0)>0||s["non_unicode"].as_u64().unwrap_or(0)>0 {
                    ui.colored_label(egui::Color32::YELLOW,format!("Niepełny zakres: limit {}, głębokość {}, nazwy nie-UTF-8 {}",s["limit"],s["depth_skipped"],s["non_unicode"]));
                }
                }
            }
            ui.label(format!("Kandydaci: {}  |  Dopasowania: {}  |  Strategia: {}  |  Mediana: {:.3} ms",
                result.candidate_count,result.total_matches,result.plan,result.median_ms));
            ui.small(format!("Polityka: {} · litery: {} · wątki: {} · sprawdzono {} / {} · filtr ponownie użyty: {}",result.resolved_quality,result.case,result.workers,result.considered_candidates,result.candidate_count,if result.reused_filter{"tak"}else{"nie"}));
            let rows=if result.display_hits.is_empty(){&result.top_hits}else{&result.display_hits};
            ui.label(format!("p95: {:.3} ms · kompilacja: {:.3} ms · przygotowanie widoku: {:.1} ms · lista: {} / {} wszystkich dopasowań",
                result.p95_ms,result.query_compile_ms,result.presentation_ms,rows.len(),result.total_matches));
            if result.page_start+rows.len()<result.total_matches{
                if result.display_hits.is_empty(){ui.small("Historia/raport: zachowano pierwszych 50 pozycji strony.");}
                else if !self.pending&&!result.standard&&h.source==self.source()&&result.query==self.query&&
                    result.kind==self.kind.id()&&result.mode==mode_name(self.mode)&&result.request_id==self.id{
                    if ui.button("Następna strona").clicked(){
                        next_page=rows.last().map(|last|(last.candidate_index,result.page_start+rows.len()));
                    }
                }
            }
            if let Some(expected)=result.suffix_oracle_count{
                let label=format!("Niezależna kontrola końcówki nazwy: {expected} · silnik: {}",result.total_matches);
                if expected==result.total_matches{ui.small(label);}else{ui.colored_label(egui::Color32::RED,label);}
            }
            if let Some(target)=&result.intended_target{
                ui.label(format!("Oczekiwany element: {} · pozycja: {}",target,
                    result.intended_target_position.map(|n|n.to_string()).unwrap_or_else(||"poza zwróconym top-k".into())));
            }
            ui.separator();
            if !result.comparisons.is_empty(){
                ui.horizontal_wrapped(|ui|{
                    for c in &result.comparisons{
                        let text=if c.status=="ok"{format!("{}: {} trafień · {:.1} ms",c.engine,c.total_matches.unwrap_or(0),c.elapsed_ms.unwrap_or(0.0))}
                        else{format!("{}: {}",c.engine,c.status)};
                        ui.label(text).on_hover_text(format!("{}\n{}\n{}",c.syntax,c.version.as_deref().unwrap_or(""),c.detail.as_deref().unwrap_or("")));
                    }
                });
                ui.small("Porównania natywne (wyniki i czasy w autozapisie); fd: brak rankingu trafności.");
            }
            let row_height=ui.text_style_height(&egui::TextStyle::Body)+6.0;
            egui::ScrollArea::both().id_salt(("hits",result.request_id)).show_rows(ui,row_height,rows.len(),|ui,range|{
                // Compute highlights only for visible rows beyond the 50
                // already explained in the report, never for 10000 rows.
                let visible_query=if range.end>rust_common_test_lab::REPORT_TOP{
                    result.display_settings.and_then(|s|rust_common_search::Query::for_size(&result.query,s,Some(result.candidate_count)).ok())
                }else{None};
                for index in range{
                    let hit=&rows[index];
                    let late=if hit.match_spans.is_none(){visible_query.as_ref().and_then(|q|q.explain(&hit.value)).map(|(spans,typo,accent)|{
                        let mut row=hit.clone();
                        row.match_spans=Some(spans.into_iter().map(|r|[r.start,r.end]).collect());
                        row.used_typo=typo;row.used_accent=accent;row
                    })}else{None};
                    let hit=late.as_ref().unwrap_or(hit);
                    ui.horizontal(|ui|{
                        ui.add_sized([55.0,row_height],egui::Label::new(hit.position.to_string()));
                        ui.add_sized([40.0,row_height],egui::Label::new(hit.rank.to_string())).on_hover_text(format!(
                            "Dopasowanie tekstowe: {} · głębokość: {} · Typo: {} · Diakrytyka: {}",hit.text_rank,hit.path_depth,hit.used_typo,hit.used_accent));
                        if result.kind=="words"{
                            ui.label(match hit.source_priority{Some(0)=>"Aktualny bufor",Some(1)=>"Inny bufor",Some(2)=>"Projekt",Some(3)=>"Słownik",_=>"—"});
                            ui.label(hit.frequency.map(|n|n.to_string()).unwrap_or_else(||"—".into()));
                        }
                        let job=highlight_job(ui,hit);ui.add(egui::Label::new(job).wrap_mode(egui::TextWrapMode::Extend));
                        if hit.case_penalty>0{ui.small("↳ Aa").on_hover_text("Korekta wielkości liter — zachowano oryginalną pisownię");}
                    });
                }
            });
        });
        if let Some(page)=next_page{self.start_page(false,Some(page));}
    }
}
// Render the engine's original-byte evidence, not a second GUI matcher.
fn highlight_job(ui:&egui::Ui,hit:&rust_common_test_lab::Hit)->egui::text::LayoutJob {
    let mut job=egui::text::LayoutJob::default();
    let normal=egui::TextFormat {
        font_id:egui::TextStyle::Body.resolve(ui.style()),
        color:ui.visuals().text_color(),
        ..Default::default()
    };
    let matched=egui::TextFormat {
        color:egui::Color32::from_rgb(28,23,10),
        background:egui::Color32::from_rgb(255,215,100),
        ..normal.clone()
    };
    let mut start=0;
    for &[a,b] in hit.match_spans.as_deref().unwrap_or(&[]) {
        // Defensive checks keep rendering safe even if a future provider
        // supplies a malformed span.
        if a<start || a>=b || b>hit.value.len() || !hit.value.is_char_boundary(a) || !hit.value.is_char_boundary(b) {continue;}
        job.append(&hit.value[start..a],0.0,normal.clone());
        job.append(&hit.value[a..b],0.0,matched.clone());
        start=b;
    }
    job.append(&hit.value[start..],0.0,normal);
    job
}

fn main()->eframe::Result<()>{
    let opts=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1000.0,720.0]).with_min_inner_size([650.0,460.0]),..Default::default()};
    eframe::run_native("Search Test Lab",opts,Box::new(|cc|Ok(Box::new(Lab::new(cc.egui_ctx.clone())))))
}
