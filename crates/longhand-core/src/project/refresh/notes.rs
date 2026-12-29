//! Refreshing Notes: folders and files added, changed, moved or removed.

use super::{ExternalChanges, Seen};
use crate::Project;
use crate::note::{NOTES_DIR, Note};
use crate::project::notes::{self, Listing};

impl Project {
    pub(super) fn refresh_notes(&mut self, changes: &mut ExternalChanges) {
        let Listing {
            notes: listed,
            folders,
            mut files,
        } = match notes::list(&self.root) {
            Ok(listing) => listing,
            Err(error) => {
                self.problems.push(super::super::Problem {
                    path: self.root.join(NOTES_DIR),
                    message: error.to_string(),
                });
                return;
            }
        };
        if self.notes.folders != folders {
            self.notes.folders = folders;
            changes.note_folders = true;
        }
        self.notes.notes.retain(|path, _| {
            let keep = listed.contains(path);
            if !keep {
                changes.notes.insert(path.clone());
            }
            keep
        });
        for path in listed {
            let file = self.note_file(&path);
            if self.disk.check(&file) != Seen::Changed {
                continue;
            }
            let text = match notes::read_page(&self.root, &path) {
                Ok(text) => text,
                Err(error) => {
                    self.replace_problems(
                        &file,
                        [super::super::Problem {
                            path: file.clone(),
                            message: error.to_string(),
                        }],
                    );
                    if self.notes.notes.remove(&path).is_some() {
                        changes.notes.insert(path);
                    }
                    continue;
                }
            };
            self.replace_problems(&file, []);
            if self.note(&path).is_none_or(|note| note.to_text() != text) {
                self.notes
                    .notes
                    .insert(path.clone(), Note::parse(&path, &text));
                changes.notes.insert(path);
            }
        }
        for path in self.notes.notes.keys() {
            files.remove(&path.to_project());
        }
        if self.notes.files != files {
            self.notes.files = files;
            changes.note_folders = true;
        }
        let dir = self.root.join(NOTES_DIR);
        self.problems
            .retain(|p| !p.path.starts_with(&dir) || p.path.exists());
    }
}
