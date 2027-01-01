//! Checked storage for Codex feedback, including detached sidecars.

use crate::annotation::DocumentAnnotations;
use crate::fsutil::{read_optional, write_checked};
use crate::review::{Document, ENTRY_ANNOTATIONS_DIR};
use crate::{Error, Problem, Project, Result, Slug};
use std::path::PathBuf;

mod operations;
mod query;
pub(super) mod rename;
mod targets;

#[derive(Debug, PartialEq)]
pub(super) struct Sidecar {
    notes: DocumentAnnotations,
    text: String,
}

impl Project {
    pub fn save_proofreading(&mut self, document: &Document, decisions: Vec<crate::annotation::Ignored>) -> Result<()> {
        let mut notes = self.checked_notes(document)?;
        if let Document::Entry(id) = document {
            self.check_entry_source(id)?;
        }
        notes.replace_ignored(decisions);
        self.write_notes(document, notes)
    }

    pub fn entry_feedback_path(&self, id: &Slug) -> PathBuf {
        self.root.join(ENTRY_ANNOTATIONS_DIR).join(format!("{id}.jsonl"))
    }

    pub fn entry_annotations(&self, id: &Slug) -> Option<&DocumentAnnotations> {
        self.entry_feedback.get(id).map(|file| &file.notes)
    }

    pub(super) fn load_entry_feedback(&mut self, problems: &mut Vec<Problem>) {
        for (id, path) in super::files_with_extension(&self.root.join(ENTRY_ANNOTATIONS_DIR), "jsonl", problems) {
            match self.read_sidecar(&id, problems) {
                Ok(file) => {
                    self.entry_feedback.insert(id, file);
                }
                Err(e) => problems.push(Problem { path, message: e.to_string() }),
            }
        }
    }

    pub(super) fn read_sidecar(&self, id: &Slug, problems: &mut Vec<Problem>) -> Result<Sidecar> {
        let path = self.entry_feedback_path(id);
        let text = read_optional(self.root(), &format!("{ENTRY_ANNOTATIONS_DIR}/{id}.jsonl"))?
            .ok_or_else(|| Error::ChangedOnDisk(path.clone()))?;
        let (mut notes, errors) = DocumentAnnotations::parse_entry(&text);
        problems.extend(
            errors
                .into_iter()
                .map(|bad| Problem { path: path.clone(), message: format!("line {}: {}", bad.line, bad.message) }),
        );
        self.attach_sidecar(id, &mut notes);
        Ok(Sidecar { notes, text })
    }

    fn attach_sidecar(&self, id: &Slug, notes: &mut DocumentAnnotations) {
        notes.attach_entry(|slot| self.slot_text(id, slot).ok());
    }

    pub(super) fn reattach_entry(&mut self, id: &Slug) {
        if let Some(mut file) = self.entry_feedback.remove(id) {
            self.attach_sidecar(id, &mut file.notes);
            self.entry_feedback.insert(id.clone(), file);
        }
    }

    pub(super) fn clean_entry_decisions(&mut self, id: &Slug) -> Result<()> {
        let Some(file) = self.entry_feedback.get(id) else { return Ok(()) };
        let old = DocumentAnnotations::parse_entry(&file.text).0;
        if old.ignored() == file.notes.ignored() { return Ok(()); }
        self.save_proofreading(&Document::Entry(id.clone()), file.notes.ignored().to_vec())
    }

    fn checked_notes(&self, document: &Document) -> Result<DocumentAnnotations> {
        match document {
            Document::Scene(id) => {
                if self.document(id).is_some() {
                    self.check_review_target(id)?;
                } else if read_optional(self.root(), &format!("annotations/{id}.jsonl"))?.as_ref()
                    != self.annotation_files.get(id)
                {
                    return Err(Error::ChangedOnDisk(self.annotations_path(id)));
                }
                Ok(self.annotations(id))
            }
            Document::Entry(id) => {
                let path = self.entry_feedback_path(id);
                let current = read_optional(self.root(), &format!("{ENTRY_ANNOTATIONS_DIR}/{id}.jsonl"))?;
                if current.as_ref() != self.entry_feedback.get(id).map(|file| &file.text)
                    || self.problems.iter().any(|p| p.path == path)
                {
                    return Err(Error::ChangedOnDisk(path));
                }
                let mut notes = self.entry_annotations(id).cloned().unwrap_or_default();
                self.attach_sidecar(id, &mut notes);
                Ok(notes)
            }
        }
    }

    /// A concurrent append can be combined if the thread itself is still open.
    fn notes_for_reply(&mut self, document: &Document, id: &str) -> Result<DocumentAnnotations> {
        let Document::Entry(entry) = document else { return self.checked_notes(document) };
        let Some(previous) = self.entry_feedback.get(entry) else { return self.checked_notes(document) };
        let mut errors = Vec::new();
        let latest = self.read_sidecar(entry, &mut errors)?;
        if !errors.is_empty()
            || latest.notes.get(id) != previous.notes.get(id)
            || previous.notes.iter().any(|(item, _)| latest.notes.get(&item.id) != Some(item))
        {
            return Err(Error::ChangedOnDisk(self.entry_feedback_path(entry)));
        }
        self.entry_feedback.insert(entry.clone(), latest);
        self.checked_notes(document)
    }

    fn write_notes(&mut self, document: &Document, mut notes: DocumentAnnotations) -> Result<()> {
        match document {
            Document::Scene(id) if self.document(id).is_none() => {
                self.ensure_review_format()?;
                let path = self.annotations_path(id);
                let text = notes.to_jsonl("");
                write_checked(&path, self.annotation_files.get(id).map(String::as_str), &text)?;
                self.annotations.insert(id.clone(), notes);
                self.annotation_files.insert(id.clone(), text);
                Ok(())
            }
            Document::Scene(id) => self.set_annotations(id, notes),
            Document::Entry(id) => {
                self.ensure_review_format()?;
                let path = self.entry_feedback_path(id);
                let before = self.entry_feedback.get(id).map(|file| file.text.as_str());
                let text = notes.entry_jsonl();
                if !DocumentAnnotations::parse_entry(&text).1.is_empty() {
                    return Err(Error::Invalid("Invalid entry feedback.".into()));
                }
                if text.is_empty() {
                    super::remove_file_if_exists(&path)?;
                    self.entry_feedback.remove(id);
                    return Ok(());
                }
                write_checked(&path, before, &text)?;
                self.attach_sidecar(id, &mut notes);
                self.entry_feedback.insert(id.clone(), Sidecar { notes, text });
                Ok(())
            }
        }
    }
}
