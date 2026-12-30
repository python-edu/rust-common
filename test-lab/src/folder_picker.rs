//! Simple native-app folder chooser, independent of OS dialog frameworks.
//! Lists only one directory at a time. Potentially slow read_dir is done
//! on a dedicated worker, never on the GUI thread.
use eframe::egui;
use rust_common_filesystem::RootChoice;
use std::{fs,path::PathBuf,sync::mpsc,thread};

const MAX_LISTED:usize=20_000;

struct Listing {
    directories:Vec<PathBuf>,
    files:usize,
    inaccessible:usize,
    limited:bool,
    error:Option<String>,
}
fn list(path:&PathBuf)->Listing {
    let mut result=Listing{directories:Vec::new(),files:0,inaccessible:0,limited:false,error:None};
    let entries=match fs::read_dir(path){
        Ok(e)=>e,
        Err(e)=>{result.error=Some(e.to_string());return result;}
    };
    for (i,entry) in entries.enumerate(){
        if i>=MAX_LISTED{result.limited=true;break;}
        match entry {
            Ok(entry)=>match entry.file_type(){
                Ok(ty) if ty.is_dir()=>result.directories.push(entry.path()),
                Ok(ty) if ty.is_file()=>result.files+=1,
                Ok(_)=>{},
                Err(_)=>result.inaccessible+=1,
            },
            Err(_)=>result.inaccessible+=1,
        }
    }
    result.directories.sort_unstable_by(|a,b|a.file_name().cmp(&b.file_name()));
    result
}

pub struct FolderPicker {
    visible:bool,
    path:PathBuf,
    draft:String,
    generation:u64,
    pending:bool,
    listing:Option<Listing>,
    tx:mpsc::Sender<(u64,PathBuf)>,
    rx:mpsc::Receiver<(u64,Listing)>,
}
impl FolderPicker {
    pub fn new(ctx:egui::Context)->Self{
        let (tx,requests)=mpsc::channel::<(u64,PathBuf)>();
        let (events,rx)=mpsc::channel();
        thread::spawn(move||{
            while let Ok((id,path))=requests.recv(){
                if events.send((id,list(&path))).is_err(){break;}
                ctx.request_repaint();
            }
        });
        Self{visible:false,path:PathBuf::new(),draft:String::new(),generation:0,pending:false,listing:None,tx,rx}
    }
    pub fn is_open(&self)->bool{self.visible}
    pub fn close(&mut self){self.visible=false;}
    pub fn open(&mut self,path:PathBuf){self.visible=true;self.navigate(path);}
    fn navigate(&mut self,path:PathBuf){
        self.path=path;
        self.draft=self.path.to_string_lossy().into_owned();
        self.generation+=1;
        self.listing=None;
        self.pending=true;
        if self.tx.send((self.generation,self.path.clone())).is_err(){
            self.pending=false;
            self.listing=Some(Listing{directories:Vec::new(),files:0,inaccessible:0,limited:false,error:Some("Nie działa przeglądarka katalogów.".into())});
        }
    }
    pub fn show(&mut self,ctx:&egui::Context,roots:&[RootChoice],project_only:bool)->Option<PathBuf>{
        while let Ok((id,result))=self.rx.try_recv(){
            if id==self.generation{self.listing=Some(result);self.pending=false;}
        }
        if !self.visible{return None;}
        let mut open=true;
        let mut navigate=None;
        let mut chosen=None;
        egui::Window::new("Wybierz katalog").id(egui::Id::new("folder_picker"))
            .open(&mut open).collapsible(false).resizable(true).default_size([680.0,430.0])
            .show(ctx,|ui|{
                ui.horizontal_wrapped(|ui|{
                    egui::ComboBox::from_id_salt("picker_roots").selected_text("Home / dyski / woluminy").show_ui(ui,|ui|{
                        for root in roots{
                            if ui.selectable_label(self.path==root.path,&root.label).clicked(){navigate=Some(root.path.clone());}
                        }
                    });
                    if ui.add_enabled(self.path.parent().is_some(),egui::Button::new("↑ Poziom wyżej")).clicked(){
                        navigate=self.path.parent().map(PathBuf::from);
                    }
                });
                ui.horizontal(|ui|{
                    let response=ui.add(egui::TextEdit::singleline(&mut self.draft).desired_width(390.0));
                    if ui.button("Przejdź").clicked()||(response.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter))){
                        if !self.draft.trim().is_empty(){navigate=Some(PathBuf::from(self.draft.trim()));}
                    }
                });
                ui.label(format!("Bieżący katalog: {}",self.path.display()));
                if self.pending{ui.spinner();ui.label("Wczytywanie katalogu…");}
                if let Some(listing)=&self.listing{
                    if let Some(error)=&listing.error{ui.colored_label(egui::Color32::RED,error);}
                    else{
                        ui.label(format!("{} podkatalogów · {} plików · {} niedostępnych wpisów",
                            listing.directories.len(),listing.files,listing.inaccessible));
                        if listing.limited{ui.small("Lista ograniczona do pierwszych 20 000 wpisów. Możesz wpisać ścieżkę ręcznie.");}
                        egui::ScrollArea::vertical().max_height(270.0).show_rows(ui,22.0,listing.directories.len(),|ui,range|{
                            for i in range{
                                let path=&listing.directories[i];
                                let label=path.file_name().map(|n|n.to_string_lossy().into_owned()).unwrap_or_default();
                                if ui.button(format!("› {label}")).clicked(){navigate=Some(path.clone());}
                            }
                        });
                    }
                }
                ui.separator();
                ui.horizontal(|ui|{
                    let project_ok=!project_only || (self.path.parent().is_some()
                        && !rust_common_filesystem::home_dir().is_some_and(|home|home.starts_with(&self.path)));
                    if !project_ok{ui.small("Podpowiadanie słów: przejdź do podkatalogu projektu.");}
                    let valid=project_ok&&!self.pending&&self.listing.as_ref().is_some_and(|l|l.error.is_none());
                    if ui.add_enabled(valid,egui::Button::new("Wybierz ten katalog")).clicked(){chosen=Some(self.path.clone());}
                    if ui.button("Anuluj").clicked(){self.visible=false;}
                });
            });
        if !open||chosen.is_some(){self.visible=false;}
        if self.visible{if let Some(path)=navigate{self.navigate(path);}}
        chosen
    }
}
