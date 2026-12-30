use rust_common_search::{Case, Mode, Profile, Query, Settings, Sort, Cancelled, Plan, Strategy};
use std::sync::atomic::{AtomicBool, Ordering};

#[test]
fn literal_modes_and_smart_case() {
    let settings = Settings { mode: Mode::Prefix, case: Case::Smart, ..Settings::default() };
    let q = Query::new("fi", settings).unwrap();
    assert_eq!(q.rank("File"), Some(1));
    assert_eq!(q.rank("my file"), None);
    assert_eq!(Query::new("Fi", settings).unwrap().rank("file"), None);
    let exact = Query::new("file", Settings { mode: Mode::Exact, ..settings }).unwrap();
    assert_eq!(exact.rank("FILE"), Some(0));
    assert_eq!(exact.rank("files"), None);
    assert_eq!(Query::new("", settings).unwrap().rank("anything"), Some(0));
}

#[test]
fn terms_uses_compiled_compatibility_policy() {
    let q = Query::new("user abc", Settings { mode: Mode::Terms, ..Settings::preset(Profile::Files) }).unwrap();
    assert_eq!(q.rank("private/sklep_abc/user"), Some(2));
    assert_eq!(q.rank("private/user"), None);
}

#[test]
fn bounded_top_results_and_exact_count() {
    let q = Query::new("file", Settings { limit: 2, ..Settings::default() }).unwrap();
    let result = q.search(["file10", "xfile", "file2", "file", "none"], &AtomicBool::new(false)).unwrap();
    assert_eq!(result.total_matches, 4);
    assert_eq!(result.hits.iter().map(|h| h.value).collect::<Vec<_>>(), ["file", "file2"]);
    assert_eq!(result.hits[0].index, 3);
}

#[test]
fn natural_and_input_order() {
    let values = ["x10", "x2", "x1"];
    for (sort, expected) in [(Sort::Natural, ["x1", "x2", "x10"]), (Sort::Input, values)] {
        let q = Query::new("", Settings { sort, ..Settings::default() }).unwrap();
        let hits = q.search(values, &AtomicBool::new(false)).unwrap().hits;
        assert_eq!(hits.iter().map(|h| h.value).collect::<Vec<_>>(), expected);
    }
}

#[test]
fn cancellation_and_bad_limit() {
    let q = Query::new("", Settings::default()).unwrap();
    let cancelled = AtomicBool::new(true);
    assert_eq!(q.search(["old"], &cancelled), Err(Cancelled));
    let cancelled = AtomicBool::new(false);
    let items = ["first", "second"].into_iter().inspect(|value| {
        if *value == "second" { cancelled.store(true, Ordering::Relaxed); }
    });
    assert_eq!(q.search(items, &cancelled), Err(Cancelled));
    assert!(Query::new("", Settings { limit: 0, ..Settings::default() }).is_err());
}

#[test]
fn completion_candidates_can_come_from_buffer_or_project() {
    // Candidate discovery, deduplication and revision ownership belong to
    // providers; this core accepts their word lists without any LSP.
    let words = ["print", "println", "private", "project", "fn", "file", "imprint"];
    let q = Query::new("pri", Settings::preset(Profile::Completion)).unwrap();
    let result = q.search(words, &AtomicBool::new(false)).unwrap();
    assert_eq!(result.hits.iter().map(|h| h.value).collect::<Vec<_>>(), ["print", "println", "private", "imprint"]);
}

#[test]
fn smart_combines_ranked_matching_and_context() {
    let q = Query::new("config", Settings::preset(Profile::Files)).unwrap();
    let values = ["some/config", "xconfig", "config.toml", "config", "dir/config/sub", "con_fig", "other"];
    let result = q.search(values, &AtomicBool::new(false)).unwrap();
    assert_eq!(result.hits.iter().map(|h| h.value).collect::<Vec<_>>(),
        ["config", "some/config", "config.toml", "xconfig", "dir/config/sub", "con_fig"]);
    let q = Query::new("user abc", Settings::preset(Profile::Files)).unwrap();
    assert!(q.rank("private/sklep_abc/user").is_some());
    assert_eq!(q.rank("private/user"), None);
    assert_eq!(Query::new("cf", Settings::default()).unwrap().rank("config"), None);
    assert!(Query::new("cf", Settings { mode: Mode::Fuzzy, ..Settings::default() }).unwrap().rank("config").is_some());
}

#[test]
fn planner_changes_execution_not_results() {
    let auto = Settings { limit: 3, ..Settings::default() };
    let q = Query::new("cfg", auto).unwrap();
    assert_eq!(q.plan(Some(100)), Plan::Direct);
    assert_eq!(q.plan(Some(1000)), Plan::TopK);
    assert_eq!(q.plan(None), Plan::TopK);
    let heap = Query::new("cfg", Settings { strategy: Strategy::TopK, ..auto }).unwrap();
    assert_eq!(heap.plan(Some(100)), Plan::TopK);
    let data = ["cfg10", "config", "cfg2", "my_cfg", "cfg", "other"];
    let cancel = AtomicBool::new(false);
    assert_eq!(q.search(data, &cancel), heap.search(data, &cancel));
    let large: Vec<_> = (0..1000).map(|i| format!("cfg{i}")).collect();
    assert_eq!(q.search(large.iter().map(String::as_str), &cancel), heap.search(large.iter().map(String::as_str), &cancel));
}

#[test]
fn smart_handles_unicode_and_fuzzy_gaps() {
    let q = Query::new("żół", Settings::default()).unwrap();
    assert_eq!(q.rank("ŻÓŁW"), Some(1));
    assert!(q.rank("ż-x-ó-x-ł").is_some());
    assert_eq!(q.rank("z-o-l"), None);
    let q = Query::new("cfg", Settings::default()).unwrap();
    assert!(q.rank("c-f-g").unwrap() < q.rank("c---f---g").unwrap());
}

#[test]
fn fuzzy_and_smart_find_unordered_path_terms() {
    for mode in [Mode::Smart, Mode::Fuzzy] {
        let settings = Settings { mode, ..Settings::preset(Profile::Files) };
        let matching = [
            ("config 19/", "projekty/projekt19/config.py"),
            ("19/ config", "projekty/projekt19/config.py"),
            ("cfg 19/", "projekty/projekt19/config.py"),
            ("19/ cfg", "projekty/projekt19/config.py"),
            ("proj cfg", "projekty/projekt19/config.py"),
            ("cfg project", "projects/project19/config.toml"),
            ("config 19/", "projects/project19/config.toml"),
        ];
        for (text, value) in matching {
            assert!(Query::new(text, settings).unwrap().rank(value).is_some(), "{mode:?} {text:?} {value:?}");
        }
        let negative = [
            ("config 19/", "projekty/projekt20/config.py"),
            ("cfg 19/", "projekty/projekt109/config.py"),
            ("config 19/", "projekty/projekt19/notatki.txt"),
            ("config xyz", "projekty/projekt19/config.py"),
            ("19/", "x1/y9/config.py"),
        ];
        for (text, value) in negative {
            assert!(Query::new(text, settings).unwrap().rank(value).is_none(), "{mode:?} {text:?} {value:?}");
        }
    }
}

#[test]
fn smart_simple_patterns_are_strict_and_scoped() {
    let files = Settings::preset(Profile::Files);
    let positive = [
        ("config*.py", "projekty/projekt19/config.py"),
        ("config*.py", "projekty/projekt19/config_local.py"),
        ("*.py", "src/main.py"),
        ("^config", "src/config.toml"),
        ("config$", "src/config"),
        ("^config$", "src/config"),
        (".py$", "src/main.py"),
        ("projects/*/config.toml", "projects/project19/config.toml"),
        ("*config*.py", "src/app_config_extra.py"),
        ("*a*b*", "src/abc.txt"),
        ("^łódź", "Dokumenty/Łódź-2025.pdf"),
        ("*.PDF", "Dokumenty/raport.PDF"),
    ];
    let negative = [
        ("config*.py", "src/app_config.py"),
        ("*.py", "src/main.py.bak"),
        ("*.py", "python/readme.md"),
        ("^config", "config-dir/readme.md"),
        ("config$", "src/config.toml"),
        ("^config$", "src/config_extra"),
        ("projects/*/config.toml", "other/project19/config.toml"),
        ("config*.py", "src/config.json"),
        ("a*a", "a"),
        ("*a*b*", "src/bac.txt"),
    ];
    for (text,value) in positive { assert!(Query::new(text, files).unwrap().rank(value).is_some(), "{text:?} {value:?}"); }
    for (text,value) in negative { assert!(Query::new(text, files).unwrap().rank(value).is_none(), "{text:?} {value:?}"); }
    let literal = Settings { mode: Mode::Substring, ..files };
    assert!(Query::new("*.py", literal).unwrap().rank("main.py").is_none());
    assert!(Query::new("*.py", literal).unwrap().rank("literal *.py").is_some());
}

#[test]
fn smart_file_stems_and_natural_leaf_order_precede_directory_names() {
    let settings = Settings::preset(Profile::Files);
    let cancel = AtomicBool::new(false);
    let values = ["AAA/config 449.jpg", "ZZZ/config.toml", "BBB/config_local.py", "config/other.py"];
    let result = Query::new("config", settings).unwrap().search(values, &cancel).unwrap();
    assert_eq!(result.hits[0].value, "ZZZ/config.toml");
    let values = ["AAA/invoice_393.yaml", "ZZZ/invoice_2.pdf", "BBB/invoice_10.pdf"];
    let result = Query::new("invoice_", settings).unwrap().search(values, &cancel).unwrap();
    assert_eq!(result.hits.iter().map(|h| h.value).collect::<Vec<_>>(), ["ZZZ/invoice_2.pdf", "BBB/invoice_10.pdf", "AAA/invoice_393.yaml"]);
}

#[test]
fn log_regressions_combine_wildcards_and_directory_components() {
    let files=Settings::preset(Profile::Files);
    for text in ["*.py 22education","22education *.py","*.py 22education/","*.py 22education/pyth"]{
        let q=Query::new(text,files).unwrap();
        assert!(q.rank("22_education/python/examples.py").is_some(),"{text}");
        assert!(q.rank("22_education/python/examples.py.swp").is_none(),"{text}");
        assert!(q.rank("unrelated/python/examples.py").is_none(),"{text}");
    }
    let dir=Settings::preset(Profile::Directories);
    let q=Query::new("22education/",dir).unwrap();
    assert!(q.rank("22_education").is_some());
    assert!(q.rank("22_education/python").is_some());
    assert!(Query::new("22education/",files).unwrap().rank("22_education").is_none());
    assert!(Query::new("22education/pyth",dir).unwrap().rank("22_education/python").is_some());
}

#[test]
fn completion_metadata_breaks_rank_ties_but_not_match_quality(){
    use rust_common_search::Candidate;
    let q=Query::new("pri",Settings::preset(Profile::Completion)).unwrap();
    let words=[
        Candidate{value:"private",priority:2,frequency:100},
        Candidate{value:"println",priority:0,frequency:1},
        Candidate{value:"print",priority:0,frequency:3},
        Candidate{value:"imprint",priority:0,frequency:200},
    ];
    let result=q.search_candidates(words,&AtomicBool::new(false)).unwrap();
    assert_eq!(result.hits.iter().map(|h|h.value).collect::<Vec<_>>(),["print","println","private","imprint"]);
}

#[test]
fn directory_component_without_separator_is_preferred_over_backup_suffix(){
    let settings=Settings::preset(Profile::Files);
    let query=Query::new("*.py 22education/",settings).unwrap();
    let result=query.search(
        ["22_education_old/python/example.py","22_education/python/example.py"],
        &AtomicBool::new(false)).unwrap();
    assert_eq!(result.hits.len(),2);
    assert_eq!(result.hits[0].value,"22_education/python/example.py");
    assert!(result.hits[0].rank<result.hits[1].rank);
}


#[test]
fn adaptive_case_default_and_explicit_smart_case(){
    assert_eq!(Settings::default().case,Case::Adaptive);
    for mode in [Mode::Exact,Mode::Prefix,Mode::Substring,Mode::Terms,Mode::Fuzzy,Mode::Smart]{
        let settings=Settings{mode,..Settings::default()};
        assert!(Query::new("foto",settings).unwrap().rank("Foto").is_some());
        assert!(Query::new("Foto",settings).unwrap().rank("foto").is_some());
        assert!(Query::new("foTo",settings).unwrap().rank("foto").is_some());
        assert!(Query::new("fotO",settings).unwrap().rank("foto").is_some());
        assert!(Query::new("Foto",Settings{case:Case::Smart,..settings}).unwrap().rank("foto").is_none());
    }
    let settings=Settings::default();
    assert!(Query::new(r"r:^\D+ foto$",settings).unwrap().rank("FOTO").is_some());
    assert!(Query::new(r"r:^Foto$",settings).unwrap().rank("foto").is_none());
    assert!(Query::new(r"r:(?i)^Foto$",settings).unwrap().rank("foto").is_some());
    assert!(Query::new("Łódź",settings).unwrap().rank("łódź").is_some());
    assert!(Query::new("łódź",settings).unwrap().rank("ŁÓDŹ").is_some());
}

#[test]
fn adaptive_completion_preferred_case_and_explicit_recovery(){
    let completion=Settings::preset(Profile::Completion);
    assert_eq!(completion.case,Case::Adaptive);
    let cancel=AtomicBool::new(false);
    let values=["default","Default","def","Defender","deFine"];
    let result=Query::new("def",completion).unwrap().search(values,&cancel).unwrap();
    assert_eq!(result.hits[0].value,"def");
    assert_eq!(result.hits[0].case_penalty,0);
    let result=Query::new("Def",completion).unwrap().search(values,&cancel).unwrap();
    assert!(matches!(result.hits[0].value,"Default"|"Defender"));
    let recovered=result.hits.iter().find(|h|h.value=="def").unwrap();
    assert_eq!(recovered.text_rank,0);
    assert!(recovered.case_penalty>0);
    for (text,target) in [("deF","def"),("dEf","def"),("iMpo","import"),("patlI","pathlib"),("kWar","kwargs"),("ŁÓDŹ","Łódź")]{
        let q=Query::new(text,completion).unwrap();
        let other=Query::new(text,Settings{case:Case::Insensitive,..completion}).unwrap();
        assert_eq!(q.rank(target),other.rank(target),"{text}");
        let result=q.search([target],&cancel).unwrap();
        assert_eq!(result.total_matches,1,"{text}");
        assert_eq!(result.hits[0].value,target);
        assert!(result.hits[0].case_penalty>0,"{text}");
        assert!(q.match_ranges(target).is_some());
    }
    for case in [Case::Sensitive,Case::Smart]{
        assert_eq!(Query::new("deF",Settings{case,..completion}).unwrap().rank("def"),None);
    }
    assert!(Query::new("deF",Settings::preset(Profile::Selector)).unwrap().rank("def").is_some());
    let insensitive=Query::new("deF",Settings{case:Case::Insensitive,..completion}).unwrap().search(["def"],&cancel).unwrap();
    assert_eq!(insensitive.hits[0].case_penalty,0);
}

#[test]
fn explicit_regex_case_is_not_relaxed_by_adaptive_completion(){
    let completion=Settings::preset(Profile::Completion);
    let q=Query::new("^Def$",Settings{mode:Mode::Regex,..completion}).unwrap();
    assert_eq!(q.rank("def"),None);
    assert!(q.rank("Def").is_some());
    let q=Query::new("r:^Def$",completion).unwrap();
    assert_eq!(q.rank("def"),None);
    assert!(q.rank("Def").is_some());
}


#[test]
fn adaptive_case_is_recovery_not_a_hidden_filter(){
    let cancel=AtomicBool::new(false);
    for profile in [Profile::Files,Profile::Directories,Profile::Selector,Profile::Completion]{
        let settings=Settings::preset(profile);
        let values=["python","Python","PYTHON","pyThon","pythoN","other"];
        for text in ["python","Python","pyThon","pythoN","PYTHON"]{
            let soft=Query::new(text,settings).unwrap();
            let plain=Query::new(text,Settings{case:Case::Insensitive,..settings}).unwrap();
            for value in values{assert_eq!(soft.rank(value),plain.rank(value),"{profile:?} {text} {value}");}
            let result=soft.search(values,&cancel).unwrap();
            assert_eq!(result.hits[0].value,text);
            assert_eq!(result.total_matches,5);
        }
    }
    let settings=Settings::preset(Profile::Files);
    let q=Query::new(r"r:^Project/ pYthon *.py",settings).unwrap();
    assert!(q.rank("Project/python.py").is_some());
    assert!(q.rank("project/python.py").is_none());
    assert!(q.rank("Project/python.txt").is_none());
    let q=Query::new(r"r:^project/ r:Python pYthon",settings).unwrap();
    assert!(q.rank("PROJECT/Python.py").is_some());
    assert!(q.rank("PROJECT/python.py").is_none());
}
