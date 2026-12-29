//! Checked recovery for deletion and conversion. Journal paths are confined to
//! the two binder sections and Codex sheets. Never replay external deletion.

use super::{Index, Storage, parse, record_path};
use crate::note::NotePath;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const JOURNAL: &str = ".git/longhand-item-change.toml";
const STAGED: &str = ".git/longhand-deleted-item";

#[derive(Serialize, Deserialize)]
struct Change {
    #[serde(default)]
    transcripts: std::collections::BTreeMap<String, String>,
    id: Uuid,
    before: String,
    after: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Operation {
    source: String,
    fingerprint: Option<String>,
    target: Option<String>,
    published: Option<String>,
    records: Vec<Change>,
}

fn journal(root: &Path) -> Result<PathBuf> {
    let folder = root.join(".git");
    if !fs::symlink_metadata(&folder).is_ok_and(|meta| meta.is_dir()) {
        return Err(Error::Invalid("Expected a project Git directory".into()));
    }
    Ok(root.join(JOURNAL))
}

fn checked(root: &Path, path: &str) -> Result<Option<PathBuf>> {
    let (parent, name) = path.rsplit_once('/').ok_or_else(|| Error::Invalid(path.into()))?;
    if NotePath::page_path(path).is_none()
        && !(path.starts_with("codex/")
            && path.ends_with(".md")
            && path.split('/').count() == 3
            && path.split('/').all(crate::fsutil::ordinary_name))
    {
        return Err(Error::Invalid(path.into()));
    }
    let dir = match crate::fsutil::checked_path(root, parent) {
        Ok(dir) => dir,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let file = dir.join(name);
    match fs::symlink_metadata(&file) {
        Ok(meta) if meta.is_file() || meta.is_dir() => Ok(Some(file)),
        Ok(_) => Err(Error::ChangedOnDisk(file)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::io(file, error)),
    }
}

fn missing_text(before: &str) -> Result<String> {
    let mut doc = before
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| Error::Invalid(e.to_string()))?;
    doc.insert("missing", toml_edit::value(true));
    Ok(doc.to_string())
}

fn changes(root: &Path, index: &Index, source: &str) -> Result<Vec<Change>> {
    let Some(item) = NotePath::page_path(source) else {
        return Ok(Vec::new());
    };
    let mut records = Vec::new();
    for (id, record) in index.iter() {
        let Some(path) = record.path.note_path() else { continue };
        if record.missing || (path != item && !path.is_in(&item)) {
            continue;
        }
        let keep = index.uses(id).iter().any(|owner| {
            index
                .record(*owner)
                .and_then(|record| record.path.note_path())
                .is_some_and(|page| page != item && !page.is_in(&item))
        });
        let after = keep.then(|| missing_text(&record.original)).transpose()?;
        let mut transcripts = std::collections::BTreeMap::new();
        if !keep && record.storage.is_some() {
            for hash in crate::research::media::transcript::editions(root,id)? {
                let path = crate::fsutil::checked_path(root,&format!("transcripts/{id}/{hash}.json"))?;
                if !path.is_file() { return Err(Error::ChangedOnDisk(path)); }
                transcripts.insert(hash,super::moves::fingerprint(&path)?);
            }
        }
        records.push(Change {
            transcripts,
            id,
            before: record.original.clone(),
            after,
        });
    }
    Ok(records)
}

fn write(root: &Path, operation: &Operation) -> Result<()> {
    let file = journal(root)?;
    let text = toml::to_string(operation).map_err(|e| Error::Invalid(e.to_string()))?;
    crate::fsutil::write_checked(&file, None, &text)?;
    let dir = root.join(".git");
    fs::File::open(&dir)
        .and_then(|dir| dir.sync_all())
        .map_err(|e| Error::io(dir, e))
}

fn start(root: &Path, source: &str, target: Option<&str>, published: Option<&str>) -> Result<Operation> {
    let index = Index::read(root)?;
    index.check()?;
    let physical = checked(root, source)?;
    let fingerprint = physical.as_deref().map(super::moves::fingerprint).transpose()?;
    let records = changes(root,&index, source)?;
    if fingerprint.is_none() && records.is_empty() {
        return Err(Error::ChangedOnDisk(root.join(source)));
    }
    let operation = Operation {
        source: source.to_owned(),
        fingerprint,
        target: target.map(str::to_owned),
        published: published.map(str::to_owned),
        records,
    };
    write(root, &operation)?;
    Ok(operation)
}

impl Operation {
    fn finish(&self, root: &Path) -> Result<()> {
        let source = checked(root, &self.source)?;
        let staged = root.join(STAGED);
        let staged_present = match fs::symlink_metadata(&staged) {
            Ok(meta) if meta.is_file() || meta.is_dir() => true,
            Ok(_) => return Err(Error::ChangedOnDisk(staged)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => return Err(Error::io(&staged, error)),
        };
        if staged_present
            && (source.is_some()
                || self.target.is_some()
                || self.fingerprint.as_ref() != Some(&super::moves::fingerprint(&staged)?))
        {
            return Err(Error::ChangedOnDisk(staged));
        }
        let mut started = source.is_none() && self.fingerprint.is_some();
        if let Some(file) = source.as_ref()
            && self.fingerprint.as_ref() != Some(&super::moves::fingerprint(file)?)
        {
            return Err(Error::ChangedOnDisk(file.clone()));
        }
        if let Some(target) = &self.target {
            if NotePath::page_path(target).is_some() == NotePath::page_path(&self.source).is_some() {
                return Err(Error::Invalid("Invalid conversion journal".into()));
            }
            if let Some(file) = checked(root, target)? {
                let text = crate::fsutil::read_to_string(&file)?;
                if self.published.as_ref() != Some(&blake3::hash(text.as_bytes()).to_hex().to_string()) {
                    return Err(Error::ChangedOnDisk(file));
                }
                started = true;
            } else if started {
                return Err(Error::ChangedOnDisk(root.join(target)));
            }
        }
        let mut remaining = Vec::new();
        for change in &self.records {
            let path = root.join(format!("item-links/{}.toml", change.id));
            let (_, before) = parse(&path, change.before.clone())?;
            let item = before.path.project_path();
            if !change.transcripts.is_empty() && (change.after.is_some() || before.storage.is_none())
                || before.missing
                || (item != self.source && !item.starts_with(&format!("{}/", self.source)))
                || change.after.as_ref().is_some_and(|text| {
                    before.storage.is_none() || missing_text(&change.before).as_ref().ok() != Some(text)
                })
            {
                return Err(Error::ChangedOnDisk(path));
            }
            let current = crate::fsutil::read_optional(root, &format!("item-links/{}.toml", change.id))?;
            if current == change.after {
                started = true;
            } else if current.as_ref() == Some(&change.before) {
                remaining.push(change);
            } else {
                return Err(Error::ChangedOnDisk(path));
            }
        }
        if started {
            if self.target.is_some()
                && self.records.iter().any(|change| {
                    let path = root.join(format!("item-links/{}.toml", change.id));
                    parse(&path, change.before.clone())
                        .is_ok_and(|(_, record)| record.storage.is_some() || !record.attachments.is_empty())
                })
            {
                return Err(Error::Invalid(
                    "A reference file or page with attachments cannot be converted to a Codex entry.".into(),
                ));
            }
            if let Some(file) = source {
                if self.target.is_none() || !file.is_file() {
                    return Err(Error::ChangedOnDisk(file));
                }
                fs::remove_file(&file).map_err(|e| Error::io(file, e))?;
            }
            for change in &self.records {
                for (hash, expected) in &change.transcripts {
                    if !crate::research::media::digest(hash) {
                        return Err(Error::Invalid("Invalid transcript journal".into()));
                    }
                    let relative=format!("transcripts/{}/{hash}.json",change.id);
                    let file=match crate::fsutil::checked_path(root,&relative){
                        Ok(file)=>file,
                        Err(Error::Io{source,..}) if source.kind()==std::io::ErrorKind::NotFound=>continue,
                        Err(e)=>return Err(e),
                    };
                    if !file.is_file() || super::moves::fingerprint(&file)? != *expected {
                        return Err(Error::ChangedOnDisk(file));
                    }
                    fs::remove_file(&file).map_err(|e|Error::io(file,e))?;
                }
            }
            for change in remaining {
                let file = record_path(root, change.id)?;
                if let Some(after) = &change.after {
                    crate::fsutil::write_checked(&file, Some(&change.before), after)?;
                } else {
                    if crate::fsutil::read_to_string(&file)? != change.before {
                        return Err(Error::ChangedOnDisk(file));
                    }
                    fs::remove_file(&file).map_err(|e| Error::io(file, e))?;
                }
            }
        }
        if staged_present {
            if staged.is_dir() {
                fs::remove_dir_all(&staged)
            } else {
                fs::remove_file(&staged)
            }
            .map_err(|e| Error::io(staged, e))?;
        }
        let file = journal(root)?;
        fs::remove_file(&file).map_err(|e| Error::io(file, e))
    }
}

pub(crate) fn recover(root: &Path) -> Result<()> {
    finish_localize(root)?;
    if !root.join(JOURNAL).try_exists().map_err(|e| Error::io(root, e))? {
        return Ok(());
    }
    let file = journal(root)?;
    if !fs::symlink_metadata(&file).is_ok_and(|meta| meta.is_file()) {
        return Err(Error::ChangedOnDisk(file));
    }
    let operation: Operation =
        toml::from_str(&crate::fsutil::read_to_string(&file)?).map_err(|e| Error::parse(&file, e))?;
    operation.finish(root)
}

pub(crate) fn delete(root: &Path, path: &NotePath) -> Result<()> {
    let mut operation = start(root, &path.to_project(), None, None)?;
    if let Some(file) = checked(root, &operation.source)? {
        #[cfg(target_os = "linux")]
        rustix::fs::renameat_with(
            rustix::fs::CWD,
            &file,
            rustix::fs::CWD,
            root.join(STAGED),
            rustix::fs::RenameFlags::NOREPLACE,
        )
        .map_err(|e| Error::io(file, e.into()))?;
        #[cfg(not(target_os = "linux"))]
        return Err(Error::Invalid("This platform needs a no-overwrite rename".into()));
    } else {
        // Virtual items have no physical rename to mark the operation as started.
        operation.fingerprint = Some(String::new());
        let file = journal(root)?;
        let original = crate::fsutil::read_to_string(&file)?;
        let text = toml::to_string(&operation).map_err(|e| Error::Invalid(e.to_string()))?;
        crate::fsutil::write_checked(&file, Some(&original), &text)?;
    }
    operation.finish(root)
}

pub(crate) fn convert(root: &Path, source: &Path, target: &Path, text: &str) -> Result<()> {
    let relative = |file: &Path| {
        file.strip_prefix(root)
            .ok()
            .and_then(Path::to_str)
            .map(str::to_owned)
            .ok_or_else(|| Error::Invalid("Expected a project file".into()))
    };
    let (from, to) = (relative(source)?, relative(target)?);
    if checked(root, &to)?.is_some() {
        return Err(Error::ChangedOnDisk(target.into()));
    }
    let hash = blake3::hash(text.as_bytes()).to_hex().to_string();
    let operation = start(root, &from, Some(&to), Some(&hash))?;
    crate::fsutil::write_checked(target, None, text)?;
    operation.finish(root)
}

#[derive(Serialize, Deserialize)]
struct Localize {
    id: Uuid,
    before: String,
    after: String,
    fingerprint: String,
}

const LOCALIZE: &str = ".git/longhand-localize.toml";

pub(crate) fn finish_localize(root: &Path) -> Result<()> {
    let file = root.join(LOCALIZE);
    if !file.try_exists().map_err(|e| Error::io(&file, e))? {
        return Ok(());
    }
    journal(root)?;
    if !fs::symlink_metadata(&file).is_ok_and(|meta| meta.is_file()) {
        return Err(Error::ChangedOnDisk(file));
    }
    let op: Localize = toml::from_str(&crate::fsutil::read_to_string(&file)?).map_err(|e| Error::parse(&file, e))?;
    let record = record_path(root, op.id)?;
    let (_, before) = parse(&record, op.before.clone())?;
    let mut doc = op
        .before
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| Error::parse(&record, e))?;
    doc.insert("storage", toml_edit::value("local"));
    if before.storage != Some(Storage::Linked) || before.missing || doc.to_string() != op.after {
        return Err(Error::ChangedOnDisk(record));
    }
    let current = crate::fsutil::read_to_string(&record)?;
    if let Some(target) = checked(root, &before.path.project_path())? {
        if super::moves::fingerprint(&target)? != op.fingerprint {
            return Err(Error::ChangedOnDisk(target));
        }
        if current == op.before {
            crate::fsutil::write_checked(&record, Some(&op.before), &op.after)?;
        } else if current != op.after {
            return Err(Error::ChangedOnDisk(record));
        }
    } else if current != op.before {
        return Err(Error::ChangedOnDisk(record));
    }
    fs::remove_file(&file).map_err(|e| Error::io(file, e))
}

pub(crate) fn localize(root: &Path, id: Uuid, source: &Path, target: &Path) -> Result<()> {
    let index = Index::read(root)?;
    index.check()?;
    let record = index
        .record(id)
        .filter(|r| r.storage == Some(Storage::Linked) && !r.missing)
        .ok_or_else(|| Error::Invalid("Expected a linked file".into()))?;
    if root.join(record.path.project_path()) != target {
        return Err(Error::ChangedOnDisk(target.into()));
    }
    let mut doc = record
        .original
        .parse::<toml_edit::DocumentMut>()
        .map_err(|e| Error::Invalid(e.to_string()))?;
    doc.insert("storage", toml_edit::value("local"));
    journal(root)?;
    let file = root.join(LOCALIZE);
    let operation = Localize {
        id,
        before: record.original.clone(),
        after: doc.to_string(),
        fingerprint: super::moves::fingerprint(source)?,
    };
    let text = toml::to_string(&operation).map_err(|e| Error::Invalid(e.to_string()))?;
    crate::fsutil::write_checked(&file, None, &text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::ItemPath;

    #[test]
    fn interrupted_delete_preserves_incoming_references_and_path_reuse() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = crate::Project::create(dir.path().join("Novel"), "Novel").unwrap();
        let root = project.root().to_owned();
        let page = project.create_note(None, "Page", None).unwrap();
        let audio = ItemPath::parse("research/audio.ogg").unwrap();
        let file = root.join(audio.project_path());
        fs::write(&file, b"original").unwrap();
        project.attach_files(&page, std::slice::from_ref(&audio)).unwrap();
        let id = *project.attachments(&page).unwrap().first().unwrap();
        start(&root, &audio.project_path(), None, None).unwrap();
        fs::rename(&file, root.join(STAGED)).unwrap();
        recover(&root).unwrap();
        assert!(!root.join(STAGED).exists());
        recover(&root).unwrap();
        let index = Index::read(&root).unwrap();
        assert!(index.record(id).unwrap().missing);
        assert_eq!(index.find(&audio), None);
        fs::write(&file, b"replacement").unwrap();
        project.enable_item_links().unwrap();
        assert_ne!(Index::read(&root).unwrap().find(&audio), Some(id));
        assert_eq!(project.attachments(&page).unwrap(), [id]);
    }

    #[test]
    fn conversion_requires_both_expected_versions() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for folder in [".git", "notes", "codex/characters"] {
            fs::create_dir_all(root.join(folder)).unwrap();
        }
        let source = root.join("notes/one.md");
        let target = root.join("codex/characters/one.md");
        fs::write(&source, "one").unwrap();
        let hash = blake3::hash(b"converted").to_hex().to_string();
        start(root, "notes/one.md", Some("codex/characters/one.md"), Some(&hash)).unwrap();
        fs::write(&target, "other").unwrap();
        assert!(recover(root).is_err());
        assert!(source.exists());
        fs::write(&target, "converted").unwrap();
        recover(root).unwrap();
        recover(root).unwrap();
        assert!(!source.exists());
        assert_eq!(fs::read_to_string(target).unwrap(), "converted");
    }
}
