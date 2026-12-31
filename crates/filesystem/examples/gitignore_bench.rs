// Fixed synthetic fixture; reports timings and exact membership/count checks.
use rust_common_filesystem::{walk_with_gitignore, Limits, WalkOptions, EntryKind};
use std::{fs, path::PathBuf, sync::atomic::AtomicBool, time::{Instant, SystemTime, UNIX_EPOCH}};
struct Tree(PathBuf);
impl Drop for Tree { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

fn run(tree: &Tree, enabled: bool, expect_dirs: usize, expect_files: usize, pruned: bool) -> (f64, f64, usize) {
    let start = Instant::now();
    let mut first = None;
    let (mut dirs, mut files) = (0, 0);
    let stats = walk_with_gitignore(&tree.0, Limits::default(), &WalkOptions::default(), enabled,
        &AtomicBool::new(false), |entry| {
            if first.is_none() { first = Some(start.elapsed()); }
            if pruned {
                assert!(!entry.relative.components().next().unwrap().as_os_str().to_string_lossy().starts_with("prune"));
            }
            match entry.kind {
                EntryKind::Directory => dirs += 1,
                EntryKind::File => {
                    if pruned && entry.relative.extension().is_some_and(|s| s == "tmp") {
                        assert_eq!(entry.relative.file_name().unwrap(), "keep.tmp");
                    }
                    files += 1;
                }
                _ => panic!("unexpected link"),
            }
            true
        }).unwrap();
    assert_eq!((dirs, files), (expect_dirs, expect_files));
    assert_eq!(stats.candidates, dirs + files);
    assert!(stats.limit.is_none());
    assert_eq!(stats.inaccessible, 0);
    (first.unwrap().as_secs_f64()*1000.0, start.elapsed().as_secs_f64()*1000.0, stats.visited)
}

fn main() {
    let groups: usize = std::env::args().nth(1).map(|s| s.parse().unwrap()).unwrap_or(200);
    assert!((5..=1000).contains(&groups) && groups % 5 == 0);
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let tree = Tree(std::env::temp_dir().join(format!("rust-common-ignore-bench-{}-{stamp}", std::process::id())));
    fs::create_dir(&tree.0).unwrap();
    let mut dirs = Vec::new();
    for group in 0..groups {
        let prefix = if group % 5 == 0 { "prune" } else { "project" };
        let dir = tree.0.join(format!("{prefix}_{group:04}"));
        fs::create_dir(&dir).unwrap();
        for i in 0..100 {
            let name = if i == 0 { "keep.tmp".into() } else {
                format!("file_{i:03}.{}", if i % 2 == 0 { "tmp" } else { "py" })
            };
            fs::File::create(dir.join(name)).unwrap();
        }
        dirs.push(dir);
    }
    let total = groups*100;
    let retained = groups*4/5;
    for (case, rule) in [("no-rules", None), ("nonmatching", Some("never-match-*.txt\n")),
        ("pruned", Some("*.tmp\nprune*/\n"))] {
        if let Some(rule) = rule {
            fs::write(tree.0.join(".gitignore"), rule).unwrap();
            for dir in &dirs { fs::write(dir.join(".gitignore"), "!keep.tmp\n").unwrap(); }
        }
        for repeat in 0..5 {
            // Alternate order because filesystem caches can skew sequential comparisons.
            for enabled in if repeat % 2 == 0 { [false, true] } else { [true, false] } {
                let prune = enabled && case == "pruned";
                let (d, f) = if prune { (retained, retained*51) } else { (groups, total) };
                let (first, elapsed, visited) = run(&tree, enabled, d, f, prune);
                println!("case={case} repeat={repeat} enabled={enabled} first_ms={first:.3} total_ms={elapsed:.3} visited={visited} dirs={d} files={f} parity=OK");
            }
        }
    }
}
