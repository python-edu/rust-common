//! Integration contract used by host applications, without GUI.
use rust_common_search::{CandidateCorpus, CandidateMeta, Profile, Query, Settings};
use rust_common_words::{Index, SourceKind};
use std::sync::atomic::AtomicBool;

#[test]
fn application_list_and_highlights() {
    let stop=AtomicBool::new(false);
    let corpus=CandidateCorpus::new(vec!["config.toml".into(),"src/main.py".into(),"docs/config.md".into()]);
    let query=Query::for_size("config",Settings::preset(Profile::Files),Some(corpus.values().len())).unwrap();
    let (result,_)=corpus.search(&query,&stop).unwrap();
    assert_eq!(result.total_matches,2);
    assert_eq!(result.hits[0].value,"config.toml");
    assert_eq!(query.match_ranges(result.hits[0].value),Some(vec![0..6]));
}

#[test]
fn editor_completion_source_revisions() {
    let stop=AtomicBool::new(false);
    let mut index=Index::default();
    assert!(index.replace("main.py",1,SourceKind::CurrentBuffer,"def get_value(): pass"));
    assert!(index.replace("helpers.py",1,SourceKind::Project,"get_value get_config"));
    assert!(!index.replace("main.py",1,SourceKind::CurrentBuffer,"stale_word"));
    let (values,meta):(Vec<_>,Vec<_>)=index.words().map(|(value,m)|
        (value.to_owned(),CandidateMeta{priority:m.priority,frequency:m.frequency})).unzip();
    let corpus=CandidateCorpus::new_with_metadata(values,meta,&stop).unwrap();
    let q=Query::new("get",Settings::preset(Profile::Completion)).unwrap();
    let (result,_)=corpus.search(&q,&stop).unwrap();
    assert_eq!(result.hits[0].value,"get_value");
    assert!(result.hits.iter().any(|h|h.value=="get_config"));
    assert!(index.remove("main.py"));
    assert!(!index.words().any(|(word,_)|word=="def"));
}
