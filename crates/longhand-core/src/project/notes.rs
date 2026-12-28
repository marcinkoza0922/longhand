//! The project's notes (`docs/design/sections/notes.md`): what is in
//! `notes/`, new notes and folders, and saving. Renaming, moving and
//! deleting are in `files`, the way to the Codex and back in `codex`.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use super::{Problem, check_file_unchanged, no_type};
use crate::filename::{check_name, natural_cmp};
use crate::fsutil::{read_to_string, write_atomic};
use crate::note::{NOTES_DIR, Note, NoteMeta, NotePath};
use crate::{Error, Project, Result, Slug};

mod codex;
mod combine;
mod files;
mod proofreading;

pub use codex::EntityUses;

/// What is in `notes/`, as last read or written.
#[derive(Debug, Default)]
pub(super) struct NoteStore {
    pub(super) notes: BTreeMap<NotePath, Note>,
    pub(super) folders: BTreeSet<NotePath>,
}

/// The notes and folders on disk.
#[derive(Debug, Default)]
pub(super) struct Listing {
    pub(super) notes: BTreeSet<NotePath>,
    pub(super) folders: BTreeSet<NotePath>,
}

impl Project {
    /// Every note, by path.
    pub fn notes(&self) -> impl Iterator<Item = (&NotePath, &Note)> {
        self.notes.notes.iter()
    }

    pub fn note(&self, path: &NotePath) -> Option<&Note> {
        self.notes.notes.get(path)
    }

    /// Every folder in Notes, at any depth, in order ([`natural_cmp`]).
    pub fn note_folders(&self) -> Vec<&NotePath> {
        let mut folders: Vec<_> = self.notes.folders.iter().collect();
        folders.sort_by(|a, b| by_parts(a, b));
        folders
    }

    pub fn has_note_folder(&self, path: &NotePath) -> bool {
        self.notes.folders.contains(path)
    }

    /// The folders, then the notes, right in `folder` (or at the top of
    /// Notes), each in order.
    pub fn notes_in(&self, folder: Option<&NotePath>) -> (Vec<&NotePath>, Vec<&NotePath>) {
        let here = |path: &&NotePath| path.parent().as_ref() == folder;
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
    pub fn create_note(&mut self, folder: Option<&NotePath>, name: &str, template: Option<&Slug>) -> Result<NotePath> {
        self.check_folder(folder)?;
        if let Some(kind) = template.filter(|kind| self.entity_type(kind).is_none()) {
            return Err(no_type(kind));
        }
        let path = self.free_note_path(folder, check_name(name)?, ".md", None);
        self.write_note(&path, Note::new(template)?)?;
        Ok(path)
    }

    /// Make a folder called `name` in `folder`.
    pub fn create_note_folder(&mut self, folder: Option<&NotePath>, name: &str) -> Result<NotePath> {
        self.check_folder(folder)?;
        let path = self.free_note_path(folder, check_name(name)?, "", None);
        let dir = self.note_file(&path);
        fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        self.notes.folders.insert(path.clone());
        Ok(path)
    }

    /// Write a note's fields and the prose under them, or, for one without
    /// fields, `prose` as the whole file; a no-op if nothing changed. Fails with [`Error::ChangedOnDisk`] if the file changed on
    /// disk since it was read or written; nothing is written then.
    pub fn save_note(&mut self, path: &NotePath, meta: Option<&NoteMeta>, prose: &str) -> Result<()> {
        let note = self.note(path).ok_or_else(|| no_note(path))?;
        if note.prose() == prose && note.meta() == meta {
            return Ok(());
        }
        self.check_note_on_disk(path)?;
        self.overwrite_note(path, meta, prose)
    }

    /// Like [`Self::save_note`], but writes even if the file changed on disk.
    pub fn overwrite_note(&mut self, path: &NotePath, meta: Option<&NoteMeta>, prose: &str) -> Result<()> {
        let note = self.note(path).ok_or_else(|| no_note(path))?;
        self.write_note(path, note.edited(meta, prose)?)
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
        let text = read_to_string(&self.note_file(path))?;
        self.notes.notes.insert(path.clone(), Note::parse(path, &text));
        Ok(())
    }

    /// Give a note the fields of `kind`, or take its template away: what
    /// the fields hold stays in the file.
    pub fn set_note_template(&mut self, path: &NotePath, kind: Option<&Slug>) -> Result<()> {
        if path.is_plain_text() {
            return Err(Error::Invalid("only a Markdown (.md) note can have fields".into()));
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
        // Through a link to what it names, instead of replacing the link.
        let target = if file.is_symlink() { file.canonicalize().map_err(|e| Error::io(&file, e))? } else { file };
        write_atomic(&target, note.to_text().as_bytes())?;
        self.notes.notes.insert(path.clone(), note);
        Ok(())
    }

    fn check_note_on_disk(&self, path: &NotePath) -> Result<()> {
        let note = self.note(path).ok_or_else(|| no_note(path))?;
        check_file_unchanged(&self.note_file(path), &note.to_text())
    }

    fn check_folder(&self, folder: Option<&NotePath>) -> Result<()> {
        match folder.filter(|folder| !self.has_note_folder(folder)) {
            Some(folder) => Err(Error::Invalid(format!("there is no folder {folder} in Notes"))),
            None => Ok(()),
        }
    }

    /// `stem` with `extension` in `folder`, or with a number after it if
    /// that is taken by anything there, whatever its case: some file
    /// systems don't tell names apart by it. `itself` is the name of the
    /// file that is being renamed, which takes none.
    fn free_note_path(&self, folder: Option<&NotePath>, stem: &str, extension: &str, itself: Option<&str>) -> NotePath {
        let dir = folder.map_or_else(|| self.root.join(NOTES_DIR), |folder| self.note_file(folder));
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

    /// Read every note. What can't be read is reported, and isn't shown.
    pub(crate) fn load_notes(&mut self, problems: &mut Vec<Problem>) {
        let Listing { notes, folders } = list(&self.root);
        self.notes.folders = folders;
        let loaded = super::map_batch(notes.into_iter().collect(), |path| {
            let file = self.note_file(&path);
            read_to_string(&file)
                .map(|text| (Note::parse(&path, &text), path))
                .map_err(|e| Problem { path: file, message: e.to_string() })
        });
        for result in loaded {
            match result {
                Ok((note, path)) => {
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

/// What is in `notes/`: folders, and `.md` and `.txt` files. Hidden ones
/// are skipped, and so are links out of the project and links that lead
/// back to a folder they are in.
pub(super) fn list(root: &Path) -> Listing {
    let mut out = Listing::default();
    let dir = root.join(NOTES_DIR);
    if let (Ok(root), Ok(real)) = (root.canonicalize(), dir.canonicalize())
        && real.starts_with(&root)
    {
        list_in(&root, &dir, None, &mut vec![real], &mut out);
    }
    out
}

/// `within`: the folder listed and those it is in, without links.
fn list_in(root: &Path, dir: &Path, folder: Option<&NotePath>, within: &mut Vec<PathBuf>, out: &mut Listing) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(path) = name.to_str().filter(|name| !name.starts_with('.')).map(|name| NotePath::join(folder, name))
        else {
            continue;
        };
        let file = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        // Only links and directories need a resolved path for containment
        // and cycle checks. This walk also runs on each folder refresh.
        if kind.is_file() {
            if path.is_note() {
                out.notes.insert(path);
            }
            continue;
        }
        let Some(real) = file.canonicalize().ok().filter(|real| !kind.is_symlink() || real.starts_with(root)) else {
            continue;
        };
        if real.is_dir() {
            if !within.contains(&real) {
                within.push(real);
                list_in(root, &file, Some(&path), within, out);
                within.pop();
                out.folders.insert(path);
            }
        } else if real.is_file() && path.is_note() {
            out.notes.insert(path);
        }
    }
}

#[cfg(test)]
mod tests;
