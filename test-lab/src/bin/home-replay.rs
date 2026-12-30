//! Replay completed personal home-directory queries using a local manifest.
//! Personal search strings and old results are deliberately not in Git.
use rust_common_filesystem as fs_provider;
use rust_common_search::{CandidateCorpus,Mode,Settings};
use rust_common_test_lab::{comparison, datasets::Kind, default_report_dir, filesystem_config_path,
    load_filesystem_options, mode_name, run_with_corpus, run_with_preview, session::SessionLog, RunInput, MODES};
use serde::Deserialize;
use serde_json::{json,Value};
use std::{collections::HashSet,io,path::Path,sync::atomic::AtomicBool,time::Instant};

#[derive(Deserialize)]
struct Manifest {
    schema_version:u32,
    cases:Vec<Case>,
}
#[derive(Deserialize)]
struct Case {
    kind:String,
    mode:String,
    query:String,
    skip_noise:bool,
    #[serde(default)]
    previous:Value,
    #[serde(default)]
    expected_target:Option<String>,
}
fn parse_mode(name:&str)->Option<Mode>{MODES.into_iter().find(|&mode|mode_name(mode)==name)}
fn config_text()->io::Result<String>{
    let Some(path)=filesystem_config_path()else{return Ok(String::new());};
    match std::fs::read_to_string(path){
        Ok(text)=>Ok(text),
        Err(error) if error.kind()==io::ErrorKind::NotFound=>Ok(String::new()),
        Err(error)=>Err(error),
    }
}
fn load_manifest(path:&Path)->Result<Manifest,Box<dyn std::error::Error>>{
    let manifest:Manifest=serde_json::from_slice(&std::fs::read(path)?)?;
    if manifest.schema_version!=1||manifest.cases.is_empty(){return Err("Unsupported or empty replay manifest".into());}
    let mut keys=HashSet::new();
    for case in &manifest.cases{
        if !matches!(case.kind.as_str(),"files"|"directories")||parse_mode(&case.mode).is_none()||
            case.query.trim().is_empty()||!keys.insert((&case.kind,&case.mode,&case.query,case.skip_noise)){
            return Err("Invalid or duplicate case in replay manifest".into());
        }
    }
    Ok(manifest)
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut fast=false;
    for arg in std::env::args().skip(1){
        match arg.as_str(){"--fast"=>fast=true,_=>return Err(format!("Unknown option: {arg}").into())}
    }
    let dir=default_report_dir();
    let manifest_path=dir.join("rust-common-home-cases.json");
    let manifest=load_manifest(&manifest_path).map_err(|e|format!("{}: {e}",manifest_path.display()))?;
    let root=fs_provider::home_dir().ok_or("Cannot determine home directory")?.canonicalize()?;
    let (scan_options,config_path,config_error)=load_filesystem_options();
    if let Some(error)=config_error{return Err(format!("Invalid filesystem settings: {error}").into());}
    let config=config_text()?;
    // Validate both profiles before starting an expensive scan.
    let settings_for=|kind:Kind|->Result<Settings,String>{
        let defaults=Settings{limit:Settings::MAX_LIMIT,..Settings::preset(kind.profile())};
        let settings=Settings::from_toml(&config,defaults).map_err(|e|e.to_string())?;
        if settings.profile!=kind.profile(){return Err("Profile must follow the replay category".into());}
        Ok(settings)
    };
    settings_for(Kind::Files)?;
    settings_for(Kind::Directories)?;
    let cancel=AtomicBool::new(false);
    let mut log=SessionLog::create_home_replay(&dir)?;
    println!("Report: {}",log.path().display());
    // The scan will not include the output file created by this invocation.
    let report_path=log.path().canonicalize()?;
    let report_relative=report_path.strip_prefix(&root).ok().map(|p|p.to_string_lossy().replace('\\',"/"));
    let total=manifest.cases.len();
    let tools=comparison::Tools::detect();
    log.event("replay_start",&json!({
        "root":root,"manifest":manifest_path,"cases":total,
        "config_path":config_path,"native_comparisons":!fast,
        "tools":tools.versions(),"historical_policy":"latest completed result per exact category/mode/query/scope; old candidates may differ",
        "timing_context":"one interactive prepared search per case; native tools concurrent unless fast",
        "report_excluded_from_scan":report_relative,
    }))?;
    let started=Instant::now();
    let mut completed=0usize;
    let mut failures=0usize;
    let mut suffix_failures=0usize;
    // Keep at most one prepared corpus and one native mirror in memory.
    for kind in [Kind::Files,Kind::Directories]{
        for skip_noise in [true,false]{
            let cases:Vec<_>=manifest.cases.iter().filter(|c|c.kind==kind.id()&&c.skip_noise==skip_noise).collect();
            if cases.is_empty(){continue;}
            let mut options=scan_options.clone();
            options.skip_technical_dirs=skip_noise;
            let fs_kind=if kind==Kind::Files{fs_provider::Kind::Files}else{fs_provider::Kind::Directories};
            eprintln!("Scanning {}: {}",kind.id(),root.display());
            let scan_time=Instant::now();
            let scan=match fs_provider::scan_with_options(&root,fs_kind,fs_provider::Limits::default(),&options,&cancel){
                Ok(scan)=>scan,
                Err(error)=>{
                    log.event("replay_scan_error",&json!({"kind":kind.id(),"skip_noise":skip_noise,"error":format!("{error:?}")}))?;
                    return Err(format!("Scan failed: {error:?}").into());
                }
            };
            let scan_ms=scan_time.elapsed().as_secs_f64()*1000.0;
            let mut values=scan.values;
            if kind==Kind::Files{
                if let Some(relative)=report_relative.as_deref(){values.retain(|v|v!=relative);}
            }
            let bytes=values.iter().map(String::len).sum::<usize>();
            let stats=scan.stats;
            let index_start=Instant::now();
            let corpus=CandidateCorpus::new_cancellable(values,&cancel).map_err(|_|"Index cancelled")?;
            let index_ms=index_start.elapsed().as_secs_f64()*1000.0;
            let scan_info=json!({
                "root":root,"kind":kind.id(),"skip_technical_dirs":skip_noise,
                "excluded_dir_names":options.excluded_dir_names,"include_technical_dirs":options.include_technical_dirs,
                "candidates":corpus.values().len(),"candidate_bytes":bytes,"visited":stats.visited,
                "inaccessible":stats.inaccessible,"symlinks_skipped":stats.symlinks,
                "excluded_dirs":stats.excluded_dirs,"optional_excluded_dirs":stats.optional_excluded_dirs,
                "mount_boundaries":stats.mount_boundaries,"non_unicode":stats.non_unicode,
                "depth_skipped":stats.depth_skipped,"limit":stats.limit,
                "scan_ms":scan_ms,"index_prepare_ms":index_ms,"index_bytes_approx":corpus.index_bytes()
            });
            log.event("replay_scan",&scan_info)?;
            let comparison=if fast{None}else{
                eprintln!("Preparing native comparison mirror: {} candidates",corpus.values().len());
                let start=Instant::now();
                let comparison=tools.prepare(kind,corpus.values(),&cancel);
                log.event("replay_comparison_prepared",&json!({"kind":kind.id(),"skip_noise":skip_noise,
                    "elapsed_ms":start.elapsed().as_secs_f64()*1000.0}))?;
                Some(comparison)
            };
            let settings=settings_for(kind)?;
            for case in cases{
                completed+=1;
                let mode=parse_mode(&case.mode).expect("validated manifest");
                let run=||{
                    let input=RunInput{settings:Some(settings),request_id:completed as u64,kind,mode,
                        query:&case.query,target:case.expected_target.as_deref(),standard:false,
                        candidates:corpus.values(),candidate_bytes:bytes,dataset_build_ms:None,
                        repeats:1,cancel:&cancel};
                    // Preserve the interactive progressive execution path and
                    // measure time to first preview without opening a GUI.
                    if mode==Mode::Smart{run_with_preview(input,None,&corpus,&mut |_|{})}
                    else{run_with_corpus(input,None,&corpus)}
                };
                let (result,comparisons)=if let Some(comparison)=&comparison{
                    comparison.parallel(corpus.values(),kind,&case.query,case.expected_target.as_deref(),&cancel,run)
                }else{(run(),Vec::new())};
                match result{
                    Ok(mut result)=>{
                        result.comparisons=comparisons;
                        let suffix_ok=result.suffix_oracle_count.map(|n|n==result.total_matches);
                        if suffix_ok==Some(false){suffix_failures+=1;}
                        // Historical results are observations, not a relevance oracle.
                        let old_top=case.previous["top_values"].as_array();
                        let new_top:Vec<&str>=result.top_hits.iter().take(10).map(|h|h.value.as_str()).collect();
                        let overlap=old_top.map(|old|old.iter().filter_map(Value::as_str)
                            .filter(|value|new_top.contains(value)).count());
                        let old_first=old_top.and_then(|rows|rows.first()).and_then(Value::as_str);
                        let old_first_position=old_first.and_then(|v|result.display_hits.iter().position(|h|h.value==v)).map(|i|i+1);
                        let delta=case.previous["total_matches"].as_u64().map(|n|result.total_matches as i64-n as i64);
                        let target_in_corpus=case.expected_target.as_ref().map(|t|
                            corpus.values().iter().any(|v|v==t));
                        log.event("replay_result",&json!({
                            "case_id":completed,"previous":case.previous,"run":result,"skip_noise":skip_noise,
                            "comparison_to_history":{"match_count_delta":delta,"top10_overlap":overlap,
                                "old_top1_position":old_first_position,"same_candidate_count":case.previous["candidate_count"].as_u64()==Some(corpus.values().len() as u64)},
                            "suffix_oracle_ok":suffix_ok,"expected_target_in_corpus":target_in_corpus,
                        }))?;
                        eprintln!("{completed}/{total} {} {} {:?}: {} hits, {:.1} ms",kind.id(),case.mode,case.query,result.total_matches,result.median_ms);
                    }
                    Err(error)=>{
                        failures+=1;
                        log.event("replay_error",&json!({"case_id":completed,"kind":case.kind,"mode":case.mode,
                            "query":case.query,"skip_noise":skip_noise,"error":error.to_string(),"previous":case.previous,"comparisons":comparisons}))?;
                        eprintln!("{completed}/{total} {} {:?}: {error}",kind.id(),case.query);
                    }
                }
            }
        }
    }
    log.event("replay_complete",&json!({"planned":total,"attempted":completed,"query_errors":failures,
        "suffix_oracle_mismatches":suffix_failures,"elapsed_seconds":started.elapsed().as_secs_f64()}))?;
    log.sync()?;
    println!("Done: {completed}/{total}; query errors: {failures}; suffix oracle mismatches: {suffix_failures}");
    println!("Report: {}",log.path().display());
    if failures>0||suffix_failures>0{return Err("Replay reported errors; see the report".into());}
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn modes_match_lab_names(){
        for mode in MODES{assert_eq!(parse_mode(mode_name(mode)),Some(mode));}
        assert_eq!(parse_mode("unknown"),None);
    }
}
