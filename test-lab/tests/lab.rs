use rust_common_search::Mode;
use rust_common_test_lab::{datasets::{generate, Kind, KINDS}, run, Report, RunInput};
use std::{collections::HashSet, sync::atomic::AtomicBool};

#[test]
fn datasets_are_deterministic_unique_and_nested() {
    for kind in KINDS {
        let small = generate(kind, 100);
        let larger = generate(kind, 1000);
        assert_eq!(small.len(), 100);
        assert_eq!(larger.len(), 1000);
        assert_eq!(&larger[..100], small.as_slice());
        assert_eq!(small, generate(kind, 100));
        assert_eq!(larger.iter().collect::<HashSet<_>>().len(), larger.len());
        for case in kind.scenarios() {
            assert!(small.iter().any(|value| value == case.target), "{} missing {}", kind.id(), case.target);
        }
    }
}

#[test]
fn file_and_directory_fixtures_cover_dates_and_european_names() {
    for kind in [Kind::Files, Kind::Directories] {
        let values = generate(kind, 100);
        for fragment in ["2024-12-31", "20241231", "31.12.2024", "01_", "Łódź", "Český", "Ședință", "Ελλάδα", "Київ", "Straße", "café", "Århus", "ação", "niño"] {
            assert!(values.iter().any(|s| s.contains(fragment)), "{} missing {fragment}", kind.id());
        }
    }
    let files = generate(Kind::Files, 100);
    for extension in [".pdf", ".docx", ".xlsx", ".pptx", ".rs", ".py", ".txt", ".toml", ".json", ".zip", ".tar.gz", ".jpg", ".png"] {
        assert!(files.iter().any(|s| s.ends_with(extension)), "missing {extension}");
    }
}

#[test]
fn report_records_real_engine_output_and_target_position() {
    let candidates = generate(Kind::Words, 100);
    let cancel = AtomicBool::new(false);
    let result = run(RunInput {settings:None,
        request_id: 1, kind: Kind::Words, mode: Mode::Smart, query: "config",
        target: Some("config"), standard: true, candidates: &candidates,
        candidate_bytes: candidates.iter().map(String::len).sum(), dataset_build_ms: None,
        repeats: 3, cancel: &cancel,
    }).unwrap();
    assert_eq!(result.candidate_count, 100);
    assert_eq!(result.samples_ms.len(), 3);
    assert_eq!(result.intended_target_position, Some(1));
    assert_eq!(result.top_hits[0].value, "config");
    assert_eq!(result.top_hits[0].rank, 0);
    assert_eq!(result.top_hits[0].match_spans, Some(vec![[0,6]]));
    let runs = [result];
    let json = serde_json::to_value(Report::new(&runs, "test")).unwrap();
    assert_eq!(json["schema_version"], 11);
    assert_eq!(json["quality_summary"][0]["target_top1"], 1);
    assert_eq!(json["runs"][0]["kind"], "words");
    assert_eq!(json["runs"][0]["mode"], "smart");
    assert_eq!(json["runs"][0]["candidate_count"], 100);
    assert_eq!(json["runs"][0]["top_hits"][0]["match_spans"], serde_json::json!([[0,6]]));
    assert!(json["engine_source_fingerprint"].as_str().unwrap().starts_with("fnv1a64:"));
}

#[test]
fn cancelled_search_is_not_a_completed_test() {
    let candidates = generate(Kind::Files, 100);
    let result = run(RunInput {settings:None,
        request_id: 1, kind: Kind::Files, mode: Mode::Smart, query: "config",
        target: None, standard: false, candidates: &candidates,
        candidate_bytes: candidates.iter().map(String::len).sum(), dataset_build_ms: None,
        repeats: 1, cancel: &AtomicBool::new(true),
    });
    assert!(result.is_err());
}

#[test]
fn report_export_does_not_overwrite_existing_file() {
    let dir = std::env::temp_dir().join(format!("rust-common-lab-test-{}-{}", std::process::id(), rust_common_test_lab::now_ms()));
    std::fs::create_dir(&dir).unwrap();
    let report = Report::new(&[], "test");
    let path = report.save(&dir).unwrap();
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(value["notes"], "test");
    assert_eq!(report.save(&dir).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn automatic_suite_covers_all_categories_and_modes() {
    use rust_common_test_lab::{datasets::standard_jobs, RunInput, run};
    let cancel = AtomicBool::new(false);
    let mut checks = 0;
    for kind in KINDS {
        let candidates = generate(kind, 100);
        let bytes = candidates.iter().map(String::len).sum();
        for (query,mode,target) in standard_jobs(kind) {
                let result = run(RunInput {settings:None,
                    request_id: checks, kind, mode, query, target: Some(target),
                    standard: true, candidates: &candidates, candidate_bytes: bytes,
                    dataset_build_ms: None, repeats: 1, cancel: &cancel,
                }).unwrap();
                assert!(result.returned_count <= result.total_matches);
                assert!(result.top_hits.windows(2).all(|pair| pair[0].rank <= pair[1].rank));
                checks += 1;
        }
    }
    assert!(checks >= 360);
}

#[test]
fn generated_paths_have_diverse_realistic_roots() {
    for kind in [Kind::Files, Kind::Directories] {
        let candidates = generate(kind, 10_000);
        let roots: HashSet<_> = candidates.iter().skip(100).filter_map(|s| s.split('/').next()).collect();
        assert!(roots.len() >= 15, "{}", kind.id());
        assert!(candidates.iter().any(|s| s.starts_with("projekty/projekt19/")));
        assert!(candidates.iter().any(|s| s.starts_with("Downloads/")));
        assert!(candidates.iter().any(|s| s.starts_with("Program Files/")));
    }
}

#[test]
fn fixed_regressions_from_legion_report() {
    use rust_common_search::{Query, Settings};
    let data = generate(Kind::Files, 10_000);
    let cancel = AtomicBool::new(false);
    for mode in [Mode::Smart, Mode::Fuzzy] {
        let settings = Settings { mode, ..Settings::preset(Kind::Files.profile()) };
        let result = Query::new("config 19/", settings).unwrap().search(data.iter().map(String::as_str), &cancel).unwrap();
        assert!(result.hits.iter().any(|h| h.value == "projekty/projekt19/config.py"));
        assert!(!result.hits.iter().any(|h| h.value == "projekty/projekt20/config.py"));
    }
    let settings = Settings::preset(Kind::Files.profile());
    let result = Query::new("config", settings).unwrap().search(data.iter().map(String::as_str), &cancel).unwrap();
    assert!(result.hits.iter().take(10).any(|h| h.value == "config.toml"));
    let result = Query::new("invoice_", settings).unwrap().search(data.iter().map(String::as_str), &cancel).unwrap();
    assert_eq!(result.hits[0].value, "invoice_2.pdf");
    assert_eq!(result.hits[1].value, "invoice_10.pdf");
}

#[test]
fn session_journal_logs_immediately_and_is_parseable(){
    use rust_common_test_lab::session::SessionLog;
    let dir=std::env::temp_dir().join(format!("rust-common-session-{}-{}",std::process::id(),rust_common_test_lab::now_ms()));
    let mut log=SessionLog::create(&dir).unwrap();
    let path=log.path().to_owned();
    log.event("controls_changed",&serde_json::json!({"query":"config 19/"})).unwrap();
    let text=std::fs::read_to_string(&path).unwrap();
    let records:Vec<serde_json::Value>=text.lines().map(|line|serde_json::from_str(line).unwrap()).collect();
    assert_eq!(records.len(),2);
    assert_eq!(records[0]["event"],"session_start");
    assert_eq!(records[1]["data"]["query"],"config 19/");
    log.event("session_end",&serde_json::json!({"completed_searches":0})).unwrap();
    log.sync().unwrap();
    drop(log);
    assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(),3);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn simulated_completion_uses_index_and_frequency(){
    use rust_common_test_lab::{word_data,run_with_words};
    let data=word_data::synthetic(100);
    assert_eq!(data.values.len(),100);
    assert_eq!(data.values.len(),data.meta.len());
    let cancel=AtomicBool::new(false);
    let result=run_with_words(RunInput{settings:None,request_id:1,kind:Kind::Words,mode:Mode::Smart,query:"pri",
        target:Some("print"),standard:true,candidates:&data.values,candidate_bytes:data.values.iter().map(String::len).sum(),
        dataset_build_ms:None,repeats:1,cancel:&cancel},Some(&data.meta)).unwrap();
    assert_eq!(result.top_hits[0].value,"print");
    assert_eq!(result.top_hits[0].source_priority,Some(0));
    assert!(result.top_hits[0].frequency.unwrap()>=3);
}

#[test]
fn real_project_completion_filters_dependency_and_sensitive_names(){
    use rust_common_test_lab::word_data;
    let dir=std::env::temp_dir().join(format!("rust-common-word-test-{}-{}",std::process::id(),rust_common_test_lab::now_ms()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("node_modules")).unwrap();
    std::fs::write(dir.join("src/main.py"),"print(project_word) print(project_word)").unwrap();
    std::fs::write(dir.join("node_modules/x.js"),"dependency_word").unwrap();
    std::fs::write(dir.join("secret.txt"),"secret_word").unwrap();
    std::fs::write(dir.join(".env"),"env_word").unwrap();
    std::fs::write(dir.join("image.png"),"excluded_word").unwrap();
    let data=word_data::project(&dir,&AtomicBool::new(false)).unwrap();
    assert_eq!(data.values,["print","project_word"]);
    assert_eq!(data.meta[0].frequency,2);
    assert_eq!(data.meta[0].priority,2);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn word_dictionary_has_common_real_words_even_in_small_fixture(){
    use rust_common_test_lab::{datasets,word_data};
    let small=word_data::synthetic(100);
    for term in ["dog","pies","word","import","sys","def","książka"]{
        assert!(small.values.iter().any(|w|w==term),"{term}");
    }
    assert_eq!(small.values.len(),100);
    let size=datasets::full_dictionary_size();
    assert!(size>79_000);
    let full=word_data::synthetic(size);
    assert_eq!(full.values.len(),size);
    assert_eq!(full.meta.len(),size);
    assert_eq!(full.info["synthetic_stress_entries"],0);
    for term in ["dog","pies","word","import","perpendicular","programowanie"]{
        let at=full.values.iter().position(|w|w==term).expect("word in full dictionary");
        assert!(full.meta[at].sources>=1);
    }
    let at=full.values.iter().position(|w|w=="perpendicular").unwrap();
    assert_eq!(full.meta[at].priority,3);
}

#[test]
fn cached_search_equivalent_to_cold_on_fixed_scenarios(){
    use rust_common_search::{CandidateCorpus, Query, Settings};
    let cancel=AtomicBool::new(false);
    for kind in KINDS{
        let corpus=CandidateCorpus::new(generate(kind,100));
        for (text,mode,_) in rust_common_test_lab::datasets::standard_jobs(kind){
                let query=Query::for_size(text,Settings{mode,..Settings::preset(kind.profile())},Some(corpus.values().len())).unwrap();
                let (cached,_)=corpus.search(&query,&cancel).unwrap();
                let full=query.search(corpus.values().iter().map(String::as_str),&cancel).unwrap();
                assert_eq!(cached,full,"{} {mode:?} {}",kind.id(),text);
                assert!(cached.hits.iter().all(|h|query.match_ranges(h.value).is_some()));
        }
    }
}

#[test]
fn invalid_regex_is_reported_instead_of_panicking(){
    let candidates=generate(Kind::Files,100);
    let result=run(RunInput{settings:None,request_id:1,kind:Kind::Files,mode:Mode::Regex,query:"(",
        target:None,standard:false,candidates:&candidates,candidate_bytes:0,
        dataset_build_ms:None,repeats:1,cancel:&AtomicBool::new(false)});
    assert!(matches!(result,Err(rust_common_test_lab::RunError::InvalidQuery(_))));
}

#[test]
fn interactive_word_snapshot_uses_prepared_metadata_and_reports_case_recovery(){
    use rust_common_search::{CandidateCorpus,CandidateMeta,Settings,Profile};
    use rust_common_test_lab::{word_data,run_with_corpus,RunInput};
    let data=word_data::synthetic(100);
    let meta=data.meta;
    let bytes=data.values.iter().map(String::len).sum();
    let cancel=AtomicBool::new(false);
    let corpus=CandidateCorpus::new_with_metadata(data.values,meta.iter().map(|m|CandidateMeta{
        priority:m.priority,frequency:m.frequency}).collect(),&cancel).unwrap();
    let result=run_with_corpus(RunInput{settings:Some(Settings::preset(Profile::Completion)),request_id:1,
        kind:Kind::Words,mode:Mode::Smart,query:"deF",target:Some("def"),standard:false,
        candidates:corpus.values(),candidate_bytes:bytes,dataset_build_ms:None,repeats:1,cancel:&cancel},
        Some(&meta),&corpus).unwrap();
    let hit=result.top_hits.iter().find(|h|h.value=="def").unwrap();
    assert!(hit.case_penalty>0);
    assert_eq!(hit.source_priority,Some(0));
    assert_eq!(result.case,"Adaptive");
}


#[test]
fn interactive_suffix_oracle_and_bounded_report(){
    use rust_common_search::{Profile,Settings,CandidateCorpus};
    let values=(0..2400).map(|i|format!("03_project/file{i}.{}",if i%3==0{"txt"}else{"py"})).collect();
    let corpus=CandidateCorpus::new(values);
    let cancel=AtomicBool::new(false);
    let result=rust_common_test_lab::run_with_corpus(RunInput{
        settings:Some(Settings{limit:Settings::MAX_LIMIT,..Settings::preset(Profile::Files)}),
        request_id:99,kind:Kind::Files,mode:Mode::Smart,query:"*.py",target:None,standard:false,
        candidates:corpus.values(),candidate_bytes:corpus.values().iter().map(String::len).sum(),
        dataset_build_ms:None,repeats:1,cancel:&cancel,
    },None,&corpus).unwrap();
    assert_eq!(result.total_matches,1600);
    assert_eq!(result.suffix_oracle_count,Some(1600));
    assert_eq!(result.display_hits.len(),1600);
    assert_eq!(result.top_hits.len(),50);
    assert!(result.display_hits[50].match_spans.is_none());
    let json=serde_json::to_value(&result).unwrap();
    assert!(json.get("display_hits").is_none());
    assert_eq!(json["suffix_oracle_count"],1600);
}
