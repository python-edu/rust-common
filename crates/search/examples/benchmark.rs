//! Reproducible, dependency-free in-memory baseline. Run in release mode.
//! Dataset creation, query preparation and search are timed separately.
use rust_common_search::{Mode, Profile, Query, Settings, Strategy};
use std::{sync::atomic::AtomicBool, time::Instant};

fn main() {
    let sizes: Vec<usize> = std::env::args().skip(1).map(|s| s.parse().expect("positive size")).collect();
    let sizes = if sizes.is_empty() { vec![100, 10_000, 100_000, 1_000_000] } else { sizes };
    for size in sizes {
        assert!((1..=10_000_000).contains(&size), "size outside benchmark range");
        let start = Instant::now();
        let candidates: Vec<_> = (0..size).map(|i| {
            let topic = ["config", "python", "tutorial", "project", "model"][i % 5];
            let extension = ["rs", "toml", "md"][(i / 5) % 3];
            format!("project{}/src/{topic}_{i}.{extension}", i % 100)
        }).collect();
        println!("size={size} dataset_ms={:.3}", start.elapsed().as_secs_f64()*1000.0);
        for (mode, text) in [(Mode::Smart, "python"), (Mode::Smart, "pythn"), (Mode::Substring, "python"), (Mode::Terms, "project python"), (Mode::Prefix, "project1"), (Mode::Substring, "missing")] {
            for &strategy in if size <= 256 { &[Strategy::Auto, Strategy::TopK][..] } else { &[Strategy::Auto][..] } {
            let settings = Settings { mode, strategy, limit: 20, ..Settings::preset(Profile::Files) };
            let start = Instant::now();
            let query = Query::for_size(text, settings, Some(size)).unwrap();
            let compile = start.elapsed().as_secs_f64()*1_000_000.0;
            let cancel = AtomicBool::new(false);
            let mut timings = Vec::new();
            let warm = query.search(candidates.iter().map(String::as_str), &cancel).unwrap();
            let forced = Query::for_size(text, Settings { strategy: Strategy::TopK, ..settings }, Some(size)).unwrap();
            assert_eq!(warm, forced.search(candidates.iter().map(String::as_str), &cancel).unwrap());
            for _ in 0..10 {
                let start = Instant::now();
                let result = query.search(candidates.iter().map(String::as_str), &cancel).unwrap();
                timings.push(start.elapsed().as_secs_f64()*1000.0);
                assert_eq!(result, warm);
                std::hint::black_box(result);
            }
            timings.sort_by(f64::total_cmp);
            // Nearest-rank percentiles. Ten runs are a smoke baseline only;
            // extend sample counts for stable tail-latency comparisons.
            println!("strategy={strategy:?} plan={:?} mode={mode:?} query={text:?} matches={} limit=20 compile_us={compile:.3} min_ms={:.3} p50_ms={:.3} p95_ms={:.3}", query.plan(Some(size)), warm.total_matches, timings[0], timings[4], timings[9]);
            }
        }
    }
}
