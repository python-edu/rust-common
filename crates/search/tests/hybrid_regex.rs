use rust_common_search::{CandidateCorpus,Mode,Profile,Query,Settings,Quality};
use std::sync::atomic::AtomicBool;

#[test]
fn typo_correction_applies_to_individual_terms_and_prefixes(){
    let settings=Settings{quality:Quality::Balanced,..Settings::preset(Profile::Directories)};
    for (text,positive,negative) in [
        ("4 walixd","04_walidacja","05_walidacja"),
        ("4 walix","13_walidacja/04_obliczenia","13_walidacja/05_obliczenia"),
        ("honover","2014_Hanover","2014_Amsterdam"),
        ("hanow 14","2014_Hanover","2015_Hanover"),
        ("json datż","json/data.json","notes/data.txt"),
    ]{
        let q=Query::new(text,settings).unwrap();
        assert!(q.rank(positive).is_some(),"{text} {positive}");
        assert!(q.used_typo(positive),"{text}");
        assert!(q.rank(negative).is_none(),"{text} {negative}");
        assert!(q.match_ranges(positive).is_some());
    }
    let q=Query::new("4 walixd",settings).unwrap();
    let candidate="04_walidacja";
    let parts:Vec<_>=q.match_ranges(candidate).unwrap().into_iter().map(|r|&candidate[r]).collect();
    assert_eq!(parts,["04","walid"]);
}
#[test]
fn accents_are_optional_and_highlight_original_utf8(){
    let settings=Settings{typo_max_edits:0,..Settings::preset(Profile::Files)};
    for (text,value,selected) in [("lodz","Łódź.pdf","Łódź"),("café","cafe\u{301}.txt","cafe\u{301}"),("zdjecia","Zdjęcia/a.jpg","Zdjęcia"),
        ("json datą","data.json","data"),("uber","Überblick.txt","Über")]{
        let query=Query::new(text,settings).unwrap();
        assert!(query.rank(value).is_some(),"{text} {value}");
        let spans=query.match_ranges(value).unwrap();
        assert!(spans.iter().any(|r|&value[r.clone()]==selected),"{text} {value} {spans:?}");
        assert!(query.used_accent(value),"{text}");
        let strict=Query::new(text,Settings{ignore_diacritics:false,..settings}).unwrap();
        assert!(strict.rank(value).is_none(),"{text} {value}");
    }
    let q=Query::new("lodz",settings).unwrap();
    assert!(q.rank("lodz.pdf").unwrap()<q.rank("Łódź.pdf").unwrap());
}
#[test]
fn inline_regex_is_strict_and_runs_on_the_complete_candidate(){
    let settings=Settings::preset(Profile::Files);
    let cancel=AtomicBool::new(false);
    let data=["13_walidacja/raport.pdf","Dokumenty/13_raport.pdf","13_Adam/2024.pdf","13_Adam/notes.txt"];
    let corpus=CandidateCorpus::new(data.into_iter().map(str::to_owned).collect());
    let q=Query::new(r"r:^13",settings).unwrap();
    let explicit=Query::new(r"^13",Settings{mode:Mode::Regex,..settings}).unwrap();
    assert_eq!(q.search(data,&cancel).unwrap(),explicit.search(data,&cancel).unwrap());
    assert_eq!(q.rank(data[1]),None);
    let q=Query::new(r"r:^13 Adam *.pdf r:\d{4}",settings).unwrap();
    let result=corpus.search(&q,&cancel).unwrap().0;
    assert_eq!(result.total_matches,1);
    assert_eq!(result.hits[0].value,"13_Adam/2024.pdf");
    assert_eq!(q.inline_regex_count(),2);
    assert_eq!(q.match_ranges(data[2]),Some(vec![0..2,3..7,8..16]));
    let q=Query::new(r"r:Hanover",settings).unwrap();
    assert_eq!(q.rank("honover"),None);
    assert_eq!(Query::new(r"r:lodz",settings).unwrap().rank("Łódź"),None);
    assert!(Query::new(r#"r:"Adam Kowalski""#,settings).unwrap().rank("2024/Adam Kowalski.pdf").is_some());
    for bad in ["r:","r:(","r:\"abc","r:\"\""]{assert!(Query::new(bad,settings).is_err());}
}
#[test]
fn cached_and_direct_are_equal_when_relaxing_and_replacing_filters(){
    let data=["04_walidacja","13_walidacja/04_obliczenia","05_walidacja","2014_Hanover","2014_Hannover",
        "data.json","Łódź.pdf","lodz.pdf","cafe\u{301}.txt","13_Adam/2024.pdf","13_Adam/notes.txt"];
    let corpus=CandidateCorpus::new(data.into_iter().map(str::to_owned).collect());
    let cancel=AtomicBool::new(false);
    for text in ["4 walid","4 walixd","4 walix","4 walid","r:^13","r:^13 Adam","r:^13 Adam *.pdf",
        "r:^13 Adam *.pdf r:\\d{4}","json data","json datą","json datż","lodz","łódź","r:lodz","r:Łódź","r:Hanover|data","cafe","7 foto"]{
        let q=Query::for_size(text,Settings::preset(Profile::Files),Some(10000)).unwrap();
        let full=q.search(data,&cancel).unwrap();
        assert_eq!(corpus.search(&q,&cancel).unwrap().0,full,"{text}");
        let exhaustive=data.iter().filter(|value|q.rank(value).is_some()).count();
        assert_eq!(full.total_matches,exhaustive,"unfiltered rank {text}");
    }
}
