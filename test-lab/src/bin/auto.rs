//! Headless repeatable quality/timing suite. Does not launch GUI or read
//! user's data; writes the same versioned report schema as the lab.
use rust_common_test_lab::{datasets::{generate, standard_jobs, Kind, KINDS, SIZES}, default_report_dir, mode_name, run_with_words, word_data, Report, RunInput, STANDARD_REPEATS};
use std::{sync::atomic::AtomicBool, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<usize> = std::env::args().skip(1).map(|s| s.parse()).collect::<Result<_, _>>()?;
    let sizes = if args.is_empty() { vec![100, 10_000] } else { args };
    if sizes.iter().any(|n| !SIZES.contains(n)) {
        return Err("sizes must be 100, 10000, 100000 or 1000000".into());
    }
    let dir = default_report_dir();
    if !dir.is_dir() { return Err(format!("report directory does not exist: {}", dir.display()).into()); }
    let cancel = AtomicBool::new(false);
    let tools=rust_common_test_lab::comparison::Tools::detect();
    eprintln!("Native tools: {}",tools.versions());
    let total: usize = KINDS.iter().map(|kind| standard_jobs(*kind).len()).sum::<usize>() * sizes.len();
    let mut runs = Vec::with_capacity(total);
    let started = Instant::now();
    for size in sizes {
        for kind in KINDS {
            let time = Instant::now();
            let (candidates,meta)=if kind==Kind::Words{
                let data=word_data::synthetic(size);(data.values,Some(data.meta))
            }else{(generate(kind,size),None)};
            let bytes = candidates.iter().map(String::len).sum();
            let mut generation_ms = Some(time.elapsed().as_secs_f64()*1000.0);
            eprintln!("{} / {} candidates: {}", runs.len(), total, kind.id());
            let comparison=tools.prepare(kind,&candidates,&cancel);
            for (query,mode,target) in standard_jobs(kind) {
                    let mut run=||run_with_words(RunInput {settings:None,
                        request_id: runs.len() as u64 + 1, kind, mode, query,
                        target: Some(target), standard: true, candidates: &candidates,
                        candidate_bytes: bytes, dataset_build_ms: generation_ms.take(),
                        repeats: STANDARD_REPEATS, cancel: &cancel,
                    },meta.as_deref());
                    let result=if mode==rust_common_search::Mode::Smart{
                        let (result,comparisons)=comparison.parallel(&candidates,kind,query,Some(target),&cancel,run);
                        let mut result=result?;
                        result.comparisons=comparisons;
                        result.comparisons.push(rust_common_test_lab::comparison::legacy_baseline(&candidates,kind,query,Some(target),&cancel));
                        result
                    }else{run()?};
                    eprintln!("{}/{} {} {} {:?}: {} hits, {:.3} ms, target={:?}",
                        runs.len()+1,total,kind.id(),mode_name(mode),query,
                        result.total_matches,result.median_ms,result.intended_target_position);
                    runs.push(result);
            }
        }
    }
    let report = Report::new(&runs, "Automated standard suite; fixed synthetic datasets.");
    let path = report.save(&dir)?;
    println!("Completed {} searches ({} timing samples each) in {:.2} s", runs.len(), STANDARD_REPEATS, started.elapsed().as_secs_f64());
    println!("Report: {}", path.display());
    Ok(())
}
