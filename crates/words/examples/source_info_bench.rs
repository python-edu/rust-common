//! Compare presenting eight already-ranked results with/without source info.
//! Synthetic in-memory workload, no disk access and no ranking in timed loops.
use rust_common_words::{tokens, Index, SourceInfo, SourceKind};
use std::{cmp::Reverse, hint::black_box, time::Instant};

const WORDS: [&str; 8] = [
    "shared", "project", "rare", "active", "buffer", "dictionary", "Łódź", "symbol_0_0",
];

fn main() {
    println!("words source info: release benchmark, median of 5 runs, us per 8 final lookups");
    for size in [4usize, 100, 1000, 10000] {
        let fixtures: Vec<_> = (0..size).map(|i| {
            let kind = match i {
                0 => SourceKind::CurrentBuffer,
                1 => SourceKind::OpenBuffer,
                _ if i == size-1 => SourceKind::Dictionary,
                _ => SourceKind::Project,
            };
            let mut text = format!("shared Łódź {} {}", "project ".repeat(i % 5 + 1),
                (0..100).map(|j| format!("symbol_{i}_{j}")).collect::<Vec<_>>().join(" "));
            if i == 0 { text += " active"; }
            if i == 1 { text += " buffer"; }
            if i == size-2 { text += " rare rare"; }
            if i == size-1 { text += " dictionary"; }
            // Project-only case: no higher-priority occurrence.
            if i == 0 || i == 1 { text = text.replace("project ", ""); }
            (format!("source/{i:05}"), kind, text)
        }).collect();
        let start = Instant::now();
        let mut index = Index::default();
        for (id, kind, text) in &fixtures {
            index.replace(id, 1, *kind, text);
        }
        let init_ms = start.elapsed().as_secs_f64()*1000.0;
        // Correctness oracle, deliberately independent of the production maps.
        for word in WORDS {
            let mut rows: Vec<_> = fixtures.iter().filter_map(|(id, kind, text)| {
                let n = tokens(text).filter(|token| *token == word).count() as u32;
                (n > 0).then_some((id.as_str(), *kind, n))
            }).collect();
            rows.sort_by_key(|&(id, kind, n)| (kind.priority(), Reverse(n), id));
            let expected = rows.first().map(|&(id, kind, n)| SourceInfo {
                best_source_id: id, kind, frequency: n, other_sources: (rows.len()-1) as u32,
            });
            assert_eq!(index.source_info(word), expected, "{size}: {word}");
        }
        assert!(index.source_info("missing").is_none());
        let final_rows: Vec<_> = WORDS.iter().map(|&word| {
            (word, index.words().find(|(value, _)| *value == word).map(|(_, m)| m))
        }).collect();
        let iterations = 100;
        let mut plain = Vec::new();
        let mut enriched = Vec::new();
        let mut measure = |with_sources: bool| {
            let start = Instant::now();
            for _ in 0..iterations {
                for &(word, meta) in black_box(&final_rows) {
                    black_box((word, meta));
                    if with_sources {
                        black_box(index.source_info(black_box(word)));
                    }
                }
            }
            let us = start.elapsed().as_secs_f64()*1_000_000.0 / f64::from(iterations);
            if with_sources { enriched.push(us); } else { plain.push(us); }
        };
        for repetition in 0..5 {
            measure(repetition % 2 == 0);
            measure(repetition % 2 != 0);
        }
        plain.sort_by(f64::total_cmp);
        enriched.sort_by(f64::total_cmp);
        println!("sources={size} unique_words={} initial_index_ms={init_ms:.3} baseline_us={:.3} enriched_us={:.3} extra_us={:.3} enriched_max_us={:.3} oracle=ok",
            index.words().count(), plain[2], enriched[2], enriched[2]-plain[2], enriched[4]);
    }
}
