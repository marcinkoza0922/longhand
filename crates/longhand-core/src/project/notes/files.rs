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
        let extension = if self.has_note_folder(path) { "" } else { path.extension() };
        let name = name.trim();
        // The extension, if the writer typed it too.
        let typed = name.len().checked_sub(extension.len()).and_then(|at| name.split_at_checked(at));
        let stem = match typed {
            Some((stem, end)) if !extension.is_empty() && end.eq_ignore_ascii_case(extension) => stem,
            _ => name,
        };
        let new = self.free_note_path(path.parent().as_ref(), check_name(stem)?, extension, Some(path.file_name()));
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
        let (from, to) = (self.note_file(path), self.note_file(&new));
        fs::rename(&from, &to).map_err(|e| Error::io(&from, e))?;
        for note in self.notes.notes.keys() {
            let Some(destination) = note.moved(path, &new) else { continue };
            let old = self.root().join(Self::note_decision_path(note));
            if !old.is_file() { continue; }
            let next = self.root().join(Self::note_decision_path(&destination));
            if let Some(dir) = next.parent() {
                fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
            }
            fs::rename(&old, &next).map_err(|e| Error::io(&old, e))?;
        }
        let moved = |p: NotePath| p.moved(path, &new).unwrap_or(p);
        self.notes.folders = std::mem::take(&mut self.notes.folders).into_iter().map(moved).collect();
        self.notes.notes = std::mem::take(&mut self.notes.notes).into_iter().map(|(p, note)| (moved(p), note)).collect();
        Ok(new)
    }

    /// Delete a note's file, or a folder and everything in it. Callers ask,
    /// and commit a snapshot, first; [`Self::files_at_note`] says what goes.
    pub fn delete_note(&mut self, path: &NotePath) -> Result<()> {
        self.check_in_notes(path)?;
        let file = self.note_file(path);
        if file.is_dir() && !file.is_symlink() {
            fs::remove_dir_all(&file).map_err(|e| Error::io(&file, e))?;
        } else {
            remove_file_if_exists(&file)?;
        }
        let gone = |p: &NotePath| p == path || p.is_in(path);
        for note in self.notes.notes.keys().filter(|p| gone(p)) {
            remove_file_if_exists(&self.root().join(Self::note_decision_path(note)))?;
        }
        self.notes.folders.retain(|p| !gone(p));
        self.notes.notes.retain(|p, _| !gone(p));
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
        if self.note(path).is_some() || self.has_note_folder(path) { Ok(()) } else { Err(no_note(path)) }
    }
}
