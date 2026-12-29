//! Renaming, moving and deleting notes and their folders. What the app
//! does here is what a file manager would: the files are the organisation.

use std::fs;
use std::io::Read as _;

use super::no_note;
use crate::filename::check_name;
use crate::note::NotePath;
use crate::project::remove_file_if_exists;
use crate::{Error, Project, Result};

impl Project {
    /// Rename a note or a folder. A name that's taken gets a number.
    /// Returns where it is now.
    pub fn rename_note(&mut self, path: &NotePath, name: &str) -> Result<NotePath> {
        self.check_in_notes(path)?;
        let extension = if self.has_note_folder(path) { "" } else {
            path.file_name().rsplit_once('.').and_then(|(_, ext)| path.file_name().get(path.file_name().len() - ext.len() - 1..)).unwrap_or("")
        };
        let name = name.trim();
        // The extension, if the writer typed it too.
        let typed = name.len().checked_sub(extension.len()).and_then(|at| name.split_at_checked(at));
        let stem = match typed {
            Some((stem, end)) if !extension.is_empty() && end.eq_ignore_ascii_case(extension) => stem,
            _ => name,
        };
        if self.manifest.format < crate::manifest::ITEM_LINKS_FORMAT && path.section() == crate::items::Section::Notes {
            let new = self.free_note_path(path.parent().as_ref(), check_name(stem)?, extension, Some(path.file_name()));
            return self.move_to(path, new);
        }
        let parent = path.parent().map_or_else(|| path.section().directory().to_owned(), |p| p.to_project());
        let new = NotePath::page_path(&format!("{parent}/{}{extension}", check_name(stem)?)).ok_or_else(|| no_note(path))?;
        self.move_to(path, new)
    }

    /// Move a note or a folder into `folder`, or to the top of Notes. A
    /// name that's taken there gets a number. Returns where it is now.
    pub fn move_note(&mut self, path: &NotePath, folder: Option<&NotePath>) -> Result<NotePath> {
        self.check_in_notes(path)?;
        self.check_folder(folder)?;
        if folder.is_some_and(|folder| folder == path || folder.is_in(path)) {
            return Err(Error::Invalid("a folder can't be moved into itself".into()));
        }
        if path.parent().as_ref() == folder {
            return Ok(path.clone());
        }
        let is_folder = self.has_note_folder(path);
        let (stem, extension) = if is_folder { (path.file_name(), "") } else { (path.name(), path.extension()) };
        let new = self.free_note_path(folder, stem, extension, None);
        self.move_to(path, new)
    }

    /// Detect later edits or a replacement at a moved note's new path.
    /// Include files the binder doesn't list, without retaining their bytes.
    pub fn note_move_fingerprint(&self, path: &NotePath) -> Result<[u8; 32]> {
        let mut hash = blake3::Hasher::new();
        let mut buffer = [0; 8192];
        let index = crate::items::records::Index::read(self.root())?;
        for (id, record) in index.iter() {
            if record.path.note_path().is_some_and(|p| p == *path || p.is_in(path)) {
                hash.update(id.as_bytes()).update(record.original.as_bytes());
            }
        }
        for name in self.files_at_note(path)? {
            let file = self.root.join(&name);
            let mut content = blake3::Hasher::new();
            if file.is_symlink() || !file.is_file() {
                return Err(Error::ChangedOnDisk(file));
            }
            let mut reader = fs::File::open(&file).map_err(|e| Error::io(&file, e))?;
            loop {
                let count = reader.read(&mut buffer).map_err(|e| Error::io(&file, e))?;
                if count == 0 {
                    break;
                }
                content.update(buffer.get(..count).expect("read at most the buffer's length"));
            }
            hash.update(blake3::hash(name.as_bytes()).as_bytes()).update(content.finalize().as_bytes());
        }
        Ok(*hash.finalize().as_bytes())
    }

    /// Reverse a move, even if a collision gave the note a new name.
    /// A later occupant of its old name must never be replaced.
    pub fn undo_note_move(&mut self, path: &NotePath, original: &NotePath, expected: &[u8; 32]) -> Result<()> {
        self.check_in_notes(path)?;
        self.check_folder(original.parent().as_ref())?;
        let destination = self.note_file(original);
        for note in [path, original] {
            for part in self.note_file(note).ancestors().take_while(|p| *p != self.root()) {
                if part.is_symlink() {
                    return Err(Error::ChangedOnDisk(part.to_owned()));
                }
            }
        }
        if destination.try_exists().map_err(|e| Error::io(&destination, e))? {
            return Err(Error::ChangedOnDisk(destination));
        }
        if &self.note_move_fingerprint(path)? != expected {
            return Err(Error::ChangedOnDisk(self.note_file(path)));
        }
        self.move_to(path, original.clone()).map(|_| ())
    }

    pub(super) fn move_to(&mut self, path: &NotePath, new: NotePath) -> Result<NotePath> {
        if path == &new {
            return Ok(new);
        }
        self.check_note_move(path, &new)?;
        let root = self.root.join(new.section().directory());
        if !root.exists() {
            fs::create_dir(&root).map_err(|e| Error::io(&root, e))?;
        }
        crate::items::records::moves::relocate(&self.root, path, &new)?;
        self.apply_note_move(path, new)
    }

    pub(super) fn check_note_move(&self, path: &NotePath, new: &NotePath) -> Result<()> {
        self.check_cover_move(path)?;
        for note in self.notes.notes.keys() {
            let Some(destination) = note.moved(path, new) else { continue };
            self.decision_file(note)?;
            let next = self.decision_file(&destination)?;
            if next.exists() {
                return Err(Error::ChangedOnDisk(next));
            }
        }
        Ok(())
    }

    fn decision_file(&self, path: &NotePath) -> Result<std::path::PathBuf> {
        let file = crate::fsutil::optional_path(self.root(), &Self::note_decision_path(path))?;
        if file.exists() && !file.is_file() {
            return Err(Error::ChangedOnDisk(file));
        }
        Ok(file)
    }

    pub(super) fn apply_note_move(&mut self, path: &NotePath, new: NotePath) -> Result<NotePath> {
        for note in self.notes.notes.keys() {
            let Some(destination) = note.moved(path, &new) else { continue };
            let old = self.decision_file(note)?;
            if !old.is_file() { continue; }
            let next = self.decision_file(&destination)?;
            if let Some(dir) = next.parent() {
                fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
            }
            #[cfg(target_os = "linux")]
            rustix::fs::renameat_with(rustix::fs::CWD, &old, rustix::fs::CWD, &next, rustix::fs::RenameFlags::NOREPLACE)
                .map_err(|e| Error::io(&old, e.into()))?;
            #[cfg(not(target_os = "linux"))]
            fs::rename(&old, &next).map_err(|e| Error::io(&old, e))?;
        }
        let moved = |p: NotePath| p.moved(path, &new).unwrap_or(p);
        self.notes.folders = std::mem::take(&mut self.notes.folders).into_iter().map(moved).collect();
        self.notes.notes = std::mem::take(&mut self.notes.notes).into_iter().map(|(p, note)| (moved(p), note)).collect();
        self.refresh_research();
        self.notes.files = super::list(&self.root)?.files;
        for page in self.notes.notes.keys() {
            self.notes.files.remove(&page.to_project());
        }
        Ok(new)
    }

    fn check_cover_move(&self, path: &NotePath) -> Result<()> {
        let mut books = Vec::new();
        let covers = self.manifest.manuscript.books.iter().map(|(id, book)| (id.to_string(), book.cover.as_deref()))
            .chain(std::iter::once((self.title().to_owned(), self.manifest.export.cover.as_deref())));
        for (name, cover) in covers {
            if cover.and_then(|p| NotePath::page_path(p.trim().strip_prefix("./").unwrap_or(p.trim()))).is_some_and(|cover| cover == *path || cover.is_in(path)) {
                books.push(name);
            }
        }
        if books.is_empty() { Ok(()) } else {
            Err(Error::Invalid(format!("Change the cover of {} first.", books.join(", "))))
        }
    }

    pub fn move_item(&mut self, from: &NotePath, folder: Option<&NotePath>, section: crate::items::Section) -> Result<NotePath> {
        self.check_in_notes(from)?;
        self.check_folder(folder)?;
        let parent = folder.map_or_else(|| section.directory().to_owned(), NotePath::to_project);
        let to = NotePath::page_path(&format!("{parent}/{}", from.file_name())).ok_or_else(|| no_note(from))?;
        self.move_to(from, to)
    }

    /// Delete a note's file, or a folder and everything in it. Callers ask,
    /// and commit a snapshot, first; [`Self::files_at_note`] says what goes.
    pub fn delete_note(&mut self, path: &NotePath) -> Result<()> {
        self.check_in_notes(path)?;
        self.check_cover_move(path)?;
        let index = crate::items::records::Index::read(self.root())?;
        index.check()?;
        let file = self.note_file(path);
        let virtual_item = !file.exists() && index.iter()
            .any(|(_, record)| record.path.note_path().is_some_and(|p| p == *path || p.is_in(path)));
        if !virtual_item {
            crate::fsutil::checked_path(&self.root, &path.to_project())?;
        }
        for (_, record) in index.iter() {
            if !record.missing && record.storage == Some(crate::items::records::Storage::Linked)
                && record.path.note_path().is_some_and(|p| p == *path || p.is_in(path))
                && self.root.join(record.path.project_path()).exists() {
                return Err(Error::ChangedOnDisk(self.root.join(record.path.project_path())));
            }
        }
        let gone = |p: &NotePath| p == path || p.is_in(path);
        for note in self.notes.notes.keys().filter(|p| gone(p)) {
            self.decision_file(note)?;
        }
        crate::items::records::recovery::delete(self.root(), path)?;
        for note in self.notes.notes.keys().filter(|p| gone(p)) {
            remove_file_if_exists(&self.decision_file(note)?)?;
        }
        self.notes.folders.retain(|p| !gone(p));
        self.notes.notes.retain(|p, _| !gone(p));
        self.notes.files.retain(|p, _| !NotePath::page_path(p).is_some_and(|item| gone(&item)));
        self.refresh_research();
        Ok(())
    }

    /// Every file that deleting a note or a folder takes away, hidden ones
    /// and those that aren't notes included, by path from the project's
    /// root. A link counts as a file: what it names stays.
    pub fn files_at_note(&self, path: &NotePath) -> Result<Vec<String>> {
        let mut out = Vec::new();
        let mut stack = vec![(self.note_file(path), path.to_project())];
        while let Some((file, name)) = stack.pop() {
            let meta = match fs::symlink_metadata(&file) {
                Ok(meta) => meta,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(Error::io(&file, e)),
            };
            if !meta.is_dir() {
                out.push(name);
                continue;
            }
            for entry in fs::read_dir(&file).map_err(|e| Error::io(&file, e))? {
                let entry = entry.map_err(|e| Error::io(&file, e))?;
                stack.push((entry.path(), format!("{name}/{}", entry.file_name().to_string_lossy())));
            }
        }
        out.sort();
        Ok(out)
    }

    fn check_in_notes(&self, path: &NotePath) -> Result<()> {
        if self.note(path).is_some() || self.has_note_folder(path)
            || self.notes.files.contains_key(&path.to_project()) || self.research.contains_key(&path.to_project()) {
            Ok(())
        } else { Err(no_note(path)) }
    }
}
