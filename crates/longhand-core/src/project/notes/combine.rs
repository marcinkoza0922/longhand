//! Combine notes in binder order, keeping their complete text, including
//! any fields. Check actual directory entries before removing a folder.

use std::fs;

use super::no_note;
use crate::note::NotePath;
use crate::{Error, Project, Result};

impl Project {
    pub fn flat_notes(&self, folder: &NotePath) -> Option<Vec<NotePath>> {
        let (folders, notes) = self.notes_in(Some(folder));
        if !folders.is_empty() || notes.is_empty() {
            return None;
        }
        let dir = self.note_file(folder);
        if dir.is_symlink() {
            return None;
        }
        let entries = fs::read_dir(dir).ok()?;
        for note in &notes {
            if !self.note_file(note).is_file() || self.note_file(note).is_symlink() {
                return None;
            }
        }
        (entries.count() == notes.len()).then(|| notes.into_iter().cloned().collect())
    }

    pub fn combine_notes(&mut self, paths: &[NotePath], folder: Option<&NotePath>, prepend: bool) -> Result<NotePath> {
        let (first, rest) = paths.split_first().ok_or_else(|| Error::Invalid("Choose notes to combine.".into()))?;
        if let Some(folder) = folder && self.flat_notes(folder).as_deref() != Some(paths) {
            return Err(Error::Invalid("The folder changed. Try again.".into()));
        }
        let mut texts = Vec::new();
        for path in paths {
            let note = self.note(path).ok_or_else(|| no_note(path))?;
            note.check_flatten()?;
            if !self.attachments(path)?.is_empty() {
                return Err(Error::Invalid("Remove attachments before combining pages.".into()));
            }
            if self.note_file(path).is_symlink() {
                return Err(Error::ChangedOnDisk(self.note_file(path)));
            }
            self.check_note_on_disk(path)?;
            texts.push(note.to_text());
        }
        if prepend {
            texts.reverse();
        }
        let text = texts.join("\n\n");
        let target = if let Some(folder) = folder {
            let parent = folder.parent();
            let path = match folder.section() {
                crate::items::Section::Notes => self.create_note(parent.as_ref(), folder.file_name(), None)?,
                crate::items::Section::Research => self.create_research_page(parent.as_ref(), folder.file_name(), None)?,
            };
            self.save_note(&path, None, &text)?;
            path
        } else {
            self.save_note(first, None, &text)?;
            first.clone()
        };
        self.reparse_note(&target);
        for path in rest {
            self.delete_note(path)?;
        }
        if let Some(folder) = folder {
            self.delete_note(first)?;
            let dir = self.note_file(folder);
            fs::remove_dir(&dir).map_err(|e| Error::io(&dir, e))?;
            self.notes.folders.remove(folder);
        }
        Ok(target)
    }

    pub fn group_notes(&mut self, target: &NotePath, other: &NotePath) -> Result<NotePath> {
        if target == other {
            return Err(Error::Invalid("Choose two different pages.".into()));
        }
        self.check_note_on_disk(target)?;
        self.check_note_on_disk(other)?;
        self.check_cover_move(target)?;
        self.check_cover_move(other)?;
        let parent = target.parent();
        let folder = match target.section() {
            crate::items::Section::Notes => self.create_note_folder(parent.as_ref(), target.name())?,
            crate::items::Section::Research => self.create_research_folder(parent.as_ref(), target.name())?,
        };
        let [moved, next] = Self::grouped_paths(&folder, target, other);
        if let Err(error) = crate::items::records::moves::relocate_pair(&self.root, target, &moved, Some((other, &next))) {
            let dir = self.note_file(&folder);
            if fs::remove_dir(&dir).is_ok() {
                self.notes.folders.remove(&folder);
            }
            return Err(error);
        }
        self.follow_move(target, moved)?;
        self.follow_move(other, next)?;
        Ok(folder)
    }

    pub fn grouped_paths(folder: &NotePath, target: &NotePath, other: &NotePath) -> [NotePath; 2] {
        let moved = NotePath::join(Some(folder), target.file_name());
        let next = if target.file_name().to_lowercase() == other.file_name().to_lowercase() {
            NotePath::join(Some(folder), &format!("{} 2{}", other.name(), other.extension()))
        } else {
            NotePath::join(Some(folder), other.file_name())
        };
        [moved, next]
    }
}
