use rust_common_search::{CandidateCorpus, Mode, Profile, Query, Settings, Sort, Strategy};
use std::sync::atomic::AtomicBool;

#[test]
fn nearby_directory_wins_without_excluding_deep_matches() {
    let values=["25_yanmar/foto","work/archive/foto","07_foto","verydeep/x/y/z/foto"];
    let no=AtomicBool::new(false);
    for mode in [Mode::Smart,Mode::Fuzzy] {
        let settings=Settings{mode,..Settings::preset(Profile::Directories)};
        for strategy in [Strategy::Auto,Strategy::TopK] {
            let q=Query::new("foto",Settings{strategy,..settings}).unwrap();
            let result=q.search(values,&no).unwrap();
            assert_eq!(result.total_matches,4);
            assert_eq!(result.hits[0].value,"07_foto");
            assert_eq!(result.hits[0].path_depth,0);
            assert_eq!(result.hits[0].rank,result.hits[0].text_rank);
            assert!(result.hits.iter().any(|h|h.path_depth>0&&h.rank>h.text_rank));
        }
        let q=Query::new("foto",Settings{path_depth_weight:0,..settings}).unwrap();
        assert_ne!(q.search(values,&no).unwrap().hits[0].value,"07_foto");
        let q=Query::new("foto",Settings{sort:Sort::Input,..settings}).unwrap();
        assert_eq!(q.search(values,&no).unwrap().hits[0].value,values[0]);
        let q=Query::new("foto",settings).unwrap();
        assert_eq!(q.search(["25_yanmar\\foto","07_foto"],&no).unwrap().hits[0].value,"07_foto");
    }
}
#[test]
fn proximity_does_not_override_a_better_match_class(){
    let q=Query::new("foto",Settings::preset(Profile::Directories)).unwrap();
    let result=q.search(["f_o_t_o","a/b/c/d/e/f/g/h/foto"],&AtomicBool::new(false)).unwrap();
    assert_eq!(result.hits[0].value,"a/b/c/d/e/f/g/h/foto");
}
#[test]
fn acronym_matches_initials_with_evidence_at_all_sizes(){
    for size in [100,10_000,1_000_000]{
        for mode in [Mode::Smart,Mode::Fuzzy]{
            let settings=Settings{mode,..Settings::preset(Profile::Selector)};
            for (pattern,value,expected) in [
                ("vsc","Visual Studio Code",vec!["V","S","C"]),
                ("gci","Get-ChildItem",vec!["G","C","I"]),
                ("fr","FileReader",vec!["F","R"]),
                ("hs","HTTPServer",vec!["H","S"]),
            ] {
                let query=Query::for_size(pattern,settings,Some(size)).unwrap();
                assert_eq!(query.rank(value),Some(8));
                assert_eq!(query.match_ranges(value).unwrap().into_iter().map(|r|&value[r]).collect::<Vec<_>>(),expected);
            }
        }
    }
}
#[test]
fn regex_is_separate_and_never_uses_an_unsafe_character_filter(){
    let settings=Settings{mode:Mode::Regex,..Settings::preset(Profile::Files)};
    let corpus=CandidateCorpus::new(["src/a.py","src/B.MD","a.py.bak","docs/foo.txt","only-a","only-b"].into_iter().map(str::to_owned).collect());
    let cancel=AtomicBool::new(false);
    let q=Query::new(r"\.(py|md)$",settings).unwrap();
    let (result,stats)=corpus.search(&q,&cancel).unwrap();
    assert_eq!(stats.considered,6);
    assert_eq!(result.total_matches,2);
    assert_eq!(q.match_ranges("src/B.MD"),Some(vec![5..8]));
    assert_eq!(q.rank("a.py.bak"),None);
    let q=Query::new("only-a|only-b",settings).unwrap();
    assert_eq!(corpus.search(&q,&cancel).unwrap().0.total_matches,2);
    assert!(Query::new("(",settings).is_err());
    assert!(Query::new("*.py",settings).is_err());
    assert_eq!(Query::new("^a",settings).unwrap().rank("src/a.py"),None);
}

#[test]
fn separator_recovery_preserves_literal_parent_and_leaf_priority(){
    let cancel=AtomicBool::new(false);
    let values=["con_fig","cfg","confjg","a/b/c/d/e/f/g/h/config/sub","a/b/c/d/e/f/g/h/config"];
    let corpus=CandidateCorpus::new(values.iter().map(|v|v.to_string()).collect());
    for profile in [Profile::Files,Profile::Directories]{
        for weight in [0,1,4,8]{
            let q=Query::new("config",Settings{profile,path_depth_weight:weight,..Settings::preset(profile)}).unwrap();
            let direct=q.search(values,&cancel).unwrap();
            let indexed=corpus.search(&q,&cancel).unwrap().0;
            let progressive=corpus.search_progressive(&q,&cancel,&mut |_|{}).unwrap().0;
            assert_eq!(direct,indexed);
            assert_eq!(direct,progressive);
            assert_eq!(direct.hits[0].value,values[4]);
            assert_eq!(direct.hits[1].value,values[3]);
            assert_eq!(direct.hits[2].value,values[0]);
            assert_eq!(q.match_ranges("con_fig"),Some(vec![0..7]));
            assert!(!q.used_typo("con_fig"));
        }
    }
}
