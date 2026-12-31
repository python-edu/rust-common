//! Per-scan, inherited .gitignore matchers. Only the walker owns traversal.
use super::{reparse, ScanError, Stats};
use ignore::{gitignore::{Gitignore, GitignoreBuilder}, Match};
use std::{fs, io::{self, BufRead, BufReader}, path::Path, rc::Rc,
    sync::atomic::{AtomicBool, Ordering}};

#[derive(Clone, Default)]
pub(super) struct Rules(Option<Rc<Level>>);

struct Level {
    matcher: Gitignore,
    parent: Rules,
}

fn check_cancel(cancel: &AtomicBool) -> Result<(), ScanError> {
    if cancel.load(Ordering::Relaxed) { Err(ScanError::Cancelled) } else { Ok(()) }
}

impl Rules {
    // One lookup for each entered directory, never for each candidate.
    // Siblings without their own rule file share the same chain of matchers.
    pub(super) fn in_directory(&self, dir: &Path, enabled: bool,
        cancel: &AtomicBool, stats: &mut Stats) -> Result<Self, ScanError>
    {
        if !enabled { return Ok(self.clone()); }
        check_cancel(cancel)?;
        let path = dir.join(".gitignore");
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() => {
                match reparse(&path) {
                    Ok(false) => {},
                    Ok(true) => return Ok(self.clone()),
                    Err(_) => { stats.inaccessible += 1; return Ok(self.clone()); }
                }
            }
            Ok(_) => return Ok(self.clone()), // no symlinks, directories, or special files
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(self.clone()),
            Err(_) => { stats.inaccessible += 1; return Ok(self.clone()); }
        }
        let file = match fs::File::open(&path) {
            Ok(file) => file,
            Err(_) => { stats.inaccessible += 1; return Ok(self.clone()); }
        };
        let mut builder = GitignoreBuilder::new(dir);
        let mut bad = false;
        // Match compilation uses ignore, not a local glob parser. Read once,
        // checking cancellation between lines and before/after compilation.
        for (index, line) in BufReader::new(file).lines().enumerate() {
            check_cancel(cancel)?;
            let line = match line {
                Ok(line) => line,
                Err(_) => { bad = true; break; }
            };
            let line = if index == 0 { line.strip_prefix('\u{feff}').unwrap_or(&line) } else { &line };
            if builder.add_line(Some(path.clone()), line).is_err() { bad = true; }
        }
        check_cancel(cancel)?;
        let matcher = builder.build();
        check_cancel(cancel)?;
        match matcher {
            Ok(matcher) => {
                if bad { stats.inaccessible += 1; }
                if matcher.is_empty() { return Ok(self.clone()); }
                Ok(Self(Some(Rc::new(Level { matcher, parent: self.clone() }))))
            }
            Err(_) => { stats.inaccessible += 1; Ok(self.clone()) }
        }
    }

    pub(super) fn ignores(&self, path: &Path, is_dir: bool) -> bool {
        let mut current = self.0.as_deref();
        while let Some(level) = current {
            // Each matcher is scoped to its own directory. Last matching
            // rule in the closest file wins; no match inherits parent rules.
            match level.matcher.matched(path, is_dir) {
                Match::Ignore(_) => return true,
                Match::Whitelist(_) => return false,
                Match::None => current = level.parent.0.as_deref(),
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn level(root: &str, patterns: &[&str], parent: Rules) -> Rules {
        let mut builder = GitignoreBuilder::new(root);
        for pattern in patterns { builder.add_line(None, pattern).unwrap(); }
        Rules(Some(Rc::new(Level { matcher: builder.build().unwrap(), parent })))
    }

    #[test]
    fn closest_match_wins_and_no_match_inherits() {
        let parent = level("root", &["*.tmp", "!keep.tmp", "cache/"], Rules::default());
        let child = level("root/sub", &["!recover.tmp", "keep.tmp", "/local.py"], parent.clone());
        assert!(parent.ignores(Path::new("root/other.tmp"), false));
        assert!(!parent.ignores(Path::new("root/keep.tmp"), false));
        assert!(child.ignores(Path::new("root/sub/other.tmp"), false));
        assert!(!child.ignores(Path::new("root/sub/recover.tmp"), false));
        assert!(child.ignores(Path::new("root/sub/keep.tmp"), false));
        assert!(child.ignores(Path::new("root/sub/local.py"), false));
        assert!(!child.ignores(Path::new("root/sub/deep/local.py"), false));
        assert!(child.ignores(Path::new("root/sub/cache"), true));
        assert!(!child.ignores(Path::new("root/sub/cache"), false));
    }
}
