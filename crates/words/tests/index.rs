use rust_common_words::{tokens,Index,SourceKind};
#[test]
fn lexical_unicode_and_identifiers(){
    assert_eq!(tokens("print(config_path); Łódź café cafe\u{301} HTTPServer 123 _ x2").collect::<Vec<_>>(),
        ["print","config_path","Łódź","café","cafe\u{301}","HTTPServer","x2"]);
}
#[test]
fn revisions_dedup_frequency_and_buffer_precedence(){
    let mut index=Index::default();
    assert!(index.replace("main.py",1,SourceKind::Project,"print obsolete config"));
    assert!(index.replace("main.py",2,SourceKind::CurrentBuffer,"print print configuration"));
    assert!(!index.replace("main.py",1,SourceKind::Project,"obsolete"));
    index.replace("other.py",1,SourceKind::OpenBuffer,"print private");
    let list=index.snapshot();
    assert!(!list.iter().any(|w|w.value=="obsolete"||w.value=="config"));
    let word=list.iter().find(|w|w.value=="print").unwrap();
    assert_eq!((word.meta.frequency,word.meta.priority,word.meta.sources),(3,0,2));
    assert!(index.remove("other.py"));
    assert!(!index.snapshot().iter().any(|w|w.value=="private"));
}


#[test]
fn incremental_source_replacement_matches_fresh_merge(){
    let mut index=Index::default();
    let mut sources=std::collections::BTreeMap::new();
    for revision in 1..=240u64{
        let id=format!("file{}",revision%23);
        let kind=[SourceKind::CurrentBuffer,SourceKind::OpenBuffer,SourceKind::Project,SourceKind::Dictionary][revision as usize%4];
        let text=format!("shared token{} shared {}",revision%7,if revision%3==0{"Łódź"}else{"Python"});
        if revision%5==0{
            assert_eq!(index.remove(&id),sources.remove(&id).is_some());
        }else{
            assert!(index.replace(&id,revision,kind,&text));
            sources.insert(id,(revision,kind,text));
        }
        // Independent, deliberately simple merge over all live texts.
        let mut expected=std::collections::BTreeMap::<String,rust_common_words::WordMeta>::new();
        for (_,kind,text) in sources.values(){
            let mut seen=std::collections::BTreeSet::new();
            for token in tokens(text){
                let row=expected.entry(token.to_owned()).or_insert(rust_common_words::WordMeta{
                    priority:kind.priority(),frequency:0,sources:0,
                });
                row.frequency+=1;
                row.priority=row.priority.min(kind.priority());
                if seen.insert(token){row.sources+=1;}
            }
        }
        let expected:Vec<_>=expected.into_iter().map(|(value,meta)|rust_common_words::Word{value,meta}).collect();
        assert_eq!(index.snapshot(),expected,"revision {revision}");
        assert_eq!(index.source_count(),sources.len());
        let borrowed:Vec<_>=index.words().map(|(s,m)|(s.to_owned(),m)).collect();
        assert_eq!(borrowed,index.snapshot().into_iter().map(|w|(w.value,w.meta)).collect::<Vec<_>>());
    }
}

#[test]
fn removing_best_source_restores_lower_priority_and_frequency(){
    let mut index=Index::default();
    index.replace("dictionary",1,SourceKind::Dictionary,"print print");
    index.replace("project",1,SourceKind::Project,"print");
    index.replace("active",1,SourceKind::CurrentBuffer,"print print print");
    assert_eq!(index.words().next().unwrap().1,rust_common_words::WordMeta{priority:0,frequency:6,sources:3});
    index.replace("active",2,SourceKind::CurrentBuffer,"other");
    assert_eq!(index.words().find(|(w,_)|*w=="print").unwrap().1,rust_common_words::WordMeta{priority:2,frequency:3,sources:2});
    index.remove("project");
    assert_eq!(index.words().find(|(w,_)|*w=="print").unwrap().1,rust_common_words::WordMeta{priority:3,frequency:2,sources:1});
}
