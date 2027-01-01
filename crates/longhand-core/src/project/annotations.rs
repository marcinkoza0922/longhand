//! Each document's annotations (`annotations/<scene>.jsonl`): loading them,
//! attaching them to the prose, and saving them, merging changes made on
//! disk by someone else.

use std::fs;
use std::path::PathBuf;

use super::{Problem, check_file_unchanged, files_with_extension, no_document, read_if_exists, remove_file_if_exists};
use crate::annotation::{ANNOTATIONS_DIR, DocumentAnnotations};
use crate::fsutil::write_checked;
use crate::{Project, Result, Slug};

impl Project {
    /// A preview must not recreate a missing document or overwrite unseen
    /// annotation changes (including another import of the same return).
    pub fn check_review_target(&self, id: &Slug) -> Result<()> {
        let scene = self.document_path(id);
        if !scene.is_file() {
            return Err(crate::Error::ChangedOnDisk(scene));
        }
        self.check_unchanged_on_disk(id)?;
        let path = self.annotations_path(id);
        if self.problems.iter().any(|p| p.path == path) || read_if_exists(&path)?.as_deref().unwrap_or_default()
            != self.annotation_files.get(id).map_or("", String::as_str)
        {
            return Err(crate::Error::ChangedOnDisk(path));
        }
        Ok(())
    }

    pub fn annotations_path(&self, scene: &Slug) -> PathBuf {
        self.root.join(ANNOTATIONS_DIR).join(format!("{scene}.jsonl"))
    }

    /// A document's annotations, attached to its prose as last loaded or saved.
    pub fn annotations(&self, scene: &Slug) -> DocumentAnnotations {
        self.saved_annotations(scene).clone()
    }

    /// Borrow the saved annotations for display without copying the anchors and bodies.
    pub fn saved_annotations(&self, scene: &Slug) -> &DocumentAnnotations {
        static EMPTY: std::sync::LazyLock<DocumentAnnotations> = std::sync::LazyLock::new(DocumentAnnotations::default);
        self.annotations.get(scene).unwrap_or(&EMPTY)
    }

    /// Whether `other` equals the document's annotations as last loaded or saved,
    /// without cloning.
    pub fn annotations_match(&self, scene: &Slug, other: &DocumentAnnotations) -> bool {
        self.saved_annotations(scene) == other
    }

    /// Replace a document's annotations and write them. Their ranges must
    /// refer to the document's prose as last saved (save the prose first). The
    /// file is written only if its content changes; the anchors are
    /// rewritten from the prose, in memory too.
    ///
    /// If someone else changed the file since Longhand last read or wrote
    /// it (an agent, through the MCP server), their version is merged in
    /// first ([`DocumentAnnotations::merge`]: base is what was last read), so
    /// nothing they wrote is lost; [`Self::annotations`] then returns the
    /// merged set, which callers holding their own copy (the editor) should
    /// take in. When the merge adds nothing of ours to their file, it is
    /// left as they wrote it.
    ///
    /// An empty set removes the file. A file that can't be read as text is
    /// never overwritten: that fails instead.
    pub fn set_annotations(&mut self, scene: &Slug, mut annotations: DocumentAnnotations) -> Result<()> {
        if annotations.iter().any(|(a, _)| a.expected.is_some() || a.issue.is_some() || a.decided_at.is_some()) {
            self.ensure_review_format()?;
        }
        let prose = self.documents.get(scene).ok_or_else(|| no_document(scene))?.prose();
        annotations.check_ignored(&crate::review::TextSlot::Notes, prose);
        let path = self.annotations_path(scene);
        let on_disk = crate::fsutil::read_optional(self.root(), &format!("annotations/{scene}.jsonl"))?;
        let last_read = self.annotation_files.get(scene).map_or("", String::as_str);
        let mut theirs_text = None;
        if on_disk.is_none() && !last_read.is_empty() {
            return Err(crate::Error::ChangedOnDisk(path));
        }
        if let Some(disk) = on_disk.as_deref().filter(|disk| *disk != last_read) {
            let attached = |text: &str| {
                let mut set = DocumentAnnotations::parse(text).0;
                set.attach(prose);
                set
            };
            if !DocumentAnnotations::parse(disk).1.is_empty() {
                return Err(crate::Error::ChangedOnDisk(path));
            }
            let theirs = attached(disk);
            let base = attached(last_read);
            // A competing edit first seen during save must stop the write
            // before the editor's merge policy can pick a winner
            // (`docs/spec/persistence.md#save-015`).
            if annotations.conflicts(&base, &theirs) {
                return Err(crate::Error::ChangedOnDisk(path));
            }
            annotations.merge(&base, &theirs, prose);
            if annotations.to_jsonl(prose) == theirs.to_jsonl(prose) {
                theirs_text = Some(disk.to_owned());
            }
        }
        if let Some(text) = theirs_text {
            // Nothing of ours to add: keep their file as it is.
            if annotations.is_empty() {
                self.annotations.remove(scene);
            } else {
                self.annotations.insert(scene.clone(), annotations);
            }
            self.annotation_files.insert(scene.clone(), text);
        } else if annotations.is_empty() {
            remove_file_if_exists(&path)?;
            self.annotations.remove(scene);
            self.annotation_files.remove(scene);
        } else {
            annotations.reanchor(prose);
            let text = annotations.to_jsonl(prose);
            if on_disk.as_deref() != Some(text.as_str()) {
                write_checked(&path, on_disk.as_deref(), &text)?;
            }
            self.annotations.insert(scene.clone(), annotations);
            self.annotation_files.insert(scene.clone(), text);
        }
        self.update_document_mentions(scene);
        Ok(())
    }

    /// Fail if a document's annotations file no longer holds what Longhand
    /// last read or wrote. Absent annotation files are normal for untouched documents.
    pub(super) fn check_annotations_unchanged_on_disk(&self, scene: &Slug) -> Result<()> {
        let expected = self.annotation_files.get(scene).map_or("", String::as_str);
        let path = self.annotations_path(scene);
        if expected.is_empty() && !path.try_exists().map_err(|e| crate::Error::io(&path, e))? {
            return Ok(());
        }
        check_file_unchanged(&path, expected)
    }

    /// Load every document's annotations file and attach it to the prose. A
    /// file for a document that doesn't exist is reported, and left alone.
    pub(super) fn load_annotations(&mut self, problems: &mut Vec<Problem>) {
        let loaded = super::map_batch(self.documents.keys().cloned().collect(), |id| {
            let mut issues = Vec::new();
            let file = self.read_document_annotations(&id, &mut issues);
            (id, file, issues)
        });
        for (id, file, issues) in loaded {
            problems.extend(issues);
            if let Some((annotations, text)) = file {
                self.annotations.insert(id.clone(), annotations);
                self.annotation_files.insert(id, text);
            }
        }
        for (id, path) in files_with_extension(&self.root.join(ANNOTATIONS_DIR), "jsonl", problems) {
            if !self.documents.contains_key(&id) {
                if let Some((annotations, text)) = self.read_document_annotations(&id, problems) {
                    self.annotations.insert(id.clone(), annotations);
                    self.annotation_files.insert(id.clone(), text);
                }
                problems.push(Problem {
                    path,
                    message: format!("annotations for missing scene {id}"),
                });
            }
        }
    }

    /// Read one document's annotations file (if any) and attach it to the
    /// document's prose in memory, replacing what was loaded before. Lines
    /// that don't parse are reported, and kept.
    pub(super) fn load_document_annotations(&mut self, id: &Slug, problems: &mut Vec<Problem>) {
        self.annotations.remove(id);
        self.annotation_files.remove(id);
        if let Some((annotations, text)) = self.read_document_annotations(id, problems) {
            self.annotations.insert(id.clone(), annotations);
            self.annotation_files.insert(id.clone(), text);
        }
    }

    fn read_document_annotations(&self, id: &Slug, problems: &mut Vec<Problem>) -> Option<(DocumentAnnotations, String)> {
        let scene = self.documents.get(id);
        let path = self.annotations_path(id);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => {
                problems.push(Problem { path, message: format!("can't read annotations: {e}") });
                return None;
            }
        };
        let (mut annotations, bad) = DocumentAnnotations::parse(&text);
        for b in bad {
            problems.push(Problem { path: path.clone(), message: format!("line {}: {}", b.line, b.message) });
        }
        if let Some(scene) = scene {
            annotations.attach(scene.prose());
        }
        (!annotations.is_empty()).then_some((annotations, text))
    }
}
