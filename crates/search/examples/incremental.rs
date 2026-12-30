use rust_common_search::{CandidateCorpus,Case,Profile,Quality,Query,Settings};
use std::{sync::atomic::AtomicBool,time::Instant};

fn main(){
    let size=std::env::args().nth(1).map(|s|s.parse::<usize>().expect("size")).unwrap_or(1_000_000);
    assert!((1..=1_000_000).contains(&size));
    let reference=std::env::args().nth(2).as_deref()==Some("reference");
    let settings=if reference{Settings{quality:Quality::Strict,case:Case::Smart,..Settings::preset(Profile::Files)}}else{Settings::preset(Profile::Files)};
    println!("benchmark policy={:?} case={:?}; reference means old semantic policy, not old code",settings.quality,settings.case);
    let start=Instant::now();
    let data=(0..size).map(|i|{
        let name=["myargs","my_args","config","helper_functions","numpy","CHANGELOG","notes","AsyncWebAssemblyJavascriptGenerator"][i%8];
        let ext=["py","md","rs","toml","html","pyc"][(i/8)%6];
        format!("project{}/src/{name}_{i}.{ext}",i%100)
    }).collect();
    let corpus=CandidateCorpus::new(data);
    println!("corpus={} prepare_ms={:.3} index_bytes_approx={}",size,start.elapsed().as_secs_f64()*1000.0,corpus.index_bytes());
    let cancel=AtomicBool::new(false);
    for text in ["m","my","mya","myarg","myargs","myargs .py","^myargs .py","myargs .py","myargs","^hel","^hel .py","^helper .py","^hel","numpy .html","numpy .html$","myargx .py","numpx .html",r"r:^project19/ numpy",r"r:^project19/ r:\.(py|md)$",r"r:^project19/ numpy r:\.html$"]{
        let query=Query::for_size(text,settings,Some(size)).unwrap();
        let start=Instant::now();
        let (cached,stats)=corpus.search(&query,&cancel).unwrap();
        let cached_ms=start.elapsed().as_secs_f64()*1000.0;
        let start=Instant::now();
        let full=query.search(corpus.values().iter().map(String::as_str),&cancel).unwrap();
        let full_ms=start.elapsed().as_secs_f64()*1000.0;
        assert_eq!(cached,full,"{text}");
        let start=Instant::now();
        let mut first=None;
        let (progressive,_)=corpus.search_progressive(&query,&cancel,&mut |_|{
            if first.is_none(){first=Some(start.elapsed().as_secs_f64()*1000.0);}
        }).unwrap();
        let progressive_ms=start.elapsed().as_secs_f64()*1000.0;
        assert_eq!(cached,progressive,"progressive {text}");
        let (serial_ms,auto_ms,workers)=paired_warm(&corpus,text,size,settings,&cancel);
        println!("{text:?} policy={:?} candidates={} considered={} reused={} hits={} cached_ms={cached_ms:.3} full_ms={full_ms:.3} progressive_ms={progressive_ms:.3} first_preview_ms={first:?} workers={} warm_serial_ms={serial_ms:.3} warm_auto_ms={auto_ms:.3} warm_workers={workers}",query.resolved_quality(),size,stats.considered,stats.reused,cached.total_matches,stats.workers);
    }
    deep_paths(size.min(200_000),settings);
    completion(size.min(150_000));
}

fn deep_paths(size:usize,settings:Settings){
    let cancel=AtomicBool::new(false);
    let start=Instant::now();
    let roots=["projects/raster_tools/notebooks","work/raster/tool/notebooks","archive/rasxter_tols",
        "projects/07_foto/wakacje2024","notes/wakacje2020","source/Łódź/ΟΣ","source/İ/Config",
        "packages/python/site-packages","docs/references/technical","tools/validation/tests"];
    let names=["raster_intro","main","config","toolintro","Youtu","myargs","README","notes","muzyka","data"];
    let exts=["py","md","rs","csv","ipynb","html","tar.gz"];
    let values=(0..size).map(|i|{
        format!("{}/section_{}/module_{}/{}_{i}.{}",roots[i%roots.len()],i%31,(i/31)%17,
            names[(i/11)%names.len()],exts[(i/13)%exts.len()])
    }).collect();
    let corpus=CandidateCorpus::new(values);
    println!("deep_corpus={} prepare_ms={:.3} index_bytes_approx={}",size,start.elapsed().as_secs_f64()*1000.0,corpus.index_bytes());
    for text in ["raster tool","raster toolintr","raster tool intr",".py main","muzy","Youtu",
        "wakacje","wakacje 2024","raster .ipynb","r:^projects/ raster tool"]{
        let query=Query::for_size(text,settings,Some(size)).unwrap();
        let start=Instant::now();
        let scalar_hits=corpus.values().iter().filter(|v|query.rank(v).is_some()).count();
        let scalar_ms=start.elapsed().as_secs_f64()*1000.0;
        let start=Instant::now();
        let (cached,stats)=corpus.search(&query,&cancel).unwrap();
        let cached_ms=start.elapsed().as_secs_f64()*1000.0;
        let start=Instant::now();
        let mut first=None;
        let (progressive,_)=corpus.search_progressive(&query,&cancel,&mut |_|{
            if first.is_none(){first=Some(start.elapsed().as_secs_f64()*1000.0);}
        }).unwrap();
        let progressive_ms=start.elapsed().as_secs_f64()*1000.0;
        assert_eq!(cached.total_matches,scalar_hits,"deep scalar {text}");
        assert_eq!(cached,progressive,"deep progressive {text}");
        let (serial_ms,auto_ms,workers)=paired_warm(&corpus,text,size,settings,&cancel);
        println!("deep {text:?} candidates={} considered={} hits={} scalar_ms={scalar_ms:.3} cached_ms={cached_ms:.3} progressive_ms={progressive_ms:.3} first_preview_ms={first:?} workers={} warm_serial_ms={serial_ms:.3} warm_auto_ms={auto_ms:.3} warm_workers={workers}",
            size,stats.considered,cached.total_matches,stats.workers);
    }

}


// Same prepared snapshot and warm necessary filter; alternate execution
// order to reduce thermal/load bias. Median of three paired timings.
fn paired_warm(corpus:&CandidateCorpus,text:&str,policy_size:usize,settings:Settings,cancel:&AtomicBool)->(f64,f64,usize){
    let serial=Query::for_size(text,Settings{threads:1,..settings},Some(policy_size)).unwrap();
    let auto=Query::for_size(text,settings,Some(policy_size)).unwrap();
    let mut serial_ms=[0.0;3];let mut auto_ms=[0.0;3];let mut workers=1;
    let _=corpus.search(&serial,cancel).unwrap();
    for i in 0..3{
        let measure=|query:&Query|{
            let start=Instant::now();
            let (result,stats)=corpus.search(query,cancel).unwrap();
            (result,start.elapsed().as_secs_f64()*1000.0,stats.workers)
        };
        let (s,a)=if i%2==0{let s=measure(&serial);let a=measure(&auto);(s,a)}
            else{let a=measure(&auto);let s=measure(&serial);(s,a)};
        assert_eq!(s.0,a.0,"warm serial/auto {text}");
        serial_ms[i]=s.1;auto_ms[i]=a.1;workers=a.2;
    }
    serial_ms.sort_by(f64::total_cmp);auto_ms.sort_by(f64::total_cmp);
    (serial_ms[1],auto_ms[1],workers)
}


fn completion(size:usize){
    use rust_common_search::{Candidate,CandidateMeta};
    let cancel=AtomicBool::new(false);
    let stems=["default","Default","debug","def","import","importlib","Path","pathlib","pattern","kwargs","configuration","Config"];
    let values:Vec<String>=(0..size).map(|i|if i<stems.len(){stems[i].to_owned()}else{
        format!("{}_{}",stems[i%stems.len()],i)
    }).collect();
    let meta:Vec<_>=(0..size).map(|i|CandidateMeta{priority:(i%4) as u8,frequency:(i%97) as u32}).collect();
    let start=Instant::now();
    let corpus=CandidateCorpus::new_with_metadata(values,meta.clone(),&cancel).unwrap();
    println!("completion_corpus={} prepare_ms={:.3} index_bytes_approx={}",size,start.elapsed().as_secs_f64()*1000.0,corpus.index_bytes());
    for text in ["def","deF","Def","iMpo","patlI","config"]{
        let q=Query::for_size(text,Settings::preset(Profile::Completion),Some(size)).unwrap();
        let start=Instant::now();
        let direct=q.search_candidates(corpus.values().iter().zip(&meta).map(|(value,m)|Candidate{
            value,priority:m.priority,frequency:m.frequency}),&cancel).unwrap();
        let stream_ms=start.elapsed().as_secs_f64()*1000.0;
        let start=Instant::now();
        let (indexed,stats)=corpus.search(&q,&cancel).unwrap();
        let indexed_ms=start.elapsed().as_secs_f64()*1000.0;
        assert_eq!(direct,indexed,"completion {text}");
        let mut first=None;
        let start=Instant::now();
        let (progressive,_)=corpus.search_progressive(&q,&cancel,&mut |_|{
            if first.is_none(){first=Some(start.elapsed().as_secs_f64()*1000.0);}
        }).unwrap();
        assert_eq!(direct,progressive,"completion progressive {text}");
        println!("completion {text:?} candidates={} considered={} hits={} workers={} stream_ms={stream_ms:.3} indexed_ms={indexed_ms:.3} progressive_ms={:.3} first_preview_ms={first:?}",
            size,stats.considered,indexed.total_matches,stats.workers,start.elapsed().as_secs_f64()*1000.0);
    }
}
