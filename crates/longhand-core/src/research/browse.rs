//! The binder's read-only inventory of research, including unknown formats.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::RESEARCH_DIR;
use crate::{Error, Project, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Folder,
    File { bytes: u64, modified: Option<SystemTime> },
}

/// Binder IDs also come from saved UI state. Never treat one as an
/// arbitrary path, even when it starts with the right directory.
pub fn valid_path(path: &str) -> bool {
    path.starts_with("research/") && path.split('/').all(crate::fsutil::ordinary_name)
}

pub fn file_path(root: &Path, path: &str) -> Result<PathBuf> {
    if valid_path(path) {
        let file = crate::fsutil::checked_path(root, path)?;
        if file.is_file() {
            return Ok(file);
        }
    }
    Err(Error::Invalid(format!("Unavailable research file {path}")))
}

impl Project {
    pub fn research(&self) -> &BTreeMap<String, Entry> {
        &self.research
    }

    /// Refresh just this inventory after an import, or as part of the
    /// normal folder refresh. Never open a file to build the binder.
    pub fn refresh_research(&mut self) -> bool {
        let mut found = BTreeMap::new();
        let mut pending = vec![RESEARCH_DIR.to_owned()];
        while let Some(folder) = pending.pop() {
            let Ok(dir) = crate::fsutil::checked_path(self.root(), &folder) else { continue };
            let Ok(entries) = fs::read_dir(dir) else { continue };
            for entry in entries.flatten() {
                let Ok(name) = entry.file_name().into_string() else { continue };
                let path = format!("{folder}/{name}");
                if !valid_path(&path) || (name.starts_with('.') && name.ends_with(".tmp")) {
                    continue;
                }
                // DirEntry::metadata doesn't follow links.
                let Ok(meta) = entry.metadata() else { continue };
                if meta.is_dir() {
                    pending.push(path.clone());
                    found.insert(path, Entry::Folder);
                } else if meta.is_file() {
                    found.insert(path, Entry::File { bytes: meta.len(), modified: meta.modified().ok() });
                }
            }
        }
        let changed = found != self.research;
        self.research = found;
        changed
    }
}
