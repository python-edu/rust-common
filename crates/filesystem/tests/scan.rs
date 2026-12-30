use rust_common_filesystem::{scan, Kind, Limits, ScanError};
use std::{fs, path::PathBuf, sync::atomic::AtomicBool, time::{SystemTime,UNIX_EPOCH}};

struct Tree(PathBuf);
impl Tree {
    fn new() -> Self {
        let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("rust-common-fs-{}-{stamp}",std::process::id()));
        fs::create_dir(&root).unwrap();
        fs::create_dir_all(root.join("projekty/projekt19")).unwrap();
        fs::create_dir_all(root.join(".ssh")).unwrap();
        fs::write(root.join("projekty/projekt19/config.py"),b"not read").unwrap();
        fs::write(root.join("Łódź.pdf"),b"not read").unwrap();
        fs::write(root.join(".ssh/key"),b"not read").unwrap();
        Self(root)
    }
}
impl Drop for Tree { fn drop(&mut self){let _=fs::remove_dir_all(&self.0);} }

#[test]
fn files_and_directories_are_relative_and_credential_stores_excluded(){
    let tree=Tree::new();
    #[cfg(unix)] std::os::unix::fs::symlink(&tree.0,tree.0.join("cycle")).unwrap();
    let cancel=AtomicBool::new(false);
    let files=scan(&tree.0,Kind::Files,Limits::default(),&cancel).unwrap();
    assert_eq!(files.values,["projekty/projekt19/config.py","Łódź.pdf"]);
    assert_eq!(files.stats.excluded_dirs,1);
    #[cfg(unix)] assert_eq!(files.stats.symlinks,1);
    let dirs=scan(&tree.0,Kind::Directories,Limits::default(),&cancel).unwrap();
    assert_eq!(dirs.values,["projekty","projekty/projekt19"]);
    assert!(matches!(scan(&tree.0.join(".ssh"),Kind::Files,Limits::default(),&cancel),Err(ScanError::Io(_))));
}

#[test]
fn visited_candidate_and_byte_limits_and_cancel_are_explicit(){
    let tree=Tree::new();
    let cancel=AtomicBool::new(false);
    let candidates=scan(&tree.0,Kind::Files,Limits{max_candidates:1,..Limits::default()},&cancel).unwrap();
    assert_eq!(candidates.values.len(),1);
    assert_eq!(candidates.stats.limit,Some("candidates"));
    let bytes=scan(&tree.0,Kind::Files,Limits{max_candidate_bytes:1,..Limits::default()},&cancel).unwrap();
    assert_eq!(bytes.stats.limit,Some("candidate_bytes"));
    let visited=scan(&tree.0,Kind::Files,Limits{max_visited:1,..Limits::default()},&cancel).unwrap();
    assert_eq!(visited.stats.limit,Some("visited"));
    assert!(matches!(scan(&tree.0,Kind::Files,Limits::default(),&AtomicBool::new(true)),Err(ScanError::Cancelled)));
}

#[test]
fn optional_directory_noise_is_configurable_and_root_can_be_selected(){
    use rust_common_filesystem::{scan_with_options,ScanOptions};
    let tree=Tree::new();
    fs::create_dir_all(tree.0.join("node_modules/package")).unwrap();
    fs::create_dir_all(tree.0.join("custom")).unwrap();
    fs::write(tree.0.join("node_modules/package/index.js"),b"").unwrap();
    fs::write(tree.0.join("custom/readme.md"),b"").unwrap();
    let cancel=AtomicBool::new(false);
    let default=scan(&tree.0,Kind::Files,Limits::default(),&cancel).unwrap();
    assert!(!default.values.contains(&"node_modules/package/index.js".to_string()));
    let all=scan_with_options(&tree.0,Kind::Files,Limits::default(),&ScanOptions::all(),&cancel).unwrap();
    assert!(all.values.contains(&"node_modules/package/index.js".to_string()));
    let mut options=ScanOptions::interactive();
    options.excluded_dir_names.push("custom".into());
    let filtered=scan_with_options(&tree.0,Kind::Files,Limits::default(),&options,&cancel).unwrap();
    assert_eq!(filtered.stats.optional_excluded_dirs,2);
    assert!(!filtered.values.iter().any(|v|v.starts_with("node_modules/")||v.starts_with("custom/")||v.starts_with(".ssh/")));
    options.include_technical_dirs.push("node_modules".into());
    let partial=scan_with_options(&tree.0,Kind::Files,Limits::default(),&options,&cancel).unwrap();
    assert!(partial.values.contains(&"node_modules/package/index.js".to_string()));
    assert!(!partial.values.iter().any(|v|v.starts_with("custom/")||v.starts_with(".ssh/")));
    let chosen=scan_with_options(&tree.0.join("node_modules"),Kind::Files,Limits::default(),&options,&cancel).unwrap();
    assert_eq!(chosen.values,["package/index.js"]);
    assert!(scan_with_options(&tree.0.join(".ssh"),Kind::Files,Limits::default(),&options,&cancel).is_err());
}

#[test]
fn built_in_library_and_tool_cache_exclusions_can_be_overridden(){
    use rust_common_filesystem::{scan_with_options,ScanOptions};
    let tree=Tree::new();
    for dir in ["envs/demo/lib/site-packages","project/.pytest_cache","project/.ipynb_checkpoints","project/envs"]{
        fs::create_dir_all(tree.0.join(dir)).unwrap();
        fs::write(tree.0.join(dir).join("example.py"),b"").unwrap();
    }
    let cancel=AtomicBool::new(false);
    let default=scan(&tree.0,Kind::Files,Limits::default(),&cancel).unwrap();
    assert_eq!(default.stats.optional_excluded_dirs,3);
    assert!(default.values.iter().any(|v|v=="project/envs/example.py"));
    assert!(!default.values.iter().any(|v|v.contains("site-packages")||v.contains(".pytest_cache")||v.contains(".ipynb_checkpoints")));
    let mut options=ScanOptions::default();
    options.include_technical_dirs.push("site-packages".into());
    let partial=scan_with_options(&tree.0,Kind::Files,Limits::default(),&options,&cancel).unwrap();
    assert!(partial.values.iter().any(|v|v.contains("site-packages")));
    assert!(!partial.values.iter().any(|v|v.contains(".pytest_cache")));
    let all=scan_with_options(&tree.0,Kind::Files,Limits::default(),&ScanOptions::all(),&cancel).unwrap();
    assert!(all.values.iter().any(|v|v.contains(".pytest_cache")));
    assert!(all.values.iter().any(|v|v.contains(".ipynb_checkpoints")));
}
