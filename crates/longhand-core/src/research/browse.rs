//! The binder's read-only inventory of research, including unknown formats.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::items::{Section, discover};
use crate::{Error, Project, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Folder,
    File {
        bytes: u64,
        modified: Option<SystemTime>,
    },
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
    let Some((parent, name)) = rel_path.rsplit_once('/') else {
        return false;
    };
    let Ok(dir) = crate::fsutil::checked_path(root, parent) else {
        return false;
    };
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
        let entries = match discover(self.root(), Section::Research) {
            Ok(entries) => entries,
            Err(error) => {
                self.problems.push(crate::project::Problem {
                    path: self.root().join("research"),
                    message: error.to_string(),
                });
                return false;
            }
        };
        let mut found: BTreeMap<_, _> = entries
            .into_iter()
            .map(|(path, entry)| (path.project_path(), entry))
            .collect();
        if let Ok(index) = crate::items::records::Index::read(self.root()) {
            for (_, record) in index.iter() {
                if record.missing || record.storage.is_none() || record.path.section != Section::Research { continue; }
                let Some(path) = record.path.note_path() else { continue };
                found.entry(path.to_project()).or_insert(Entry::File { bytes: 0, modified: None });
                let mut parent = path.parent();
                while let Some(folder) = parent {
                    parent = folder.parent();
                    found.entry(folder.to_project()).or_insert(Entry::Folder);
                }
            }
        }
        let changed = found != self.research;
        self.research = found;
        changed
    }
}
