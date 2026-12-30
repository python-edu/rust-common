//! Append-only JSON Lines session journal. One file per launch, containing
//! completed searches and control changes. A truncated final line after
//! abnormal termination does not invalidate preceding records.
use crate::{now_ms, Report};
use serde::Serialize;
use std::{fs::{self, File, OpenOptions}, io::{self, Write}, path::{Path, PathBuf}};

pub struct SessionLog {
    path: PathBuf,
    file: File,
}
impl SessionLog {
    pub fn create(directory: &Path) -> io::Result<Self> {
        Self::create_named(directory,"search-session")
    }

    pub fn create_home_replay(directory:&Path)->io::Result<Self>{
        Self::create_named(directory,"search-home-replay")
    }

    fn create_named(directory:&Path,prefix:&str)->io::Result<Self>{
        fs::create_dir_all(directory)?;
        let path = directory.join(format!("{prefix}-{}-{}.jsonl", now_ms(), std::process::id()));
        let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
        let mut log = Self { path, file };
        log.event("session_start", &Report::new(&[], ""))?;
        Ok(log)
    }

    pub fn path(&self) -> &Path { &self.path }

    pub fn event(&mut self, kind: &str, data: &impl Serialize) -> io::Result<()> {
        let row = serde_json::json!({ "event": kind, "timestamp_unix_ms": now_ms(), "data": data });
        let mut bytes = serde_json::to_vec(&row).map_err(io::Error::other)?;
        bytes.push(b'\n');
        self.file.write_all(&bytes)?;
        self.file.flush()
    }

    pub fn sync(&self) -> io::Result<()> { self.file.sync_data() }
}
