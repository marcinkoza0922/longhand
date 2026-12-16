//! Reversing a binder edit. Deletes use the verified pre-delete commit,
//! moves keep just the file they rewrote. Check the entire set against
//! disk before writing any of it, including paths that must still be free.

use std::fs;
use std::path::{Component, Path};

use super::history::blob_at;
use super::undo::{UndoAction, UndoStep, apply_steps};
use super::vcs;
use crate::{Error, Result};

#[derive(Debug)]
pub struct Edit {
    files: Vec<File>,
    folders: Vec<String>,
}

#[derive(Debug)]
struct File {
    path: String,
    before: Original,
    after: Option<blake3::Hash>,
}

#[derive(Debug)]
enum Original {
    Snapshot(gix::ObjectId),
    Bytes(Vec<u8>),
    Absent,
}

impl Edit {
    /// A move will rewrite one file, e.g. the manuscript order.
    pub fn rewriting(root: &Path, path: String) -> Result<Self> {
        let before = Original::Bytes(read(root, &path)?);
        Ok(Self { files: vec![File { path, before, after: None }], folders: Vec::new() })
    }

    /// Check that the commit really contains everything about to go away.
    /// Git doesn't record empty folders, so remember their names too.
    pub fn deleting(root: &Path, paths: Vec<String>, folders: Vec<String>) -> Result<Self> {
        let repo = gix::open(root).map_err(vcs)?;
        let id = repo.head_id().map_err(vcs)?.detach();
        for path in &folders {
            check_path(root, path)?;
        }
        let mut files = Vec::new();
        for path in paths {
            let before = blob_at(&repo, id, &path)?;
            if before.as_deref() != Some(read(root, &path)?.as_slice()) {
                return Err(Error::Vcs(format!("the snapshot doesn't have the current {path}")));
            }
            files.push(File { path, before: Original::Snapshot(id), after: None });
        }
        Ok(Self { files, folders })
    }

    /// Record what the move left in place. Forget a no-op.
    pub fn rewritten(&mut self, root: &Path) -> Result<()> {
        for file in &mut self.files {
            let bytes = read(root, &file.path)?;
            file.after = Some(blake3::hash(&bytes));
        }
        self.files.retain(|f| !matches!(&f.before, Original::Bytes(b) if Some(blake3::hash(b)) == f.after));
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.folders.is_empty()
    }

    /// Include a change to the order along with the files deleted.
    pub fn include(&mut self, other: Self) {
        self.files.extend(other.files);
        self.folders.extend(other.folders);
    }

    /// Moving between the Codex and Notes creates a new file.
    pub fn created(&mut self, root: &Path, path: String) -> Result<()> {
        let after = Some(blake3::hash(&read(root, &path)?));
        self.files.push(File { path, before: Original::Absent, after });
        Ok(())
    }

    pub fn restore(&self, root: &Path) -> Result<()> {
        let repo = gix::open(root).map_err(vcs)?;
        let mut steps = Vec::new();
        for folder in &self.folders {
            check_free(root, folder)?;
        }
        for file in &self.files {
            let path = &file.path;
            if let Some(expected) = &file.after {
                if blake3::hash(&read(root, path)?) != *expected {
                    return Err(Error::ChangedOnDisk(root.join(path)));
                }
            } else {
                check_free(root, path)?;
            }
            let action = match &file.before {
                Original::Bytes(bytes) => UndoAction::Restore(bytes.clone()),
                Original::Snapshot(id) => {
                    let bytes = blob_at(&repo, *id, path)?
                        .ok_or_else(|| Error::Vcs(format!("{path} is missing from the snapshot")))?;
                    UndoAction::Restore(bytes)
                }
                Original::Absent => UndoAction::Delete,
            };
            steps.push(UndoStep { path: path.clone(), action });
        }
        for folder in &self.folders {
            let dir = root.join(folder);
            fs::create_dir_all(&dir).map_err(|e| Error::io(dir, e))?;
        }
        apply_steps(root, steps.iter())?;
        Ok(())
    }
}

/// No component may have become a link or an intervening file.
fn check_path(root: &Path, path: &str) -> Result<()> {
    let mut file = root.to_owned();
    let mut parts = Path::new(path).components().peekable();
    while let Some(part) = parts.next() {
        let Component::Normal(part) = part else { return Err(Error::Invalid(path.to_owned())) };
        file.push(part);
        match fs::symlink_metadata(&file) {
            Ok(meta) if meta.is_symlink() || (parts.peek().is_some() && !meta.is_dir()) => {
                return Err(Error::ChangedOnDisk(file));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(Error::io(file, e)),
        }
    }
    Ok(())
}

fn read(root: &Path, path: &str) -> Result<Vec<u8>> {
    check_path(root, path)?;
    let file = root.join(path);
    fs::read(&file).map_err(|e| Error::io(file, e))
}

fn check_free(root: &Path, path: &str) -> Result<()> {
    check_path(root, path)?;
    let file = root.join(path);
    if file.try_exists().map_err(|e| Error::io(&file, e))? {
        return Err(Error::ChangedOnDisk(file));
    }
    Ok(())
}
