//! Checked item moves and replay of interrupted metadata updates.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Index, parse, record_path};
use crate::note::NotePath;
use crate::{Error, Result};

const JOURNAL: &str = ".git/longhand-item-move.toml";

#[derive(Serialize, Deserialize)]
struct Change {
    id: Uuid,
    before: String,
    after: String,
}

#[derive(Serialize, Deserialize)]
struct Move {
    from: String,
    to: String,
    changes: Vec<Change>,
    physical: bool,
    fingerprint: Option<String>,
}

fn journal(root: &Path) -> Result<PathBuf> {
    let dir = root.join(".git");
    if !fs::symlink_metadata(&dir).is_ok_and(|meta| meta.is_dir()) {
        return Err(Error::Invalid("Expected a project Git directory".into()));
    }
    Ok(root.join(JOURNAL))
}

fn destination(root: &Path, path: &NotePath) -> Result<PathBuf> {
    let parent = path
        .parent()
        .map_or_else(|| path.section().directory().to_owned(), |p| p.to_project());
    let dir = crate::fsutil::checked_path(root, &parent)?;
    Ok(dir.join(path.file_name()))
}

fn checked(path: &str) -> Result<NotePath> {
    NotePath::page_path(path).ok_or_else(|| Error::Invalid(format!("Invalid item path {path}")))
}

fn exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() || meta.is_file() => Ok(true),
        Ok(_) => Err(Error::ChangedOnDisk(path.into())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(Error::io(path, error)),
    }
}

fn fingerprint(path: &Path) -> Result<String> {
    let mut hash = blake3::Hasher::new();
    let mut pending = vec![path.to_path_buf()];
    while let Some(file) = pending.pop() {
        let meta = fs::symlink_metadata(&file).map_err(|e| Error::io(&file, e))?;
        let relative = file.strip_prefix(path).map_err(|e| Error::Invalid(e.to_string()))?;
        hash.update(blake3::hash(relative.as_os_str().as_encoded_bytes()).as_bytes());
        if meta.is_dir() {
            hash.update(b"dir");
            let mut entries = fs::read_dir(&file)
                .and_then(|entries| entries.collect::<std::io::Result<Vec<_>>>())
                .map_err(|e| Error::io(&file, e))?;
            entries.sort_by_key(fs::DirEntry::file_name);
            pending.extend(entries.into_iter().map(|entry| entry.path()));
        } else if meta.is_file() {
            hash.update(b"file");
            let mut input = fs::File::open(&file).map_err(|e| Error::io(&file, e))?;
            let mut bytes = [0; 8192];
            let mut content = blake3::Hasher::new();
            loop {
                use std::io::Read as _;
                let n = input.read(&mut bytes).map_err(|e| Error::io(&file, e))?;
                if n == 0 {
                    break;
                }
                content.update(bytes.get(..n).expect("read at most the buffer length"));
            }
            hash.update(content.finalize().as_bytes());
        } else if meta.is_symlink() {
            let link = fs::read_link(&file).map_err(|e| Error::io(&file, e))?;
            hash.update(b"link")
                .update(blake3::hash(link.as_os_str().as_encoded_bytes()).as_bytes());
        } else {
            return Err(Error::Invalid(format!("Special file at {}", file.display())));
        }
    }
    Ok(hash.finalize().to_hex().to_string())
}

fn changed(id: Uuid, before: &str, to: &NotePath) -> Result<Change> {
    let mut doc = before
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| Error::Invalid(e.to_string()))?;
    doc.insert("path", toml_edit::value(to.to_project()));
    Ok(Change {
        id,
        before: before.to_owned(),
        after: doc.to_string(),
    })
}

impl Move {
    fn finish(&self, root: &Path, file: &Path) -> Result<()> {
        let from = checked(&self.from)?;
        let to = checked(&self.to)?;
        let source = destination(root, &from)?;
        let target = destination(root, &to)?;
        let (old, new) = (exists(&source)?, exists(&target)?);
        let mut started = self.physical && !old && new;
        if (self.physical && old == new) || (!self.physical && (old || new)) {
            return Err(Error::Invalid(format!(
                "Check both {} and {} before continuing",
                self.from, self.to
            )));
        }
        if self.physical {
            let path = if old { &source } else { &target };
            if self.fingerprint.as_ref() != Some(&fingerprint(path)?) {
                return Err(Error::ChangedOnDisk(path.clone()));
            }
        }
        let mut pending = Vec::new();
        for change in &self.changes {
            let path = record_path(root, change.id)?;
            let (_, record) = parse(&path, change.before.clone())?;
            let next = record
                .path
                .note_path()
                .and_then(|path| path.moved(&from, &to))
                .ok_or_else(|| Error::ChangedOnDisk(path.clone()))?;
            if record.missing || changed(change.id, &change.before, &next)?.after != change.after {
                return Err(Error::ChangedOnDisk(path));
            }
            let text = crate::fsutil::read_to_string(&path)?;
            if text == change.after {
                started = true;
            } else if text == change.before {
                pending.push((path, change));
            } else {
                return Err(Error::ChangedOnDisk(path));
            }
        }
        if started && self.physical && old {
            return Err(Error::ChangedOnDisk(source));
        }
        if started || !self.physical {
            for (path, change) in pending {
                crate::fsutil::write_checked(&path, Some(&change.before), &change.after)?;
            }
        }
        fs::remove_file(file).map_err(|e| Error::io(file, e))
    }
}

pub(crate) fn recover(root: &Path) -> Result<()> {
    let path = root.join(JOURNAL);
    if !exists(&path)? {
        return Ok(());
    }
    let file = journal(root)?;
    let text = crate::fsutil::read_to_string(&file)?;
    let operation: Move = toml::from_str(&text).map_err(|e| Error::parse(&file, e))?;
    operation.finish(root, &file)
}

pub(crate) fn relocate(root: &Path, from: &NotePath, to: &NotePath) -> Result<()> {
    if from == to || to.is_in(from) {
        return Err(Error::Invalid("Choose a different folder outside the item".into()));
    }
    let source = destination(root, from)?;
    let target = destination(root, to)?;
    let physical = exists(&source)?;
    if exists(&target)? {
        return Err(Error::ChangedOnDisk(target));
    }
    let index = Index::read(root)?;
    index.check()?;
    let mut changes = Vec::new();
    for (id, record) in index.iter() {
        if record.missing {
            continue;
        }
        let Some(path) = record.path.note_path() else { continue };
        if path == *to || path.is_in(to) {
            return Err(Error::Invalid(format!("{} is already reserved", path.to_project())));
        }
        if let Some(next) = path.moved(from, to) {
            if record.storage == Some(super::Storage::Linked) && root.join(path.to_project()).exists() {
                return Err(Error::ChangedOnDisk(root.join(path.to_project())));
            }
            changes.push(changed(id, &record.original, &next)?);
        }
    }
    if !physical && changes.is_empty() {
        return Err(Error::ChangedOnDisk(source));
    }
    let operation = Move {
        from: from.to_project(),
        to: to.to_project(),
        changes,
        physical,
        fingerprint: physical.then(|| fingerprint(&source)).transpose()?,
    };
    let file = journal(root)?;
    let text = toml::to_string(&operation).map_err(|e| Error::Invalid(e.to_string()))?;
    crate::fsutil::write_checked(&file, None, &text)?;
    if physical {
        #[cfg(target_os = "linux")]
        rustix::fs::renameat_with(
            rustix::fs::CWD,
            &source,
            rustix::fs::CWD,
            &target,
            rustix::fs::RenameFlags::NOREPLACE,
        )
        .map_err(|e| Error::io(&source, e.into()))?;
        #[cfg(not(target_os = "linux"))]
        return Err(Error::Invalid("This platform needs a no-overwrite rename".into()));
    }
    operation.finish(root, &file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovery_replays_a_renamed_folder_once_and_refuses_divergence() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for name in [".git", "notes", "research", "item-links"] {
            fs::create_dir(root.join(name)).unwrap();
        }
        let id = Uuid::new_v4();
        let file = record_path_for_test(root, id);
        let original = "path = 'notes/a.md'\n";
        fs::write(&file, original).unwrap();
        fs::write(root.join("notes/a.md"), "text").unwrap();
        let to = checked("research/a.md").unwrap();
        let change = changed(id, original, &to).unwrap();
        let operation = Move {
            from: "notes/a.md".into(),
            to: to.to_project(),
            physical: true,
            fingerprint: Some(fingerprint(&root.join("notes/a.md")).unwrap()),
            changes: vec![change],
        };
        let journal = journal(root).unwrap();
        fs::write(&journal, toml::to_string(&operation).unwrap()).unwrap();
        fs::rename(root.join("notes/a.md"), root.join("research/a.md")).unwrap();
        fs::write(root.join("research/a.md"), "replaced").unwrap();
        assert!(recover(root).is_err());
        fs::write(root.join("research/a.md"), "text").unwrap();
        fs::write(&file, "path = 'notes/other.md'\n").unwrap();
        assert!(recover(root).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "path = 'notes/other.md'\n");
        fs::write(&file, original).unwrap();
        recover(root).unwrap();
        recover(root).unwrap();
        assert!(!journal.exists());
        assert_eq!(
            Index::read(root).unwrap().record(id).unwrap().path.project_path(),
            to.to_project()
        );
    }

    fn record_path_for_test(root: &Path, id: Uuid) -> PathBuf {
        root.join(format!("item-links/{id}.toml"))
    }
}
