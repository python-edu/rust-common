use rust_common_filesystem::{
    scan_with_gitignore, scan_with_options, scan_project_text_with_gitignore,
    walk, walk_with_gitignore, EntryKind, Kind, Limits, ScanError, ScanOptions, WalkOptions,
};
use std::{collections::BTreeSet, fs, path::{Path, PathBuf}, process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering}, time::{SystemTime, UNIX_EPOCH}};

struct Tree(PathBuf);
impl Tree {
    fn new() -> Self {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("rust-common-ignore-{}-{stamp}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn write(&self, name: &str, data: impl AsRef<[u8]>) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }
}
impl Drop for Tree {
    fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
}

const FILES: &[&str] = &[
    "root-only.py", "normal.py", "drop.tmp", "keep.tmp", "#hash.py", "!literal.py",
    "a.bak", "c.bak", "build-cache/rescue.py", "technical/file.py", ".ssh/key.py",
    ".hidden/normal.py", ".dot.py", "secret.py",
    "nested/root-only.py", "nested/recover.tmp", "nested/keep.tmp", "nested/local.py",
    "nested/file.log", "nested/deep/keep.tmp", "nested/deep/local.py",
    "sibling/recover.tmp", "sibling/local.py", "sibling/file.log", "sibling/generated/code.py",
    "restore/keep/read.py", "restore/drop/read.py",
];
fn fixture() -> Tree {
    let t = Tree::new();
    t.write(".gitignore", concat!(
        "# comment\r\n*.tmp\r\n!keep.tmp\r\n/root-only.py\r\n",
        "build-cache/\r\n!build-cache/rescue.py\r\n",
        "nested/*.log\r\n**/generated/*.py\r\nrestore/*\r\n!restore/keep/\r\n",
        "\\#hash.py\r\n\\!literal.py\r\n[ab].bak\r\n",
        "!technical/\r\n!.ssh/\r\n!.hidden/\r\n!.dot.py\r\n"));
    t.write("nested/.gitignore", "!recover.tmp\nkeep.tmp\n/local.py\n");
    t.write("nested/deep/.gitignore", "!keep.tmp\n");
    // Must never read this file (parent directory was excluded).
    t.write("build-cache/.gitignore", "!rescue.py\n");
    for &name in FILES { t.write(name, "fixture"); }
    t
}

fn native(t: &Tree, options: &WalkOptions, respect: bool) -> (BTreeSet<PathBuf>, usize) {
    let mut names = BTreeSet::new();
    let stats = walk_with_gitignore(&t.0, Limits::default(), options, respect, &AtomicBool::new(false),
        |entry| { names.insert(entry.relative); true }).unwrap();
    assert_eq!(names.len(), stats.candidates);
    (names, stats.excluded_dirs)
}

#[test]
fn nested_precedence_glob_negation_and_pruning() {
    let t = fixture();
    let opts = ScanOptions::all();
    let found = scan_with_gitignore(&t.0, Kind::Files, Limits::default(), &opts, true,
        &AtomicBool::new(false)).unwrap();
    for kept in ["normal.py", "keep.tmp", "c.bak", "nested/root-only.py", "nested/recover.tmp",
        "nested/deep/keep.tmp", "nested/deep/local.py", "sibling/local.py", "sibling/file.log",
        "technical/file.py", ".hidden/normal.py", ".dot.py", "restore/keep/read.py"] {
        assert!(found.values.iter().any(|p| p == kept), "missing {kept}");
    }
    for removed in ["root-only.py", "drop.tmp", "#hash.py", "!literal.py", "a.bak",
        "build-cache/rescue.py", "nested/keep.tmp", "nested/local.py", "nested/file.log",
        "sibling/recover.tmp", "sibling/generated/code.py", ".ssh/key.py", "restore/drop/read.py"] {
        assert!(!found.values.iter().any(|p| p == removed), "unexpected {removed}");
    }
    assert!(found.stats.excluded_dirs >= 2); // ignored parent + credential directory
    assert!(found.stats.filtered_files > 0);
    let dirs = scan_with_gitignore(&t.0, Kind::Directories, Limits::default(), &opts, true,
        &AtomicBool::new(false)).unwrap();
    assert!(!dirs.values.iter().any(|v| v == "build-cache" || v == ".ssh"));
    let scan = scan_with_options(&t.0, Kind::Files, Limits::default(), &opts, &AtomicBool::new(false)).unwrap();
    let off = scan_with_gitignore(&t.0, Kind::Files, Limits::default(), &opts, false, &AtomicBool::new(false)).unwrap();
    assert_eq!(scan.values, off.values);
    assert!(off.values.contains(&"build-cache/rescue.py".to_owned()));
    assert!(off.values.contains(&"drop.tmp".to_owned()));
}

#[test]
fn walk_and_buffered_parity_filter_precedence_and_project_text() {
    let t = fixture();
    let mut opts = WalkOptions { hidden_files: true, hidden_directories: true, filters: ScanOptions::all(),
        include_links: false, ..WalkOptions::default() };
    let mut files = BTreeSet::new();
    let mut dirs = BTreeSet::new();
    let mut depths = Vec::new();
    walk_with_gitignore(&t.0, Limits::default(), &opts, true, &AtomicBool::new(false), |entry| {
        depths.push(entry.relative.components().count());
        match entry.kind {
            EntryKind::File => { files.insert(entry.relative); }
            EntryKind::Directory => { dirs.insert(entry.relative); }
            _ => panic!("unexpected link"),
        }
        true
    }).unwrap();
    assert!(depths.windows(2).all(|p| p[0] <= p[1]));
    for (kind, streamed) in [(Kind::Files, files), (Kind::Directories, dirs)] {
        let scan = scan_with_gitignore(&t.0, kind, Limits::default(), &opts.filters, true,
            &AtomicBool::new(false)).unwrap();
        assert_eq!(streamed, scan.values.iter().map(|p| PathBuf::from(p.as_str())).collect::<BTreeSet<_>>());
    }

    opts.filters.skip_technical_dirs = true;
    opts.filters.excluded_dir_names.push("technical".into());
    opts.hidden_files = false;
    opts.hidden_directories = false;
    let (names, _) = native(&t, &opts, true);
    for name in [".gitignore", ".hidden", ".dot.py", "technical", ".ssh", "drop.tmp"] {
        assert!(!names.contains(Path::new(name)), "{name}");
    }
    assert!(names.contains(Path::new("nested/recover.tmp")));
    opts.filters.include_technical_dirs.push("technical".into());
    assert!(native(&t, &opts, true).0.contains(Path::new("technical/file.py")));
    opts.hidden_directories = true;
    assert!(native(&t, &opts, true).0.contains(Path::new(".hidden/normal.py")));
    assert!(!native(&t, &opts, true).0.contains(Path::new(".dot.py")));
    opts.hidden_files = true;
    opts.hidden_directories = false;
    assert!(native(&t, &opts, true).0.contains(Path::new(".dot.py")));
    assert!(!native(&t, &opts, true).0.contains(Path::new(".hidden/normal.py")));

    let project = scan_project_text_with_gitignore(&t.0, Limits::default(), &opts.filters, true,
        &AtomicBool::new(false)).unwrap();
    for name in ["normal.py", "nested/root-only.py", "nested/deep/local.py"] {
        assert!(project.values.contains(&name.to_owned()), "{name}");
    }
    for name in ["root-only.py", "secret.py", ".dot.py", ".hidden/normal.py", "nested/recover.tmp"] {
        assert!(!project.values.contains(&name.to_owned()), "{name}");
    }
}

#[test]
fn disabled_walk_is_legacy_and_rules_are_loaded_once_per_scan() {
    let t = Tree::new();
    t.write(".gitignore", "*.tmp\n");
    for name in ["a.tmp", "b.tmp", "first.py", "second.py"] { t.write(name, ""); }
    let opts = WalkOptions::default();
    let cancel = AtomicBool::new(false);
    let mut old = BTreeSet::new();
    walk(&t.0, Limits::default(), &opts, &cancel, |entry| { old.insert(entry.relative); true }).unwrap();
    assert_eq!(old, native(&t, &opts, false).0);
    let mut seen = Vec::new();
    walk_with_gitignore(&t.0, Limits::default(), &opts, true, &cancel, |entry| {
        // Modify rules after the first result; this scan must keep its snapshot.
        if seen.is_empty() { t.write(".gitignore", ""); }
        seen.push(entry.relative);
        true
    }).unwrap();
    assert_eq!(seen.len(), 2);
    assert!(seen.iter().all(|p| p.extension().unwrap() == "py"));
    assert_eq!(native(&t, &opts, true).0.len(), 4);
}

#[test]
fn cancel_limits_and_ignored_subtree_are_preserved() {
    let t = Tree::new();
    t.write(".gitignore", "skip/\n");
    for i in 0..100 { t.write(&format!("skip/{i}.py"), ""); }
    t.write("a.py", "");
    t.write("b.py", "");
    let opts = WalkOptions::default();
    let cancel = AtomicBool::new(false);
    let stats = walk_with_gitignore(&t.0, Limits::default(), &opts, true, &cancel, |_| true).unwrap();
    assert_eq!(stats.visited, 4); // root rule, ignored dir, two files
    assert_eq!(stats.candidates, 2);
    assert_eq!(stats.excluded_dirs, 1);
    let limited = walk_with_gitignore(&t.0, Limits { max_candidates: 1, ..Limits::default() },
        &opts, true, &cancel, |_| true).unwrap();
    assert_eq!(limited.limit, Some("candidates"));
    assert_eq!(limited.candidates, 1);
    assert!(matches!(walk_with_gitignore(&t.0, Limits::default(), &opts, true, &cancel,
        |_| false), Err(ScanError::Cancelled)));
    assert!(matches!(walk_with_gitignore(&t.0, Limits::default(), &opts, true, &cancel,
        |_| { cancel.store(true, Ordering::Relaxed); true }), Err(ScanError::Cancelled)));
    assert!(matches!(scan_with_gitignore(&t.0, Kind::Files, Limits::default(), &opts.filters,
        true, &cancel), Err(ScanError::Cancelled)));
}

#[test]
fn malformed_rule_file_reports_error_and_keeps_valid_prefix() {
    let t = Tree::new();
    t.write(".gitignore", b"omit.py\n\xff\n");
    t.write("omit.py", "");
    t.write("keep.py", "");
    let scan = scan_with_gitignore(&t.0, Kind::Files, Limits::default(), &ScanOptions::all(), true,
        &AtomicBool::new(false)).unwrap();
    assert_eq!(scan.stats.inaccessible, 1);
    assert!(!scan.values.contains(&"omit.py".into()));
    assert!(scan.values.contains(&"keep.py".into()));
}

#[test]
fn parity_with_git_check_ignore_when_available() {
    let t = fixture();
    let version = Command::new("git").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status();
    if version.is_err() { eprintln!("Git unavailable; skipping external oracle"); return; }
    assert!(Command::new("git").args(["init", "-q", "--template="]).current_dir(&t.0).status().unwrap().success());
    // Exclude Git's global config from the oracle; no tracked names or info/exclude fixture rules.
    let scan = scan_with_gitignore(&t.0, Kind::Files, Limits::default(), &ScanOptions::all(), true,
        &AtomicBool::new(false)).unwrap();
    let empty = t.0.join("empty-global");
    fs::write(&empty, "").unwrap();
    for &name in FILES {
        if name.starts_with(".ssh/") { continue; } // extra protection, intentionally not Git semantics
        let status = Command::new("git").arg("-c").arg(format!("core.excludesFile={}", empty.display()))
            .args(["-c", "core.ignoreCase=false", "check-ignore", "--no-index", "-q", "--", name])
            .current_dir(&t.0).status().unwrap();
        assert!(matches!(status.code(), Some(0 | 1)), "git check-ignore failed: {name}");
        assert_eq!(!scan.values.iter().any(|p| p == name), status.success(), "Git parity: {name}");
    }
}

#[cfg(unix)]
#[test]
fn ignored_links_are_not_followed_and_rule_symlinks_are_not_read() {
    use std::os::unix::fs::symlink;
    let t = Tree::new();
    t.write("rules", "keep.py\n");
    t.write("keep.py", "");
    symlink("rules", t.0.join(".gitignore")).unwrap();
    let opts = WalkOptions::default();
    assert!(native(&t, &opts, true).0.contains(Path::new("keep.py")));
    fs::remove_file(t.0.join(".gitignore")).unwrap();
    t.write(".gitignore", "link\n");
    symlink(&t.0, t.0.join("link")).unwrap();
    assert!(!native(&t, &opts, true).0.contains(Path::new("link")));
}

#[cfg(windows)]
#[test]
fn windows_hidden_attributes_do_not_bypass_ignore() {
    let t = Tree::new();
    t.write(".gitignore", "drop.py\n!show.py\n");
    t.write("drop.py", "");
    t.write("show.py", "");
    for name in ["drop.py", "show.py"] {
        assert!(Command::new("attrib.exe").arg("+H").arg(t.0.join(name)).status().unwrap().success());
    }
    let mut opts = WalkOptions::default();
    assert!(!native(&t, &opts, true).0.contains(Path::new("show.py")));
    opts.hidden_files = true;
    assert!(native(&t, &opts, true).0.contains(Path::new("show.py")));
    assert!(!native(&t, &opts, true).0.contains(Path::new("drop.py")));
}
