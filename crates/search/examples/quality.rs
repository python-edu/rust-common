//! Fixed mixed-path benchmark; every measured execution must return the
//! same count and ordered page. Timings exclude corpus construction.
use rust_common_search::{CandidateCorpus,Mode,Profile,Query,Settings,Sort};
use std::{sync::atomic::AtomicBool,time::Instant};

fn main(){
    let n=std::env::args().nth(1).map(|s|s.parse::<usize>().expect("size")).unwrap_or(300_000);
    let cancel=AtomicBool::new(false);
    let start=Instant::now();
    let corpus=CandidateCorpus::new((0..n).rev().map(|i|format!("{}/{}/project{}/{}.{}",
        ["projects","03_programming","Documents","Downloads","07_foto","Hanover","Hannover","Łódź"][i%8],
        ["python/numpy","13_walidacja","config","project19","archive","project119"][i%6],
        i,["numpy","handler","config","data","report","python","answer","my_share"][i%8],
        ["html","py","md","tar.gz","rs","txt","csv"][i%7])).collect());
    println!("candidates={n} preparation_ms={:.3}",start.elapsed().as_secs_f64()*1000.0);
    for (mode,text) in [(Mode::Smart,"r:^"),(Mode::Smart,r"r:\d"),(Mode::Smart,r"r:^project r:\d"),
        (Mode::Regex,r"\d"),(Mode::Smart,"13 wali"),(Mode::Smart,"html numpy"),
        (Mode::Smart,"config project19"),(Mode::Smart,"hanower"),(Mode::Smart,"nummpy.html")]{
        for sort in [Sort::Rank,Sort::Input]{
            let settings=Settings{mode,sort,threads:1,limit:10_000,..Settings::preset(Profile::Files)};
            let q=Query::for_size(text,settings,Some(n)).unwrap();
            let reference=corpus.search(&q,&cancel).unwrap().0;
            for threads in [1,2,0]{
                let q=Query::for_size(text,Settings{threads,..settings},Some(n)).unwrap();
                for progressive in [false,true]{
                    let mut times=[0f64;3];
                    let mut workers=0;
                    for time in &mut times{
                        let start=Instant::now();
                        let (result,stats)=if progressive{corpus.search_progressive(&q,&cancel,&mut |_|{}).unwrap()}
                            else{corpus.search(&q,&cancel).unwrap()};
                        *time=start.elapsed().as_secs_f64()*1000.0;
                        workers=stats.workers;
                        assert_eq!(result,reference,"{text} {sort:?} {threads} {progressive}");
                    }
                    times.sort_by(f64::total_cmp);
                    println!("mode={mode:?} query={text:?} sort={sort:?} threads={threads} workers={workers} progressive={progressive} matches={} median_ms={:.3} min_ms={:.3} max_ms={:.3}",
                        reference.total_matches,times[1],times[0],times[2]);
                }
            }
        }
    }
}
