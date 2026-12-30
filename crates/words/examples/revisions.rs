//! Compare incremental buffer updates against an independent full merge on
//! the same project sources. No filesystem, editor or LSP dependencies.
use rust_common_words::{Index,SourceKind,WordMeta,tokens};
use std::{collections::{BTreeMap,BTreeSet},time::Instant};

fn main(){
    let project:Vec<_>=(0..1000).map(|i|(format!("project/{i}.py"),
        (0..100).map(|j|format!("shared symbol_{i}_{j} value_{}",j%20)).collect::<Vec<_>>().join(" "))).collect();
    let start=Instant::now();
    let mut index=Index::default();
    for (id,text) in &project{index.replace(id,1,SourceKind::Project,text);}
    println!("project_sources={} initial_index_ms={:.3}",project.len(),start.elapsed().as_secs_f64()*1000.0);
    let mut update=0.0;let mut snapshot=0.0;let mut full=0.0;
    for revision in 1..=12{
        let text=format!("shared shared active_symbol_{revision} value_7");
        let start=Instant::now();
        index.replace("active",revision,SourceKind::CurrentBuffer,&text);
        update+=start.elapsed().as_secs_f64()*1000.0;
        let start=Instant::now();
        let actual=index.snapshot();
        snapshot+=start.elapsed().as_secs_f64()*1000.0;
        let start=Instant::now();
        let mut expected=BTreeMap::<String,WordMeta>::new();
        for (source,priority) in project.iter().map(|(_,t)|(t.as_str(),2u8)).chain(std::iter::once((text.as_str(),0u8))){
            let mut seen=BTreeSet::new();
            for token in tokens(source){
                let row=expected.entry(token.to_owned()).or_insert(WordMeta{frequency:0,priority,sources:0});
                row.frequency+=1;row.priority=row.priority.min(priority);
                if seen.insert(token){row.sources+=1;}
            }
        }
        full+=start.elapsed().as_secs_f64()*1000.0;
        assert!(actual.iter().map(|w|(w.value.as_str(),w.meta)).eq(expected.iter().map(|(s,m)|(s.as_str(),*m))));
    }
    println!("revisions=12 update_ms={update:.3} snapshot_ms={snapshot:.3} full_retokenize_merge_ms={full:.3}");
    println!("Full reference retokenizes documents; it is a correctness oracle, not the previous index implementation.");
}
