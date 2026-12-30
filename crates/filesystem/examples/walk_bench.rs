// Fixed synthetic fixture: no user files or paths in the output.
use rust_common_filesystem::{walk, scan, EntryKind, Kind, Limits, WalkOptions};
use std::{fs, path::PathBuf, sync::atomic::AtomicBool, time::{Instant, SystemTime, UNIX_EPOCH}};
struct Tree(PathBuf);
impl Drop for Tree { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
fn main() {
    let n: usize = std::env::args().nth(1).map(|s| s.parse().unwrap()).unwrap_or(20_000);
    assert!((1..=100_000).contains(&n));
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let tree = Tree(std::env::temp_dir().join(format!("rust-common-walk-bench-{}-{stamp}", std::process::id())));
    fs::create_dir(&tree.0).unwrap();
    let mut directory_count = 0;
    for i in 0..n {
        let dir = tree.0.join(format!("project_{:05}", i / 100));
        if i % 100 == 0 { fs::create_dir(&dir).unwrap(); directory_count += 1; }
        fs::File::create(dir.join(format!("file_{i:06}.py"))).unwrap();
    }
    let cancel = AtomicBool::new(false);
    let start = Instant::now();
    let mut first = None;
    let mut count = 0;
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    let stats = walk(&tree.0, Limits::default(), &WalkOptions::default(), &cancel, |entry| {
        if first.is_none() { first = Some(start.elapsed()); }
        count += 1;
        let name = entry.relative.to_string_lossy().replace('\\', "/");
        match entry.kind { EntryKind::File => files.push(name), EntryKind::Directory => dirs.push(name), _ => panic!("unexpected link") }
        true
    }).unwrap();
    let walk_ms = start.elapsed().as_secs_f64()*1000.0;
    let start = Instant::now();
    let text_files = scan(&tree.0, Kind::Files, Limits::default(), &cancel).unwrap();
    let text_dirs = scan(&tree.0, Kind::Directories, Limits::default(), &cancel).unwrap();
    let text_ms = start.elapsed().as_secs_f64()*1000.0;
    files.sort_unstable();
    dirs.sort_unstable();
    assert_eq!(files, text_files.values);
    assert_eq!(dirs, text_dirs.values);
    assert_eq!(count, n + directory_count);
    assert_eq!(stats.candidates, count);
    assert!(stats.limit.is_none());
    println!("files={n} directories={directory_count} entries={count} first_ms={:.3} walk_ms={walk_ms:.3} two_buffered_scans_ms={text_ms:.3} parity=OK",
        first.expect("nonempty fixture").as_secs_f64()*1000.0);
}
