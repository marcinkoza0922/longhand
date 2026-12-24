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

/// Whether the research entry at `rel_path` is a symlink (pointing outside
/// or elsewhere), so removing it only unlinks the reference without deleting
/// the target.
pub fn is_symlink(root: &Path, rel_path: &str) -> bool {
    if !valid_path(rel_path) {
        return false;
    }
    let Some((parent, name)) = rel_path.rsplit_once('/') else { return false };
    let Ok(dir) = crate::fsutil::checked_path(root, parent) else { return false };
    fs::symlink_metadata(dir.join(name)).is_ok_and(|meta| meta.file_type().is_symlink())
}

/// Remove a research file, folder, or symlink from `root/research/`.
/// For symlinks, only the link itself is removed — the target is never
/// deleted. Returns `Ok(true)` if a symlink was unlinked, or `Ok(false)` if
/// a file or directory inside the project was removed.
pub fn remove(root: &Path, rel_path: &str) -> Result<bool> {
    if !valid_path(rel_path) {
        return Err(Error::Invalid(format!("Invalid research path {rel_path}")));
    }
    let (parent, name) = rel_path
        .rsplit_once('/')
        .ok_or_else(|| Error::Invalid(format!("Invalid research path {rel_path}")))?;
    let dir = crate::fsutil::checked_path(root, parent)?;
    let path = dir.join(name);
    let meta = fs::symlink_metadata(&path).map_err(|e| Error::io(&path, e))?;
    if meta.file_type().is_symlink() {
        fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
        return Ok(true);
    }
    if meta.is_dir() {
        fs::remove_dir_all(&path).map_err(|e| Error::io(&path, e))?;
    } else {
        fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
    }
    Ok(false)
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
