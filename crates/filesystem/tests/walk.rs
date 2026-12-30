use rust_common_filesystem::{walk, EntryKind, Limits, ScanError, ScanOptions, WalkOptions, scan_with_options, Kind};
use std::{fs, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering}, time::{SystemTime, UNIX_EPOCH}};

struct Tree(PathBuf);
impl Tree {
    fn new() -> Self {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("rust-common-walk-{}-{stamp}", std::process::id()));
        fs::create_dir(&root).unwrap();
        for dir in ["one/deep", ".hidden", "technical", ".ssh"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        for file in ["main.py", "one/file2.py", "one/deep/file10.py", ".private", ".hidden/normal", "technical/example", ".ssh/key"] {
            fs::write(root.join(file), b"never read").unwrap();
        }
        Self(root)
    }
}
impl Drop for Tree {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

#[test]
fn mixed_breadth_first_and_independent_hidden_flags() {
    let tree = Tree::new();
    let mut options = WalkOptions::default();
    options.filters.excluded_dir_names.push("technical".into());
    let collect = |options: &WalkOptions| {
        let mut entries = Vec::new();
        let stats = walk(&tree.0, Limits::default(), options, &AtomicBool::new(false),
            |entry| { entries.push(entry); true }).unwrap();
        assert_eq!(stats.candidates, entries.len());
        assert_eq!(stats.optional_excluded_dirs, 1);
        assert!(entries.windows(2).all(|pair| pair[0].relative.components().count() <= pair[1].relative.components().count()));
        assert!(!entries.iter().any(|entry| entry.relative.starts_with(".ssh") || entry.relative.starts_with("technical")));
        entries
    };
    let has = |entries: &[rust_common_filesystem::Entry], name: &str, kind| {
        entries.iter().any(|entry| entry.relative == Path::new(name) && entry.kind == kind)
    };
    let entries = collect(&options);
    assert!(has(&entries, "one", EntryKind::Directory));
    assert!(has(&entries, "one/deep/file10.py", EntryKind::File));
    assert!(!has(&entries, ".private", EntryKind::File));
    assert!(!has(&entries, ".hidden", EntryKind::Directory));
    options.hidden_files = true;
    let entries = collect(&options);
    assert!(has(&entries, ".private", EntryKind::File));
    assert!(!has(&entries, ".hidden", EntryKind::Directory));
    options.hidden_files = false;
    options.hidden_directories = true;
    let entries = collect(&options);
    assert!(!has(&entries, ".private", EntryKind::File));
    assert!(has(&entries, ".hidden", EntryKind::Directory));
    assert!(has(&entries, ".hidden/normal", EntryKind::File));
    assert!(matches!(walk(&tree.0.join(".ssh"), Limits::default(), &options, &AtomicBool::new(false), |_| true), Err(ScanError::Io(_))));
}

#[test]
fn callback_cancellation_limits_and_buffered_compatibility() {
    let tree = Tree::new();
    let options = WalkOptions { hidden_files: true, hidden_directories: true, include_links: false,
        filters: ScanOptions::all(), ..WalkOptions::default() };
    let cancel = AtomicBool::new(false);
    let mut stream = Vec::new();
    let stats = walk(&tree.0, Limits::default(), &options, &cancel, |entry| {
        stream.push((entry.relative, entry.kind)); true
    }).unwrap();
    let mut files = scan_with_options(&tree.0, Kind::Files, Limits::default(), &options.filters, &cancel).unwrap().values;
    let mut dirs = scan_with_options(&tree.0, Kind::Directories, Limits::default(), &options.filters, &cancel).unwrap().values;
    files.sort();
    dirs.sort();
    let mut streamed_files: Vec<_> = stream.iter().filter(|(_, kind)| *kind == EntryKind::File)
        .map(|(path, _)| path.to_string_lossy().replace('\\', "/")).collect();
    let mut streamed_dirs: Vec<_> = stream.iter().filter(|(_, kind)| *kind == EntryKind::Directory)
        .map(|(path, _)| path.to_string_lossy().replace('\\', "/")).collect();
    streamed_files.sort();
    streamed_dirs.sort();
    assert_eq!(streamed_files, files);
    assert_eq!(streamed_dirs, dirs);
    assert_eq!(stats.candidates, stream.len());

    let mut visited = 0;
    let result = walk(&tree.0, Limits::default(), &options, &cancel, |_| { visited += 1; false });
    assert!(matches!(result, Err(ScanError::Cancelled)));
    assert_eq!(visited, 1);
    let result = walk(&tree.0, Limits::default(), &options, &cancel, |_| {
        cancel.store(true, Ordering::Relaxed); true
    });
    assert!(matches!(result, Err(ScanError::Cancelled)));
    cancel.store(false, Ordering::Relaxed);
    let result = walk(&tree.0, Limits { max_candidates: 2, ..Limits::default() }, &options, &cancel, |_| true).unwrap();
    assert_eq!(result.candidates, 2);
    assert_eq!(result.limit, Some("candidates"));
    let result = walk(&tree.0, Limits { max_depth: 1, ..Limits::default() }, &options, &cancel, |entry| {
        assert_eq!(entry.relative.components().count(), 1);
        true
    }).unwrap();
    assert!(result.depth_skipped > 0);
}

#[cfg(unix)]
#[test]
fn native_nonunicode_and_link_kinds_without_recursion() {
    use std::{ffi::OsString, os::unix::{ffi::OsStringExt, fs::symlink}};
    let tree = Tree::new();
    let odd = OsString::from_vec(vec![b'x', 0xff]);
    fs::write(tree.0.join(&odd), b"").unwrap();
    symlink(&tree.0, tree.0.join("cycle")).unwrap();
    symlink("does-not-exist", tree.0.join("broken")).unwrap();
    symlink("main.py", tree.0.join("good")).unwrap();
    let mut entries = Vec::new();
    let stats = walk(&tree.0, Limits::default(), &WalkOptions::default(), &AtomicBool::new(false),
        |entry| { entries.push(entry); true }).unwrap();
    assert!(entries.iter().any(|e| e.relative == Path::new(&odd) && e.kind == EntryKind::File));
    for (name, kind) in [("cycle", EntryKind::Link), ("good", EntryKind::Link), ("broken", EntryKind::BrokenLink)] {
        assert!(entries.iter().any(|e| e.relative == Path::new(name) && e.kind == kind));
    }
    assert_eq!(stats.symlinks, 3);
    assert!(!entries.iter().any(|e| e.relative.starts_with("cycle") && e.relative != Path::new("cycle")));
}

#[cfg(windows)]
#[test]
fn windows_hidden_attributes_are_independent() {
    let tree = Tree::new();
    for name in ["main.py", "one"] {
        let status = std::process::Command::new("attrib.exe").arg("+H").arg(tree.0.join(name)).status().unwrap();
        assert!(status.success());
    }
    let get = |options: &WalkOptions| {
        let mut entries = Vec::new();
        walk(&tree.0, Limits::default(), options, &AtomicBool::new(false),
            |entry| { entries.push(entry.relative); true }).unwrap();
        entries
    };
    let mut options = WalkOptions::default();
    let entries = get(&options);
    assert!(!entries.contains(&PathBuf::from("main.py")));
    assert!(!entries.iter().any(|p| p.starts_with("one")));
    options.hidden_files = true;
    let entries = get(&options);
    assert!(entries.contains(&PathBuf::from("main.py")));
    assert!(!entries.iter().any(|p| p.starts_with("one")));
    options.hidden_files = false;
    options.hidden_directories = true;
    let entries = get(&options);
    assert!(!entries.contains(&PathBuf::from("main.py")));
    assert!(entries.contains(&PathBuf::from("one/file2.py")));
}

#[cfg(windows)]
#[test]
fn windows_links_when_creation_is_allowed() {
    use std::os::windows::fs::{symlink_dir, symlink_file};
    let tree = Tree::new();
    if let Err(e) = symlink_file(tree.0.join("main.py"), tree.0.join("good")) {
        // Link creation needs Developer Mode or the corresponding privilege.
        eprintln!("Windows symlink fixture unavailable: {e}");
        return;
    }
    symlink_file(tree.0.join("missing"), tree.0.join("broken")).unwrap();
    symlink_dir(&tree.0, tree.0.join("cycle")).unwrap();
    let mut entries = Vec::new();
    let stats = walk(&tree.0, Limits::default(), &WalkOptions::default(), &AtomicBool::new(false),
        |entry| { entries.push(entry); true }).unwrap();
    for (name, kind) in [("cycle", EntryKind::Link), ("good", EntryKind::Link), ("broken", EntryKind::BrokenLink)] {
        assert!(entries.iter().any(|e| e.relative == Path::new(name) && e.kind == kind));
    }
    assert_eq!(stats.symlinks, 3);
    assert!(!entries.iter().any(|e| e.relative.starts_with("cycle") && e.relative != Path::new("cycle")));
}
