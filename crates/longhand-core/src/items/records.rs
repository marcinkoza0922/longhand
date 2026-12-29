//! Persistent item identities and ordered page attachments.

pub(crate) mod moves;
pub(crate) mod recovery;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use uuid::Uuid;

use super::ItemPath;
use crate::{Error, Result};

const DIRECTORY: &str = "item-links";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Storage {
    Local,
    Linked,
}

#[derive(Debug)]
pub struct Record {
    pub path: ItemPath,
    pub storage: Option<Storage>,
    pub missing: bool,
    pub attachments: Vec<Uuid>,
    pub(crate) original: String,
}

#[derive(Deserialize)]
struct Fields {
    path: String,
    storage: Option<Storage>,
    #[serde(default)]
    missing: bool,
    #[serde(default)]
    attachments: Vec<Uuid>,
}

pub(crate) fn parse(file: &Path, original: String) -> Result<(Uuid, Record)> {
    let invalid = || Error::Invalid(format!("Invalid item record {}", file.display()));
    let name = file
        .file_stem()
        .and_then(|name| name.to_str())
        .ok_or_else(invalid)?;
    let id = Uuid::parse_str(name).map_err(|_| invalid())?;
    if id.get_version_num() != 4 || id.to_string() != name {
        return Err(invalid());
    }
    let fields: Fields = toml::from_str(&original).map_err(|e| Error::parse(file, e))?;
    let path = ItemPath::parse(&fields.path).ok_or_else(invalid)?;
    let unique: BTreeSet<_> = fields.attachments.iter().collect();
    if unique.len() != fields.attachments.len()
        || fields
            .attachments
            .iter()
            .any(|id| id.get_version_num() != 4)
        || (fields.storage.is_none() && (!path.page_candidate() || fields.missing))
        || (fields.storage.is_some() && !fields.attachments.is_empty())
    {
        return Err(invalid());
    }
    Ok((
        id,
        Record {
            path,
            storage: fields.storage,
            missing: fields.missing,
            attachments: fields.attachments,
            original,
        },
    ))
}

#[derive(Debug, Default)]
pub struct Index {
    records: BTreeMap<Uuid, Record>,
    paths: BTreeMap<ItemPath, Uuid>,
    incoming: BTreeMap<Uuid, Vec<Uuid>>,
    pub problems: Vec<String>,
}

impl Index {
    /// Notes belong to the file identity, independent of preview or media annotations.
    pub fn file_notes(&self, id: Uuid) -> Result<String> {
        #[derive(serde::Deserialize)]
        struct Fields {
            #[serde(default)]
            notes: String,
        }
        let record = self.record(id).filter(|r| r.storage.is_some() && !r.missing)
            .ok_or_else(|| Error::Invalid("File record unavailable.".into()))?;
        toml::from_str::<Fields>(&record.original).map(|f| f.notes)
            .map_err(|e| Error::Invalid(e.to_string()))
    }

    pub fn save_file_notes(&self, root: &Path, id: Uuid, previous: &str, notes: &str) -> Result<()> {
        if self.file_notes(id)? != previous {
            return Err(Error::Invalid("Notes changed. Reopen the file before editing.".into()));
        }
        self.edit_record(root, id, |doc| {
            if notes.is_empty() {
                doc.remove("notes");
            } else {
                doc.insert("notes", toml_edit::value(notes));
            }
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = (Uuid, &Record)> {
        self.records.iter().map(|(id, record)| (*id, record))
    }

    pub fn check(&self) -> Result<()> {
        if self.problems.is_empty() {
            Ok(())
        } else {
            Err(Error::Invalid(self.problems.join("\n")))
        }
    }

    /// The caller has upgraded the manifest and checked the item's role.
    pub(crate) fn identify(&mut self, root: &Path, path: &ItemPath, storage: Option<Storage>) -> Result<Uuid> {
        self.check()?;
        if let Some(id) = self.find(path) {
            if self.record(id).is_some_and(|record| record.storage == storage) {
                return Ok(id);
            }
            return Err(Error::Invalid(format!("Conflicting item role for {}", path.project_path())));
        }
        let directory = root.join(DIRECTORY);
        if let Err(error) = fs::create_dir(&directory) && error.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(Error::io(&directory, error));
        }
        crate::fsutil::checked_path(root, DIRECTORY)?;
        let id = Uuid::new_v4();
        let file = directory.join(format!("{id}.toml"));
        let mut doc = toml_edit::DocumentMut::new();
        doc.insert("path", toml_edit::value(path.project_path()));
        if let Some(storage) = storage {
            let label = match storage {
                Storage::Local => "local",
                Storage::Linked => "linked",
            };
            doc.insert("storage", toml_edit::value(label));
        }
        let text = doc.to_string();
        let (_, record) = parse(&file, text.clone())?;
        crate::fsutil::write_checked(&file, None, &text)?;
        self.paths.insert(path.clone(), id);
        self.records.insert(id, record);
        Ok(id)
    }

    pub(crate) fn edit_record(&self, root: &Path, id: Uuid, change: impl FnOnce(&mut toml_edit::DocumentMut)) -> Result<()> {
        self.check()?;
        let file = record_path(root, id)?;
        let old = self.record(id).ok_or_else(|| Error::Invalid(format!("Unknown item {id}")))?;
        let mut doc = old.original.parse::<toml_edit::DocumentMut>().map_err(|e| Error::parse(&file,e))?;
        change(&mut doc);
        let text = doc.to_string();
        parse(&file, text.clone())?;
        crate::fsutil::write_checked(&file, Some(&old.original), &text)
    }

    pub(crate) fn remove_record(&self, root: &Path, id: Uuid) -> Result<()> {
        self.check()?;
        let file = record_path(root, id)?;
        let old = self.record(id).ok_or_else(|| Error::Invalid(format!("Unknown item {id}")))?;
        if crate::fsutil::read_to_string(&file)? != old.original {
            return Err(Error::ChangedOnDisk(file));
        }
        fs::remove_file(&file).map_err(|e| Error::io(file,e))
    }

    pub fn read(root: &Path) -> Result<Self> {
        let mut index = Self::default();
        let dir = match crate::fsutil::checked_path(root, DIRECTORY) {
            Ok(dir) => dir,
            Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
                return Ok(index);
            }
            Err(error) => return Err(error),
        };
        for entry in fs::read_dir(&dir).map_err(|e| Error::io(&dir, e))? {
            let entry = entry.map_err(|e| Error::io(&dir, e))?;
            let file = entry.path();
            if file.extension().and_then(|ext| ext.to_str()) != Some("toml") {
                continue;
            }
            if !entry
                .file_type()
                .map_err(|e| Error::io(&file, e))?
                .is_file()
            {
                index
                    .problems
                    .push(format!("Invalid item record {}", file.display()));
                continue;
            }
            match crate::fsutil::read_to_string(&file).and_then(|text| parse(&file, text)) {
                Ok((id, record)) => {
                    index.records.insert(id, record);
                }
                Err(error) => index.problems.push(error.to_string()),
            }
        }
        index.build();
        Ok(index)
    }

    fn build(&mut self) {
        let mut conflicts = BTreeSet::new();
        for (id, record) in &self.records {
            if !record.missing
                && let Some(other) = self.paths.insert(record.path.clone(), *id)
            {
                self.problems.push(format!(
                    "{} claimed by {other}.toml and {id}.toml",
                    record.path.project_path()
                ));
                conflicts.insert(record.path.clone());
            }
            for target in &record.attachments {
                if self
                    .records
                    .get(target)
                    .is_some_and(|item| item.storage.is_none())
                {
                    self.problems
                        .push(format!("{id}.toml references page {target}.toml"));
                    continue;
                }
                self.incoming.entry(*target).or_default().push(*id);
            }
        }
        for path in conflicts {
            self.paths.remove(&path);
        }
    }

    pub fn find(&self, path: &ItemPath) -> Option<Uuid> {
        self.paths.get(path).copied()
    }

    pub fn record(&self, id: Uuid) -> Option<&Record> {
        self.records.get(&id)
    }

    pub fn uses(&self, id: Uuid) -> &[Uuid] {
        self.incoming.get(&id).map_or(&[], Vec::as_slice)
    }

    /// A missing attachment can share its last path with a new, unrelated file.
    pub fn attachment_source(&self, root: &Path, id: Uuid) -> Result<PathBuf> {
        self.check()?;
        let record = self.record(id).filter(|r| !r.missing && r.storage.is_some())
            .ok_or_else(|| Error::Invalid(format!("Unavailable attachment {id}")))?;
        let path = record.path.project_path();
        if record.storage == Some(Storage::Linked) {
            if root.join(&path).try_exists().map_err(|e| Error::io(root, e))? {
                return Err(Error::ChangedOnDisk(root.join(path)));
            }
            super::links::resolve(root, id)
        } else {
            super::file_path(root, &path)
        }
    }

    /// Update an existing page after checking the caller's snapshot and the
    /// current target records. The caller must serialize project mutations.
    pub fn set_attachments(&self, root: &Path, page: Uuid, targets: &[Uuid]) -> Result<()> {
        self.write_attachments(root, page, targets, false)
    }

    pub(crate) fn write_attachments(&self, root: &Path, page: Uuid, targets: &[Uuid], restoring: bool) -> Result<()> {
        let current = Self::read(root)?;
        let file = record_path(root, page)?;
        let old = self
            .record(page)
            .filter(|item| item.storage.is_none())
            .ok_or_else(|| Error::Invalid(format!("Expected a page record for {page}")))?;
        if !current.problems.is_empty()
            || current
                .record(page)
                .is_none_or(|item| item.original != old.original)
        {
            return Err(Error::ChangedOnDisk(file));
        }
        let mut seen = BTreeSet::new();
        let mut list = toml_edit::Array::new();
        for id in targets {
            if !seen.insert(*id) {
                continue;
            }
            // Undo restores the original ID even when the source or record is gone.
            let allow_missing = restoring || old.attachments.contains(id);
            if id.get_version_num() != 4 || current.record(*id)
                .map_or(!allow_missing, |item| item.storage.is_none() || item.missing && !allow_missing) {
                return Err(Error::Invalid(format!("Unavailable attachment {id}")));
            }
            list.push(id.to_string());
        }
        let mut doc = old
            .original
            .parse::<toml_edit::DocumentMut>()
            .map_err(|e| Error::parse(&file, e))?;
        doc.insert("attachments", toml_edit::value(list));
        crate::fsutil::write_checked(&file, Some(&old.original), &doc.to_string())
    }
}

fn record_path(root: &Path, id: Uuid) -> Result<PathBuf> {
    crate::fsutil::checked_path(root, &format!("{DIRECTORY}/{id}.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_notes_preserve_metadata_and_reject_concurrent_edits() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut index = Index::read(root).unwrap();
        let path = ItemPath::parse("research/map.png").unwrap();
        let id = index.identify(root, &path, Some(Storage::Local)).unwrap();
        let text = "Harbour\nSouth pier";
        index.save_file_notes(root, id, "", text).unwrap();
        assert!(index.save_file_notes(root, id, "", "late").is_err());
        let index = Index::read(root).unwrap();
        assert_eq!(index.find(&path), Some(id));
        assert_eq!(index.file_notes(id).unwrap(), text);
        assert!(index.save_file_notes(root, id, "", "late").is_err());
        index.save_file_notes(root, id, text, "").unwrap();
        assert_eq!(Index::read(root).unwrap().file_notes(id).unwrap(), "");
    }

    #[test]
    fn missing_records_allow_reuse_but_duplicate_live_claims_are_ambiguous() {
        let dir = tempfile::tempdir().unwrap();
        let records = dir.path().join(DIRECTORY);
        fs::create_dir(&records).unwrap();
        let path = ItemPath::parse("notes/audio").unwrap();
        let live = Uuid::new_v4();
        let missing = Uuid::new_v4();
        let text = "path = 'notes/audio'\nstorage = 'local'\n";
        fs::write(records.join(format!("{live}.toml")), text).unwrap();
        fs::write(records.join(format!("{missing}.toml")), format!("{text}missing = true")).unwrap();
        assert_eq!(Index::read(dir.path()).unwrap().find(&path), Some(live));
        fs::write(records.join(format!("{missing}.toml")), text).unwrap();
        let index = Index::read(dir.path()).unwrap();
        assert_eq!(index.find(&path), None);
        assert_eq!(index.problems.len(), 1);
    }

    #[test]
    fn ordered_attachments_keep_unknown_fields_and_reject_stale_writes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let records = root.join(DIRECTORY);
        fs::create_dir(&records).unwrap();
        let page = Uuid::new_v4();
        let file = records.join(format!("{page}.toml"));
        fs::write(&file, "# keep\npath = 'notes/a.md'\ncustom = true\n").unwrap();
        let targets = [Uuid::new_v4(), Uuid::new_v4()];
        for id in targets {
            fs::write(
                records.join(format!("{id}.toml")),
                format!("path = 'research/{id}.ogg'\nstorage = 'linked'\n"),
            )
            .unwrap();
        }
        let index = Index::read(root).unwrap();
        index
            .set_attachments(root, page, &[targets[0], targets[1], targets[0]])
            .unwrap();
        assert!(index.set_attachments(root, page, &[]).is_err());
        let updated = Index::read(root).unwrap();
        assert_eq!(updated.record(page).unwrap().attachments, targets);
        assert_eq!(updated.uses(targets[0]), &[page]);
        let text = fs::read_to_string(file).unwrap();
        assert!(text.contains("# keep") && text.contains("custom = true"));
    }
}
