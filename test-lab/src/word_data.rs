//! Test-lab adapters for lexical completion. The core words crate only sees
//! text and source identities, never paths or file I/O.
use crate::datasets::{word_fixture,Kind};
use rust_common_filesystem as fs_provider;
use rust_common_words::{Index,SourceKind,WordMeta,Word};
use serde_json::{json,Value};
use std::{fs,io::{self,Read},path::Path,sync::atomic::{AtomicBool,Ordering}};

pub struct WordData {pub values:Vec<String>,pub meta:Vec<WordMeta>,pub info:Value}
fn unpack(words:Vec<Word>,info:Value)->WordData{
    let (values,meta)=words.into_iter().map(|w|(w.value,w.meta)).unzip();
    WordData{values,meta,info}
}
/// Simulated current buffer, other buffers and project documents. All source
/// words come from the versioned fixture, so the corpus size stays fixed.
pub fn synthetic(size:usize)->WordData{
    let (original,natural_end)=word_fixture(size);
    let mut index=Index::default();
    let current=["print","print","print","println","config","config","config_path","get_file","żółć","import","import","sys","def","return"];
    let open=["private","project","configuration","file","file","HTTPServer","http_server","café","word","system","class"];
    let exists=|word:&&str|original.iter().take(100).any(|s|s.as_str()==*word);
    let current=current.into_iter().filter(|w|exists(w)).collect::<Vec<_>>().join(" ");
    let open=open.into_iter().filter(|w|exists(w)).collect::<Vec<_>>().join(" ");
    index.replace("main.py",1,SourceKind::CurrentBuffer,&current);
    index.replace("other.py",1,SourceKind::OpenBuffer,&open);
    let base_end=Kind::Words.base().len().min(original.len());
    index.replace("project:base",1,SourceKind::Project,&original[..base_end].join(" "));
    for (i,chunk) in original[base_end..natural_end].chunks(1000).enumerate(){
        index.replace(&format!("dictionary:{i}"),1,SourceKind::Dictionary,&chunk.join(" "));
    }
    for (i,chunk) in original[natural_end..].chunks(1000).enumerate(){
        index.replace(&format!("project:stress:{i}"),1,SourceKind::Project,&chunk.join(" "));
    }
    let sources=index.source_count();
    let snapshot=index.snapshot();
    unpack(snapshot,json!({"type":"synthetic_word_index","sources":sources,"requested_size":size,
        "dictionary_entries":natural_end.saturating_sub(base_end),"synthetic_stress_entries":original.len()-natural_end,
        "scowl_sha256":"f02c8b45a2dfa5e2f15c7c170c0fe103583c738be71d921902edb134735c4c9a",
        "curated_sha256":"fff7ebedafa07170af4e24ffcc313371c7445b0c6a3fd3dcf5f7e60b273e3cec"}))
}

/// Explicit project scope only. No home or disk-root word scanning. Read
/// allowlisted source/docs, no secret stores, binary/oversized/non-UTF8 data.
pub fn project(root:&Path,cancel:&AtomicBool)->Result<WordData,fs_provider::ScanError>{
    let root=root.canonicalize().map_err(fs_provider::ScanError::Io)?;
    let home=fs_provider::home_dir().and_then(|home|home.canonicalize().ok());
    if root.parent().is_none() || home.as_ref().is_some_and(|home|home.starts_with(&root)){
        return Err(fs_provider::ScanError::Io(io::Error::new(io::ErrorKind::InvalidInput,
            "Wybierz konkretny katalog projektu, nie cały Home ani dysk.")));
    }
    let limits=fs_provider::Limits{max_candidates:2000,max_candidate_bytes:8*1024*1024,max_visited:100_000,max_depth:64};
    let scan=fs_provider::scan_project_text(&root,limits,cancel)?;
    const FILE_MAX:u64=1024*1024;
    const TOTAL_MAX:usize=16*1024*1024;
    const WORD_MAX:usize=100_000;
    let mut index=Index::default();
    let mut bytes=0_usize;
    let mut skipped=0_usize;
    let mut budget_hit=false;
    for relative in &scan.values{
        if cancel.load(Ordering::Relaxed){return Err(fs_provider::ScanError::Cancelled);}
        let path=scan.root.join(relative);
        let canonical=match path.canonicalize(){Ok(p) if p.starts_with(&scan.root)=>p,_=>{skipped+=1;continue;}};
        if canonical!=path || !fs_provider::project_text_name(&canonical){skipped+=1;continue;}
        let file=match fs::File::open(&canonical){Ok(f)=>f,Err(_)=>{skipped+=1;continue;}};
        if !file.metadata().is_ok_and(|m|m.is_file()&&m.len()<=FILE_MAX){skipped+=1;continue;}
        let mut data=Vec::new();
        if file.take(FILE_MAX+1).read_to_end(&mut data).is_err()||data.len() as u64>FILE_MAX||data.contains(&0){skipped+=1;continue;}
        if bytes.saturating_add(data.len())>TOTAL_MAX{budget_hit=true;break;}
        bytes+=data.len();
        let text=match std::str::from_utf8(&data){Ok(s)=>s,Err(_)=>{skipped+=1;continue;}};
        index.replace(relative,1,SourceKind::Project,text);
    }
    if cancel.load(Ordering::Relaxed){return Err(fs_provider::ScanError::Cancelled);}
    let mut words=index.snapshot();
    let unique=words.len();
    if unique>WORD_MAX{
        words.sort_unstable_by(|a,b|b.meta.frequency.cmp(&a.meta.frequency).then(a.value.cmp(&b.value)));
        words.truncate(WORD_MAX);
    }
    let stats=scan.stats;
    Ok(unpack(words,json!({"type":"project_word_index","root":scan.root.to_string_lossy(),"sources":index.source_count(),
        "files_discovered":stats.candidates,"files_skipped":skipped,"source_bytes":bytes,"unique_words":unique,
        "word_limit":unique>WORD_MAX,"text_budget_hit":budget_hit,"scan_limit":stats.limit,
        "visited":stats.visited,"inaccessible":stats.inaccessible,"excluded_dirs":stats.excluded_dirs,
        "filtered_files":stats.filtered_files,"symlinks_skipped":stats.symlinks,"mount_boundaries":stats.mount_boundaries})))
}
