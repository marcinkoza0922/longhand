//! The project's notes (`docs/design/sections/notes.md`): what is in
//! `notes/`, new notes and folders, and saving. Renaming, moving and
//! deleting are in `files`, the way to the Codex and back in `codex`.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Problem, check_file_unchanged, no_type};
use crate::filename::{check_name, natural_cmp};
use crate::fsutil::write_atomic;
use crate::note::{NOTES_DIR, Note, NoteMeta, NotePath};
use crate::{Error, Project, Result, Slug};

mod codex;
mod combine;
mod files;
mod proofreading;
mod web;
pub use web::bookmark_stem;

pub use codex::EntityUses;

/// What is in `notes/`, as last read or written.
#[derive(Debug, Default)]
pub(super) struct NoteStore {
    pub(super) files: BTreeMap<String, crate::research::Entry>,
    pub(super) notes: BTreeMap<NotePath, Note>,
    pub(super) folders: BTreeSet<NotePath>,
}

/// The notes and folders on disk.
#[derive(Debug, Default)]
pub(super) struct Listing {
    pub(super) files: BTreeMap<String, crate::research::Entry>,
    pub(super) notes: BTreeSet<NotePath>,
    pub(super) folders: BTreeSet<NotePath>,
}

impl Project {
    /// Every note, by path.
    pub fn notes(&self) -> impl Iterator<Item = (&NotePath, &Note)> {
        self.pages().filter(|(path, _)| path.section() == crate::items::Section::Notes)
    }

    pub fn reference_files(&self) -> impl Iterator<Item = &String> {
        self.notes.files.keys().chain(self.research.iter().filter_map(|(path, entry)| {
            if matches!(entry, crate::research::Entry::File { .. })
                && !NotePath::page_path(path).is_some_and(|p| self.note(&p).is_some()) {
                Some(path)
            } else { None }
        }))
    }

    pub fn note_files(&self) -> &BTreeMap<String, crate::research::Entry> {
        &self.notes.files
    }

    pub fn pages(&self) -> impl Iterator<Item = (&NotePath, &Note)> {
        self.notes.notes.iter()
    }

    pub fn note(&self, path: &NotePath) -> Option<&Note> {
        self.notes.notes.get(path)
    }

    /// Every folder in Notes, at any depth, in order ([`natural_cmp`]).
    pub fn page_folders(&self) -> impl Iterator<Item = &NotePath> {
        self.notes.folders.iter()
    }

    pub fn note_folders(&self) -> Vec<&NotePath> {
        let mut folders: Vec<_> = self.notes.folders.iter().filter(|path| path.section() == crate::items::Section::Notes).collect();
        folders.sort_by(|a, b| by_parts(a, b));
        folders
    }

    pub fn has_note_folder(&self, path: &NotePath) -> bool {
        self.notes.folders.contains(path)
    }

    /// The folders, then the notes, right in `folder` (or at the top of
    /// Notes), each in order.
    pub fn notes_in(&self, folder: Option<&NotePath>) -> (Vec<&NotePath>, Vec<&NotePath>) {
        let section = folder.map_or(crate::items::Section::Notes, NotePath::section);
        let here = |path: &&NotePath| path.section() == section && path.parent().as_ref() == folder;
        let mut folders: Vec<_> = self.notes.folders.iter().filter(here).collect();
        let mut notes: Vec<_> = self.notes.notes.keys().filter(here).collect();
        folders.sort_by(|a, b| natural_cmp(a.file_name(), b.file_name()));
        notes.sort_by(|a, b| natural_cmp(a.name(), b.name()).then_with(|| a.cmp(b)));
        (folders, notes)
    }

    /// The file of a note, or the folder on disk.
    pub fn note_file(&self, path: &NotePath) -> PathBuf {
        self.root.join(path.to_project())
    }

    /// Make an empty note called `name` in `folder`, with the fields of
    /// `template` if there is one. A name that's taken gets a number.
    pub fn create_note(
        &mut self,
        folder: Option<&NotePath>,
        name: &str,
        template: Option<&Slug>,
    ) -> Result<NotePath> {
        self.check_folder(folder)?;
        if let Some(kind) = template.filter(|kind| self.entity_type(kind).is_none()) {
            return Err(no_type(kind));
        }
        if folder.is_some_and(|folder| folder.section() == crate::items::Section::Research) {
            return self.create_research_page(folder, name, template);
        }
        let path = self.free_note_path(folder, check_name(name)?, ".md", None);
        self.check_reservation(&path)?;
        self.write_note(&path, Note::new(template)?)?;
        Ok(path)
    }

    /// Make a folder called `name` in `folder`.
    pub fn create_note_folder(
        &mut self,
        folder: Option<&NotePath>,
        name: &str,
    ) -> Result<NotePath> {
        self.check_folder(folder)?;
        if folder.is_some_and(|folder| folder.section() == crate::items::Section::Research) {
            return self.create_research_folder(folder, name);
        }
        let parent = folder.map_or_else(|| NOTES_DIR.to_owned(), NotePath::to_project);
        if folder.is_none() {
            let root = self.root.join(NOTES_DIR);
            fs::create_dir_all(&root).map_err(|e| Error::io(&root, e))?;
        }
        crate::fsutil::checked_path(&self.root, &parent)?;
        let path = self.free_note_path(folder, check_name(name)?, "", None);
        self.check_reservation(&path)?;
        let dir = self.note_file(&path);
        fs::create_dir(&dir).map_err(|e| Error::io(&dir, e))?;
        self.notes.folders.insert(path.clone());
        Ok(path)
    }

    /// Write a note's fields and the prose under them, or, for one without
    /// fields, `prose` as the whole file; a no-op if nothing changed. Fails with [`Error::ChangedOnDisk`] if the file changed on
    /// disk since it was read or written; nothing is written then.
    pub fn save_note(
        &mut self,
        path: &NotePath,
        meta: Option<&NoteMeta>,
        prose: &str,
    ) -> Result<()> {
        let note = self.note(path).ok_or_else(|| no_note(path))?;
        if note.prose() == prose && note.meta() == meta {
            return Ok(());
        }
        self.write_page_edit(path, &note.to_text(), note.edited(meta, prose)?)
    }

    /// Like [`Self::save_note`], but writes even if the file changed on disk.
    pub fn overwrite_note(
        &mut self,
        path: &NotePath,
        meta: Option<&NoteMeta>,
        prose: &str,
    ) -> Result<()> {
        let note = self.note(path).ok_or_else(|| no_note(path))?;
        let edited = note.edited(meta, prose)?;
        let disk = read_page(&self.root, path)?;
        let current = Note::parse(path, &disk);
        if (note.has_web_block() || current.has_web_block()) && !note.same_page_kind(&current) {
            return Err(Error::ChangedOnDisk(self.note_file(path)));
        }
        self.write_page_edit(path, &disk, edited)
    }

    /// The editor's base predates any watcher refresh. A repair editor
    /// continues to supply the entire file until it is reopened.
    pub fn save_text_page(&mut self, path: &NotePath, base: &Note, text: &str, raw: bool, keep: bool) -> Result<()> {
        let current = self.note(path).ok_or_else(|| no_note(path))?;
        if !base.same_page_kind(current) && (base.has_web_block() || current.has_web_block())
            || !keep && base.to_text() != current.to_text()
        {
            return Err(Error::ChangedOnDisk(self.note_file(path)));
        }
        if keep && !raw {
            return self.overwrite_note(path, None, text);
        }
        let edited = if raw && base.has_web_block() {
            Note::reparse_repair(path, text)
        } else if raw {
            Note::parse(path, text)
        } else {
            base.edited(None, text)?
        };
        let before = base.to_text();
        if edited.to_text() == before && !keep {
            return Ok(());
        }
        self.write_page_edit(path, &before, edited)
    }

    fn write_page_edit(&mut self, path: &NotePath, before: &str, note: Note) -> Result<()> {
        let file = crate::fsutil::checked_path(&self.root, &path.to_project())?;
        crate::fsutil::write_checked(&file, Some(before), &note.to_text())?;
        self.cache_page(path, note);
        Ok(())
    }

    pub(super) fn cache_page(&mut self, path: &NotePath, note: Note) {
        let file = self.note_file(path);
        let problem = note.protected_range().map(|_| Problem {
            path: file.clone(),
            message: "Repair the web reference block in the page text.".into(),
        });
        self.replace_problems(&file, problem);
        self.notes.notes.insert(path.clone(), note);
    }

    /// Look at a note's text anew, before it is opened: in one open as text
    /// the writer may have typed a template into the frontmatter.
    pub fn reparse_note(&mut self, path: &NotePath) {
        if let Some(note) = self.notes.notes.get_mut(path) {
            *note = Note::parse(path, &note.to_text());
        }
    }

    /// Read a note from disk again, replacing what's in memory.
    pub fn reload_note(&mut self, path: &NotePath) -> Result<()> {
        let text = read_page(&self.root, path)?;
        self.cache_page(path, Note::parse(path, &text));
        Ok(())
    }

    /// Give a note the fields of `kind`, or take its template away: what
    /// the fields hold stays in the file.
    pub fn set_note_template(&mut self, path: &NotePath, kind: Option<&Slug>) -> Result<()> {
        if path.is_plain_text() {
            return Err(Error::Invalid(
                "only a Markdown (.md) note can have fields".into(),
            ));
        }
        if let Some(kind) = kind.filter(|kind| self.entity_type(kind).is_none()) {
            return Err(no_type(kind));
        }
        let note = self.note(path).ok_or_else(|| no_note(path))?;
        let changed = match kind {
            Some(kind) => note.with_template(kind)?,
            None => note.without_template()?,
        };
        self.check_note_on_disk(path)?;
        self.write_note(path, changed)
    }

    /// Write a note's file, and keep it.
    fn write_note(&mut self, path: &NotePath, note: Note) -> Result<()> {
        let file = self.note_file(path);
        let target = crate::fsutil::checked_path(&self.root, &path.to_project()).or_else(|error| {
            if matches!(&error, Error::Io {source, ..} if source.kind() == std::io::ErrorKind::NotFound) {
                Ok(file)
            } else {
                Err(error)
            }
        })?;
        write_atomic(&target, note.to_text().as_bytes())?;
        self.notes.notes.insert(path.clone(), note);
        Ok(())
    }

    pub fn check_note_on_disk(&self, path: &NotePath) -> Result<()> {
        let note = self.note(path).ok_or_else(|| no_note(path))?;
        check_file_unchanged(
            &crate::fsutil::checked_path(&self.root, &path.to_project())?,
            &note.to_text(),
        )
    }

    fn check_folder(&self, folder: Option<&NotePath>) -> Result<()> {
        match folder.filter(|folder| !self.has_note_folder(folder)) {
            Some(folder) => Err(Error::Invalid(format!(
                "there is no folder {folder} in Notes"
            ))),
            None => Ok(()),
        }
    }

    /// `stem` with `extension` in `folder`, or with a number after it if
    /// that is taken by anything there, whatever its case: some file
    /// systems don't tell names apart by it. `itself` is the name of the
    /// file that is being renamed, which takes none.
    fn free_note_path(
        &self,
        folder: Option<&NotePath>,
        stem: &str,
        extension: &str,
        itself: Option<&str>,
    ) -> NotePath {
        let dir = folder.map_or_else(
            || self.root.join(NOTES_DIR),
            |folder| self.note_file(folder),
        );
        let taken: BTreeSet<String> = (fs::read_dir(dir).into_iter().flatten().flatten())
            .map(|entry| entry.file_name())
            .filter(|name| Some(name.as_os_str()) != itself.map(OsStr::new))
            .map(|name| name.to_string_lossy().to_lowercase())
            .collect();
        let name = std::iter::once(format!("{stem}{extension}"))
            .chain((2..).map(|n: u32| format!("{stem} {n}{extension}")))
            .find(|name| !taken.contains(&name.to_lowercase()))
            .expect("some number is free");
        NotePath::join(folder, &name)
    }

    fn check_reservation(&self, path: &NotePath) -> Result<()> {
        let index = crate::items::records::Index::read(&self.root)?;
        index.check()?;
        if index.iter().any(|(_, record)| !record.missing && record.path.note_path().is_some_and(|item| item == *path || item.is_in(path))) {
            return Err(Error::Invalid(format!("{} is already reserved", path.to_project())));
        }
        Ok(())
    }

    pub fn create_research_folder(&mut self, folder: Option<&NotePath>, name: &str) -> Result<NotePath> {
        self.check_folder(folder)?;
        let parent = folder.map_or_else(|| "research".to_owned(), NotePath::to_project);
        let path = NotePath::page_path(&format!("{parent}/{}", check_name(name)?)).ok_or_else(|| Error::Invalid("Invalid folder".into()))?;
        self.check_reservation(&path)?;
        let root = self.root.join("research");
        fs::create_dir_all(&root).map_err(|e| Error::io(&root,e))?;
        let dir = crate::fsutil::checked_path(&self.root, &parent)?.join(path.file_name());
        fs::create_dir(&dir).map_err(|e| Error::io(&dir,e))?;
        self.notes.folders.insert(path.clone());
        self.refresh_research();
        Ok(path)
    }

    pub fn create_research_page(&mut self, folder: Option<&NotePath>, name: &str, template: Option<&Slug>) -> Result<NotePath> {
        self.check_folder(folder)?;
        if let Some(kind) = template.filter(|kind| self.entity_type(kind).is_none()) {
            return Err(no_type(kind));
        }
        let parent = folder.map_or_else(|| "research".to_owned(), NotePath::to_project);
        let path = NotePath::page_path(&format!("{parent}/{}.md", check_name(name)?))
            .ok_or_else(|| Error::Invalid("Invalid page name".into()))?;
        self.check_reservation(&path)?;
        let file = self.note_file(&path);
        if let Some(folder) = folder {
            crate::fsutil::checked_path(&self.root, &folder.to_project())?;
        } else {
            fs::create_dir_all(self.root.join("research")).map_err(|e| Error::io(&file, e))?;
            crate::fsutil::checked_path(&self.root, "research")?;
        }
        let note = Note::new(template)?;
        crate::fsutil::write_checked(&file, None, &note.to_text())?;
        self.notes.notes.insert(path.clone(), note);
        self.refresh_research();
        Ok(path)
    }

    /// Read every note. What can't be read is reported, and isn't shown.
    pub(crate) fn load_notes(&mut self, problems: &mut Vec<Problem>) {
        let Listing { notes, folders, files } = match list(&self.root) {
            Ok(listing) => listing,
            Err(error) => {
                problems.push(Problem {
                    path: self.root.join(NOTES_DIR),
                    message: error.to_string(),
                });
                return;
            }
        };
        self.notes.folders = folders;
        self.notes.files = files;
        if let Ok(index) = crate::items::records::Index::read(&self.root) {
            for message in index.problems {
                problems.push(Problem { path: self.root.join("item-links"), message });
            }
        }
        let loaded = super::map_batch(notes.into_iter().collect(), |path| {
            let file = self.note_file(&path);
            read_page(&self.root, &path)
                .map(|text| (Note::parse(&path, &text), path))
                .map_err(|e| Problem {
                    path: file,
                    message: e.to_string(),
                })
        });
        for result in loaded {
            match result {
                Ok((note, path)) => {
                    if note.protected_range().is_some() {
                        problems.push(Problem {
                            path: self.note_file(&path),
                            message: "Repair the web reference block in the page text.".into(),
                        });
                    }
                    self.notes.files.remove(&path.to_project());
                    self.notes.notes.insert(path, note);
                }
                Err(problem) => problems.push(problem),
            }
        }
    }
}

pub(super) fn no_note(path: &NotePath) -> Error {
    Error::Invalid(format!("there is no note {path}"))
}

/// The order of paths whose folders may differ: part by part.
fn by_parts(a: &NotePath, b: &NotePath) -> std::cmp::Ordering {
    let (mut left, mut right) = (a.as_str().split('/'), b.as_str().split('/'));
    loop {
        match (left.next(), right.next()) {
            (Some(l), Some(r)) => {
                let order = natural_cmp(l, r);
                if order.is_ne() {
                    return order;
                }
            }
            (l, r) => return l.is_some().cmp(&r.is_some()),
        }
    }
}

pub(super) fn read_page(root: &Path, path: &NotePath) -> Result<String> {
    crate::items::ItemPath::from_note(path)
        .ok_or_else(|| no_note(path))?
        .read_page(root)
}

pub(super) fn list(root: &Path) -> Result<Listing> {
    let mut out = Listing::default();
    let records = crate::items::records::Index::read(root)?;
    for (_, record) in records.iter() {
        if record.missing || record.storage.is_none() { continue; }
        let Some(path) = record.path.note_path() else { continue };
        let mut parent = path.parent();
        while let Some(folder) = parent {
            parent = folder.parent();
            out.folders.insert(folder);
        }
        if path.section() == crate::items::Section::Notes {
            out.files.insert(path.to_project(), crate::research::Entry::File { bytes: 0, modified: None });
        }
    }
    for section in [crate::items::Section::Notes, crate::items::Section::Research] {
    for (item, entry) in crate::items::discover(root, section)? {
        if section == crate::items::Section::Notes && matches!(entry, crate::research::Entry::File { .. }) {
            out.files.insert(item.project_path(), entry.clone());
        }
        if records.find(&item).and_then(|id| records.record(id)).is_some_and(|record| record.storage.is_some()) {
            continue;
        }
        let Some(path) = item.note_path() else {
            continue;
        };
        match entry {
            crate::research::Entry::Folder => {
                out.folders.insert(path);
            }
            crate::research::Entry::File { .. } if path.is_note() => {
                out.notes.insert(path);
            }
            crate::research::Entry::File { .. } => {}
        }
    }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
