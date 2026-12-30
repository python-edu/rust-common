use rust_common_search::{CandidateCorpus,Mode,Profile,Query,Settings,Quality};
use std::sync::atomic::AtomicBool;

#[test]
fn digits_are_search_fragments_not_exclusive_whole_number_filters(){
    let values=["7_foto","07_foto","007_foto","17_foto","107_foto","117_foto","70_foto","8_foto","7_muzyka"];
    let corpus=CandidateCorpus::new(values.into_iter().map(str::to_owned).collect());
    let cancel=AtomicBool::new(false);
    for mode in [Mode::Smart,Mode::Fuzzy]{
        let settings=Settings{mode,..Settings::preset(Profile::Directories)};
        for text in ["7 foto","07 foto"]{
            let query=Query::new(text,settings).unwrap();
            let cold=query.search(values,&cancel).unwrap();
            assert_eq!(cold.total_matches,7,"{text}");
            assert_eq!(corpus.search(&query,&cancel).unwrap().0,cold);
            for h in &cold.hits{
                assert!(query.match_ranges(h.value).is_some());
            }
        }
        let query=Query::new("7 foto",settings).unwrap();
        assert_eq!(query.search(values,&cancel).unwrap().hits[0].value,"7_foto");
        assert!(query.rank("07_foto").unwrap()<query.rank("117_foto").unwrap());
    }
}

#[test]
fn same_component_bonus_does_not_override_matching_file_name(){
    let q=Query::new("13 wali",Settings::preset(Profile::Files)).unwrap();
    let coherent="13_walidacja/raport.pdf";
    let scattered="13_projekty/2024/walidacja/raport.pdf";
    let filename="13_walidacja/Walidacja.py";
    assert!(q.rank(coherent).unwrap()<q.rank(scattered).unwrap());
    assert!(q.rank(filename).unwrap()<q.rank(coherent).unwrap());
    assert_eq!(q.match_ranges(coherent).unwrap(),vec![0..2,3..7]);
}

#[test]
fn typo_correction_beats_unrelated_fuzzy_and_preserves_strict_patterns(){
    let settings=Settings::preset(Profile::Directories);
    let cancel=AtomicBool::new(false);
    let corpus=CandidateCorpus::new(["Hanover","Hannover","heap_snapshot_worker","hanower","Hanoi"].into_iter().map(str::to_owned).collect());
    for mode in [Mode::Smart,Mode::Typo]{
        let q=Query::for_size("hanower",Settings{mode,..settings},Some(10_000)).unwrap();
        let cold=q.search(corpus.values().iter().map(String::as_str),&cancel).unwrap();
        assert_eq!(cold.hits[0].value,"hanower");
        assert_eq!(cold.hits[1].value,"Hanover");
        assert_eq!(cold.hits[2].value,"Hannover");
        assert_eq!(q.match_ranges("Hanover"),Some(vec![0..7]));
        assert_eq!(corpus.search(&q,&cancel).unwrap().0,cold);
    }
    for (query,value) in [("confg","config"),("pyhton","python"),("conffig","config")]{
        let q=Query::for_size(query,Settings{quality:Quality::Balanced,..settings},Some(10_000)).unwrap();
        assert!(q.rank(value).is_some(),"{query} {value}");
    }
    assert!(Query::new("^hanower",settings).unwrap().rank("Hanover").is_none());
    assert!(Query::new("hanower",Settings{typo_max_edits:0,..settings}).unwrap().rank("Hanover").is_none());
}

#[test]
fn relaxed_character_mask_is_lossless_across_query_and_mode_changes(){
    let corpus=CandidateCorpus::new(["Hanover","Hannover","hanower","hanow","honey","python","pyhton","config","confg","7_foto","07_foto"]
        .into_iter().map(str::to_owned).collect());
    let cancel=AtomicBool::new(false);
    for (mode,text,cap) in [(Mode::Exact,"hanower",0),(Mode::Smart,"hanower",2),(Mode::Smart,"hanowe",2),
        (Mode::Smart,"hanower",0),(Mode::Typo,"hanower",2),(Mode::Typo,"pyhton",2),(Mode::Smart,"07 foto",2),(Mode::Smart,"7 foto",2)]{
        let q=Query::for_size(text,Settings{mode,typo_max_edits:cap,..Settings::preset(Profile::Directories)},Some(10_000)).unwrap();
        assert_eq!(corpus.search(&q,&cancel).unwrap().0,q.search(corpus.values().iter().map(String::as_str),&cancel).unwrap(),"{mode:?} {text}");
    }
}

#[test]
fn explicit_typo_supports_multiple_words_and_unicode(){
    let q=Query::new("pyhton confg",Settings{mode:Mode::Typo,..Settings::default()}).unwrap();
    assert!(q.rank("python config").is_some());
    assert!(q.rank("python unrelated").is_none());
    let q=Query::new("łodź",Settings{mode:Mode::Typo,..Settings::default()}).unwrap();
    assert!(q.rank("Łódź").is_some());
    assert!(Query::new("*.py",Settings{mode:Mode::Typo,..Settings::default()}).is_err());
}
