//! Project-owned reference identities, migration and attachment changes.

use std::collections::BTreeSet;
use std::path::Path;

use uuid::Uuid;

use crate::items::records::{Index, Storage};
use crate::items::{ItemPath, Section, discover};
use crate::manifest::{ITEM_LINKS_FORMAT, Manifest};
use crate::note::NotePath;
use crate::research::Entry;
use crate::{Error, Project, Result};

pub(super) fn recover(root: &Path) -> Result<()> {
    crate::vcs::merge::recover(root)?;
    crate::items::records::recovery::recover(root)?;
    crate::items::records::moves::recover(root)
}

pub(crate) fn covers(manifest: &Manifest) -> BTreeSet<&str> {
    manifest
        .export
        .cover
        .as_deref()
        .into_iter()
        .chain(
            manifest
                .manuscript
                .books
                .values()
                .filter_map(|book| book.cover.as_deref()),
        )
        .map(str::trim)
        .map(|path| path.strip_prefix("./").unwrap_or(path))
        .collect()
}

// Excluding reference bytes from History still leaves them eligible for
// project archives (`docs/spec/research.md#research-009`, `docs/spec/interchange.md#io-026`).
pub(crate) fn excluded_paths(index: &Index, manifest: &Manifest) -> BTreeSet<String> {
    let covers = covers(manifest);
    index.iter()
        .filter(|(_, record)| record.storage.is_some() && !record.missing)
        .map(|(_, record)| record.path.project_path())
        .filter(|path| !covers.contains(path.as_str()))
        .collect()
}

fn is_page(root: &Path, path: &ItemPath) -> Result<bool> {
    if !path.page_candidate() {
        return Ok(false);
    }
    let file = crate::fsutil::checked_path(root, &path.project_path())?;
    match crate::fsutil::read_to_string(&file) {
        Ok(text) => Ok(!text.contains('\0')),
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::InvalidData => Ok(false),
        Err(error) => Err(error),
    }
}

pub(crate) fn register_files(root: &Path, manifest: &Manifest) -> Result<Index> {
    let mut index = Index::read(root)?;
    index.check()?;
    let covers = covers(manifest);
    let mut added = Vec::new();
    for section in [Section::Notes, Section::Research] {
        for (path, entry) in discover(root, section)? {
            if !matches!(entry, Entry::File { .. }) || covers.contains(path.project_path().as_str()) {
                continue;
            }
            if let Some(id) = index.find(&path) {
                if index
                    .record(id)
                    .is_some_and(|record| record.storage == Some(Storage::Linked))
                {
                    return Err(Error::Invalid(format!(
                        "A file occupies the linked path {}",
                        path.project_path()
                    )));
                }
                continue;
            }
            if !is_page(root, &path)? {
                added.push(path);
            }
        }
    }
    let mut excluded = excluded_paths(&index, manifest);
    excluded.extend(added.iter().map(ItemPath::project_path));
    crate::vcs::sync_references(root, &excluded)?;
    for path in added {
        index.identify(root, &path, Some(Storage::Local))?;
    }
    Ok(index)
}

impl Project {
    /// Called after consent and a successful History checkpoint.
    pub fn enable_transcripts(&mut self) -> Result<()> {
        self.enable_item_links()?;
        self.ensure_format(crate::manifest::TRANSCRIPT_FORMAT)
    }

    /// Called after the writer has approved the migration and saved both panes.
    pub fn enable_item_links(&mut self) -> Result<()> {
        let mut vcs = crate::vcs::Vcs::open_or_init(self.root())?;
        let author = vcs.author(&self.manifest.author);
        let upgrading = self.manifest.format < ITEM_LINKS_FORMAT;
        if upgrading {
            vcs.commit_all(
                Some("Before enabling file attachments"),
                &author,
                &self.manifest.versioning,
            )?;
            self.ensure_format(ITEM_LINKS_FORMAT)?;
        }
        register_files(self.root(), &self.manifest)?;
        if upgrading {
            vcs.commit_all(
                Some("Track reference files by identity"),
                &author,
                &self.manifest.versioning,
            )?;
        }
        Ok(())
    }

    pub fn attachments(&self, page: &NotePath) -> Result<Vec<Uuid>> {
        let index = Index::read(self.root())?;
        Ok(ItemPath::from_note(page)
            .and_then(|path| index.find(&path))
            .and_then(|id| index.record(id))
            .map_or_else(Vec::new, |record| record.attachments.clone()))
    }

    pub fn attach_files(&mut self, page: &NotePath, targets: &[ItemPath]) -> Result<()> {
        let path = ItemPath::from_note(page)
            .filter(|_| self.note(page).is_some())
            .ok_or_else(|| Error::Invalid("Choose an editable page".into()))?;
        self.check_note_on_disk(page)?;
        for target in targets {
            if self.pages().any(|(page, _)| ItemPath::from_note(page).as_ref() == Some(target)) {
                return Err(Error::Invalid("Choose a reference file".into()));
            }
        }
        self.enable_item_links()?;
        let mut index = Index::read(self.root())?;
        let mut attachments = self.attachments(page)?;
        for target in targets {
            let id = index
                .find(target)
                .ok_or_else(|| Error::Invalid(format!("Unavailable file {}", target.project_path())))?;
            if index.record(id).is_none_or(|record| record.storage.is_none()) {
                return Err(Error::Invalid("Choose a reference file".into()));
            }
            attachments.push(id);
        }
        let id = index.identify(self.root(), &path, None)?;
        index.set_attachments(self.root(), id, &attachments)
    }

    pub fn restore_attachments(&self, page: &NotePath, owner: Uuid, before: &[Uuid], after: &[Uuid]) -> Result<()> {
        let index = Index::read(self.root())?;
        let id = ItemPath::from_note(page)
            .and_then(|path| index.find(&path))
            .ok_or_else(|| Error::Invalid("The page has moved".into()))?;
        if id != owner || index.record(id).is_none_or(|record| record.attachments != after) {
            return Err(Error::Invalid("The attachments have changed".into()));
        }
        index.write_attachments(self.root(), id, before, true)
    }

    pub fn detach_file(&self, page: &NotePath, target: Uuid) -> Result<()> {
        let index = Index::read(self.root())?;
        let id = ItemPath::from_note(page)
            .and_then(|path| index.find(&path))
            .ok_or_else(|| Error::Invalid("This page has no attachments".into()))?;
        self.detach_from_page(page, id, target).map(|_| ())
    }

    pub fn detach_from_page(&self, page: &NotePath, owner: Uuid, target: Uuid) -> Result<Vec<Uuid>> {
        let index = Index::read(self.root())?;
        let before = &index.record(owner)
            .filter(|r| r.path.note_path().as_ref() == Some(page) && r.attachments.contains(&target))
            .ok_or_else(|| Error::Invalid("The page or its attachments changed.".into()))?.attachments;
        let mut attachments = before.clone();
        attachments.retain(|item| *item != target);
        index.set_attachments(self.root(), owner, &attachments)?;
        Ok(before.clone())
    }

    pub fn locate_item(&self, id: Uuid, source: &Path) -> Result<()> {
        let index = Index::read(self.root())?;
        index.check()?;
        let record = index
            .record(id)
            .ok_or_else(|| Error::Invalid(format!("Unknown item {id}")))?;
        if record.storage == Some(Storage::Linked) {
            if record.missing {
                return Err(Error::Invalid(
                    "This link was removed. Add it again from the project.".into(),
                ));
            }
            return crate::items::links::locate(self.root(), id, source);
        }
        let relative = source
            .strip_prefix(self.root())
            .ok()
            .and_then(Path::to_str)
            .and_then(ItemPath::parse)
            .ok_or_else(|| Error::Invalid("Choose a file in Notes or Research".into()))?;
        crate::items::file_path(self.root(), &relative.project_path())?;
        if record.storage.is_none()
            || index.find(&relative).is_some_and(|other| other != id)
            || relative.note_path().is_some_and(|path| self.note(&path).is_some())
            || index.find(&relative).is_none() && is_page(self.root(), &relative)?
        {
            return Err(Error::Invalid("Choose an unassigned reference file".into()));
        }
        crate::vcs::ignore_reference(self.root(), &relative.project_path())?;
        index.edit_record(self.root(), id, |doc| {
            doc.insert("path", toml_edit::value(relative.project_path()));
            doc.remove("missing");
        })
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_detach_keeps_missing_identity_after_path_reuse() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Project::create(dir.path().join("Book"), "Book").unwrap();
        let page = p.create_note(None, "Chart", None).unwrap();
        let path = ItemPath::parse("research/map.png").unwrap();
        let file = p.root().join(path.project_path());
        std::fs::write(&file, "old").unwrap();
        p.refresh();
        p.attach_files(&page, std::slice::from_ref(&path)).unwrap();
        let index = Index::read(p.root()).unwrap();
        let owner = index.find(&ItemPath::from_note(&page).unwrap()).unwrap();
        let id = index.find(&path).unwrap();
        p.delete_note(&path.note_path().unwrap()).unwrap();
        std::fs::write(&file, "new").unwrap();
        p.enable_item_links().unwrap();
        let index = Index::read(p.root()).unwrap();
        assert!(index.attachment_source(p.root(), id).is_err());
        assert_eq!(index.attachment_source(p.root(), index.find(&path).unwrap()).unwrap(), file);
        p.detach_file(&page, id).unwrap();
        assert!(p.restore_attachments(&page, Uuid::new_v4(), &[id], &[]).is_err());
        p.restore_attachments(&page, owner, &[id], &[]).unwrap();
        assert_eq!(p.attachments(&page).unwrap(), [id]);
        let new_page = p.root().join("notes/new.md");
        std::fs::write(&new_page, "unscanned prose").unwrap();
        assert!(p.locate_item(id, &new_page).is_err());
    }

    #[test]
    fn a_disappearing_page_is_a_scan_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = ItemPath::parse("notes/page.txt").unwrap();
        std::fs::create_dir(dir.path().join("notes")).unwrap();
        assert!(matches!(is_page(dir.path(), &path), Err(Error::Io { .. })));
        std::fs::write(dir.path().join(path.project_path()), [255]).unwrap();
        assert!(!is_page(dir.path(), &path).unwrap());
    }
}
