//! Reproducible warm ranking/limit benchmark. All smaller top-k lists
//! must be prefixes of a larger result with the same exact match count.
use rust_common_search::{CandidateCorpus,Profile,Query,Settings,Sort};
use std::{sync::atomic::AtomicBool,time::Instant};
fn main(){
    let n=std::env::args().nth(1).map(|s|s.parse::<usize>().expect("size")).unwrap_or(1_000_000);
    let cancel=AtomicBool::new(false);
    let corpus=CandidateCorpus::new((0..n).map(|i|format!("project{}/{}_{:08}.{}",
        i%37,["my_share","my-share","myshare","share","config","report"][i%6],i,
        ["py","md","py","rs"][i%4])).collect());
    for text in ["*.py",".py$","myshare","my-share","config"]{
        for sort in [Sort::Rank,Sort::Natural,Sort::Input]{
            let settings=Settings{sort,limit:10_000,..Settings::preset(Profile::Files)};
            let q=Query::new(text,settings).unwrap();
            let (reference,_)=corpus.search(&q,&cancel).unwrap();
            for limit in [50,100,1000,10_000]{
                let q=Query::new(text,Settings{limit,..settings}).unwrap();
                let start=Instant::now();
                let (r,stats)=corpus.search(&q,&cancel).unwrap();
                let elapsed=start.elapsed().as_secs_f64()*1000.0;
                assert_eq!(r.total_matches,reference.total_matches);
                assert_eq!(r.hits.as_slice(),&reference.hits[..r.hits.len()]);
                println!("query={text:?} sort={sort:?} limit={limit} matches={} considered={} workers={} ms={elapsed:.3}",r.total_matches,stats.considered,stats.workers);
            }
        }
    }
}
