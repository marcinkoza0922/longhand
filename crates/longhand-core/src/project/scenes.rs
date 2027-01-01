//! Document files, metadata and word counts. A document ID identifies the
//! prose file even when it has no placement in [`super::sections`].

use std::fs;
use std::path::PathBuf;

use super::{Problem, StoryTarget, check_file_unchanged, no_document, remove_file_if_exists};
use crate::fsutil::read_to_string;
use crate::structure::SectionRole;
use crate::scene::{SCENES_DIR, DocumentFile, DocumentMeta};
use crate::structure::Section;
use crate::structure::moves::no_section;
use crate::related::{Kind as RelatedKind, Relations};
use crate::{Error, Project, Result, Slug};

mod load;
pub(super) use load::parse_document;

impl Project {
    // ---- Documents ---------------------------------------------------------

    pub fn document_path(&self, id: &Slug) -> PathBuf {
        self.root.join(SCENES_DIR).join(format!("{id}.html"))
    }

    pub fn document(&self, id: &Slug) -> Option<&DocumentFile> {
        self.documents.get(id)
    }

    pub fn documents(&self) -> impl Iterator<Item = (&Slug, &DocumentFile)> {
        self.documents.iter()
    }

    /// The document's field type, including legacy leaf levels.
    pub fn document_level(&self, id: &Slug) -> Option<&crate::levels::Level> {
        let section = self.structure.section_of(id)?;
        let level = self.levels().field_type(&section.level)?;
        section.is_file(self.levels()).then_some(level)
    }

    /// The parent folder of a document. In legacy structures the folder
    /// can name the file directly, without a separate document section.
    pub fn document_parent(&self, id: &Slug) -> Option<&Section> {
        let section = self.structure.section_of(id)?;
        if section.is_file(self.levels()) {
            section.parent.as_ref().and_then(|pid| self.structure.section(pid))
        } else {
            Some(section)
        }
    }

    /// IDs of readable prose files with no binder placement.
    pub fn unplaced_documents(&self) -> Vec<&Slug> {
        let placed: std::collections::HashSet<_> = self.structure.documents().collect();
        self.documents.keys().filter(|id| !placed.contains(id)).collect()
    }

    /// Replace a document's prose and write it to disk.
    ///
    /// Fails with [`Error::ChangedOnDisk`] if the file was changed by someone
    /// else since Longhand read or wrote it; nothing is written then. Use
    /// [`Self::reload_document`] or [`Self::overwrite_document_prose`] to resolve it.
    pub fn save_document_prose(&mut self, id: &Slug, prose: &str) -> Result<()> {
        if self.document(id).is_some_and(|s| s.prose() == prose) {
            return Ok(());
        }
        let mut updated = self.document(id).ok_or_else(|| no_document(id))?.clone();
        updated.set_prose(prose);
        self.write_document_checked(id, updated, true)
    }

    /// Like [`Self::save_document_prose`], but writes even if the file changed
    /// on disk.
    ///
    /// Reattach annotations and issue passages to the new prose in memory,
    /// just as for an external edit. The app knows the exact ranges and calls
    /// [`Self::set_annotations`] and [`Self::save_passages`] right after.
    pub fn overwrite_document_prose(&mut self, id: &Slug, prose: &str) -> Result<()> {
        let mut updated = self.document(id).ok_or_else(|| no_document(id))?.clone();
        updated.set_prose(prose);
        self.write_document(id, updated)
    }

    /// Write a document's file with other prose, its metadata changed or not,
    /// and re-attach what is anchored to the prose
    /// ([`Self::overwrite_document_prose`]).
    pub(super) fn write_document(&mut self, id: &Slug, updated: DocumentFile) -> Result<()> {
        self.write_document_checked(id, updated, false)
    }

    fn write_document_checked(&mut self, id: &Slug, updated: DocumentFile, checked: bool) -> Result<()> {
        self.ensure_draft_format(updated.prose())?;
        let path = self.document_path(id);
        let styles = crate::draft::effective_styles(&self.manifest.styles);
        let text = updated.checked_text(&path, &styles)?;
        let document = self.documents.get_mut(id).ok_or_else(|| no_document(id))?;
        // Memory changes only once the file has: after a failed write, the
        // next save must see that the prose still isn't on disk.
        let disk = if checked {
            document.file_text()
        } else {
            // Even an explicit overwrite must preserve an incompatible external edit.
            let disk = read_to_string(&path)?;
            parse_document(id, &path, disk.clone(), &styles)?;
            std::borrow::Cow::Owned(disk)
        };
        crate::fsutil::write_checked(&path, Some(&disk), &text)?;
        let prose = updated.prose();
        if let Some(annotations) = self.annotations.get_mut(id) {
            annotations.reanchor(document.prose());
            annotations.attach(prose);
        }
        self.words.insert(id.clone(), crate::text::word_count(prose));
        *document = updated;
        self.replace_document_passages(id);
        self.update_document_mentions(id);
        Ok(())
    }

    /// Read a document from disk again, replacing what's in memory, and its
    /// annotations file, attached to the prose read. Lines of the
    /// annotations file that don't parse replace the file's old entries in
    /// [`Self::problems`].
    pub fn reload_document(&mut self, id: &Slug) -> Result<()> {
        let path = self.document_path(id);
        let text = read_to_string(&path)?;
        let (document, wrong_id) = parse_document(id, &path, text, &crate::draft::effective_styles(&self.manifest.styles))?;
        self.words.insert(id.clone(), crate::text::word_count(document.prose()));
        self.documents.insert(id.clone(), document);
        self.replace_document_passages(id);
        let notes = self.annotations_path(id);
        self.problems.retain(|p| p.path != notes && p.path != path);
        let mut problems: Vec<Problem> = wrong_id.into_iter().collect();
        self.load_document_annotations(id, &mut problems);
        self.problems.extend(problems);
        self.update_document_mentions(id);
        Ok(())
    }

    /// Fail if the document's file no longer holds what Longhand last read or
    /// wrote. Disappearance requires recovery (docs/spec/persistence.md#save-019).
    pub(super) fn check_unchanged_on_disk(&self, id: &Slug) -> Result<()> {
        let document = self.documents.get(id).ok_or_else(|| no_document(id))?;
        check_file_unchanged(&self.document_path(id), &document.file_text())
    }

    /// Rename the document in its file and in its own binder section.
    /// The document ID and filename stay fixed (docs/spec/project.md#project-007).
    pub fn rename_document(&mut self, id: &Slug, title: &str) -> Result<()> {
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("a scene needs a title".into()));
        }
        self.check_unchanged_on_disk(id)?;
        let path = self.document_path(id);
        let document = self.documents.get_mut(id).ok_or_else(|| no_document(id))?;
        let mut updated = document.clone();
        let mut meta = updated.meta().clone();
        meta.title = title.to_owned();
        updated.set_meta(meta)?;
        crate::fsutil::write_checked(&path, Some(&document.file_text()), &updated.checked_text(&path, &crate::draft::effective_styles(&self.manifest.styles))?)?;
        *document = updated;
        self.sync_leaf_title(id, title)?;
        Ok(())
    }

    fn sync_leaf_title(&mut self, document_id: &Slug, title: &str) -> Result<()> {
        let Some((ix, _)) = self.structure.position(document_id) else { return Ok(()) };
        let needs_sync = self.structure.sections.get(ix).is_some_and(|s| {
            s.is_file(self.levels()) && s.scenes.len() == 1 && s.title != title
        });
        if needs_sync {
            let mut next = self.structure.clone();
            if let Some(section) = next.sections.get_mut(ix) {
                section.title = title.to_owned();
            }
            self.set_structure(next)?;
        }
        Ok(())
    }

    /// Change the document ID and filename, keeping the section ID intact.
    /// Update the placement, annotations, reviews, related items, issue
    /// passages and story references, including `source_hashes`
    /// (`docs/design/file-formats/story-records.md`, "Ids", docs/spec/project.md#project-008).
    pub fn change_document_id(&mut self, id: &Slug, new_id: &Slug) -> Result<()> {
        if id == new_id {
            return Ok(());
        }
        let related = Relations::read(self.root())?;
        if self.document_id_taken(new_id) || related.reserved(RelatedKind::Scene, new_id) {
            return Err(Error::Invalid(format!("a scene with the id {new_id} already exists")));
        }
        if self.reviews_path(new_id).exists() {
            return Err(Error::Invalid(format!("scene reviews already exist for {new_id}")));
        }
        if self.annotations_path(new_id).exists() {
            return Err(Error::Invalid(format!(
                "{} already exists; move it away to use the id {new_id}",
                self.annotations_path(new_id).display()
            )));
        }
        self.check_unchanged_on_disk(id)?;
        self.check_annotations_unchanged_on_disk(id)?;
        let mut plan = self.plan_retarget(&StoryTarget::Scene(id.clone()), new_id);
        self.check_retarget(&plan)?;
        let old_path = self.document_path(id);
        let mut document = self.documents.get(id).ok_or_else(|| no_document(id))?.clone();
        // The document's own time may be relative to itself.
        let mut meta = plan.take_document(id).unwrap_or_else(|| document.meta().clone());
        meta.id = new_id.clone();
        document.set_meta(meta)?;
        let path = self.document_path(new_id);
        let text = document.checked_text(&path, &crate::draft::effective_styles(&self.manifest.styles))?;
        crate::fsutil::write_checked(&path, None, &text)?;
        self.documents.remove(id);
        self.documents.insert(new_id.clone(), document);
        if let Some(words) = self.words.remove(id) {
            self.words.insert(new_id.clone(), words);
        }
        if let Some(annotations) = self.annotations.remove(id) {
            self.annotations.insert(new_id.clone(), annotations);
        }
        if let Some(text) = self.annotation_files.remove(id) {
            self.annotation_files.insert(new_id.clone(), text);
        }
        self.mentions.remove_document(id);
        self.update_document_mentions(new_id);
        let placed = self.structure.position(id);
        if let Some(slot) = placed.and_then(|(c, s)| self.structure.sections.get_mut(c)?.scenes.get_mut(s)) {
            *slot = new_id.clone();
            self.save_structure()?;
        }
        let (old_notes, new_notes) = (self.annotations_path(id), self.annotations_path(new_id));
        if old_notes.exists() {
            fs::rename(&old_notes, &new_notes).map_err(|e| Error::io(&old_notes, e))?;
        }
        self.move_reviews(id, new_id)?;
        related.retarget(self.root(), RelatedKind::Scene, id, new_id)?;
        fs::remove_file(&old_path).map_err(|e| Error::io(&old_path, e))?;
        self.apply_retarget(plan).map(|_| ())
    }

    /// Even an unreadable file or an orphaned placement, annotation file
    /// or issue passage reserves the ID. Reuse could attach old feedback
    /// to an unrelated document.
    fn document_id_taken(&self, id: &Slug) -> bool {
        self.documents.contains_key(id) || self.document_path(id).exists() || self.structure.position(id).is_some()
            || self.annotations_path(id).exists() || !self.issues_in(id).is_empty()
    }

    /// Resolve the destination section and child level. Folders default
    /// to `document` unless a legacy leaf level applies. `None` means
    /// the section holds a file directly.
    pub(super) fn document_destination(&self, id: &Slug) -> Result<(&Section, Option<Slug>)> {
        let section = self.structure.section(id).ok_or_else(|| no_section(id))?;
        if let Some(leaf) = self.levels().leaf_child(Some(&section.level)) {
            return Ok((section, Some(leaf.id.clone())));
        }
        if section.is_file(self.levels()) {
            return Ok((section, None));
        }
        Ok((section, Some(Slug::new("document").expect("valid slug"))))
    }

    /// Create a new leaf-level text file (both its `DocumentFile` and its leaf
    /// `Section` in `structure.toml`) inside `parent` (`None` = top-level) at
    /// child position `index` (`None` = end). Returns the document ID.
    pub fn create_leaf_item(
        &mut self,
        level: &Slug,
        title: &str,
        parent: Option<&Slug>,
        index: Option<usize>,
        prose: &str,
        fill: impl FnOnce(&mut DocumentMeta),
    ) -> Result<Slug> {
        if !self.levels().is_leaf(level) {
            return Err(Error::Invalid(format!("level {level} is a folder, not a text file")));
        }
        let parent_level = match parent {
            Some(pid) => Some(&self.structure.section(pid).ok_or_else(|| no_section(pid))?.level),
            None => None,
        };
        if !self.levels().allows(parent_level, level) {
            let name = self.levels().get(level).map_or_else(|| level.to_string(), |l| l.lower());
            return Err(Error::Invalid(format!("a {name} cannot be placed here")));
        }
        let pov = parent.and_then(|p| self.initial_pov(p, None));
        let id = self.create_unplaced_document(title, prose, |meta| {
            meta.pov = pov;
            fill(meta);
        })?;
        let mut next = self.structure.clone();
        next.insert_leaf_section(level, title, parent, index, id.clone());
        self.set_structure(next)?;
        Ok(id)
    }

    /// Append an empty document to a section, respecting legacy placement.
    pub fn append_document(&mut self, section_id: &Slug, title: &str) -> Result<Slug> {
        let (_, leaf) = self.document_destination(section_id)?;
        let len = if leaf.is_some() {
            self.structure.direct_children(Some(section_id)).len()
        } else {
            self.structure.section(section_id).map_or(0, |s| s.scenes.len())
        };
        self.insert_document_at(section_id, len, title)
    }

    /// Create an empty document at `index` in the destination section.
    pub fn insert_document_at(&mut self, section_id: &Slug, index: usize, title: &str) -> Result<Slug> {
        self.insert_document_with(section_id, index, title, "", |_| {})
    }

    /// Import a document at `index`, writing the prose and metadata
    /// together. As in [`Self::insert_document_at`], the title determines
    /// the document ID even when `fill` supplies a different one.
    pub fn insert_document_with(
        &mut self,
        section_id: &Slug,
        index: usize,
        title: &str,
        prose: &str,
        fill: impl FnOnce(&mut DocumentMeta),
    ) -> Result<Slug> {
        if self.structure.has_roles() {
            return self.create_document(SectionRole::Scene, title, Some(section_id), Some(index), prose, fill);
        }
        let leaf = self.document_destination(section_id)?.1;
        if let Some(leaf_level) = leaf {
            if leaf_level.as_str() == "document" || self.levels().get(&leaf_level).is_none() {
                return self.new_document(title, Some(section_id), Some(index), None, prose, fill);
            }
            return self.create_leaf_item(&leaf_level, title, Some(section_id), Some(index), prose, fill);
        }
        let pov = self.initial_pov(section_id, None);
        let id = self.create_unplaced_document(title, prose, |meta| { meta.pov = pov; fill(meta); })?;
        let document_ids = &mut self.structure.section_mut(section_id).expect("checked").scenes;
        document_ids.insert(index.min(document_ids.len()), id.clone());
        self.save_structure()?;
        Ok(id)
    }

    /// Create a document that is in no section, as [`Self::insert_document_with`].
    pub(super) fn create_unplaced_document(
        &mut self,
        title: &str,
        prose: &str,
        fill: impl FnOnce(&mut DocumentMeta),
    ) -> Result<Slug> {
        let base = Slug::from_title(title).unwrap_or_else(|| Slug::new("scene").expect("valid"));
        // A stray annotations file would otherwise be taken for the new document's.
        let related = Relations::read(self.root())?;
        let id = Slug::unique(base, |s| {
            related.reserved(RelatedKind::Scene, s) || self.document_id_taken(s) || self.annotations_path(s).exists() || self.reviews_path(s).exists()
        });
        let mut meta = DocumentMeta::new(id.clone(), title);
        fill(&mut meta);
        meta.id = id.clone();
        if meta.template.is_some() { self.ensure_format(crate::manifest::TEMPLATE_FORMAT)?; }
        let document = DocumentFile::new(meta, prose)?;
        self.ensure_draft_format(prose)?;
        let path = self.document_path(&id);
        let text = document.checked_text(&path, &crate::draft::effective_styles(&self.manifest.styles))?;
        crate::fsutil::write_checked(&path, None, &text)?;
        self.documents.insert(id.clone(), document);
        self.words.insert(id.clone(), crate::text::word_count(prose));
        self.update_document_mentions(&id);
        Ok(id)
    }

    /// Delete the document's prose file, annotations and placement.
    /// Issue passages in its prose become orphaned.
    ///
    /// The files are gone from the folder but not from history: callers
    /// commit a snapshot first, so the document can be restored.
    pub fn delete_document(&mut self, id: &Slug) -> Result<()> {
        let path = self.document_path(id);
        let mut next = self.structure.clone();
        if next.unplace_with_levels(id, self.levels()) {
            if let Some(item) = self.structure.section_of(id).filter(|s| s.is_file(self.levels()))
                && self.book_settings(Some(&item.id)).is_some()
            {
                self.move_book_settings(&item.id.clone(), None, &next)?;
            } else {
                self.set_structure(next)?;
            }
        }
        self.documents.remove(id);
        self.words.remove(id);
        self.mentions.remove_document(id);
        self.annotations.remove(id);
        self.annotation_files.remove(id);
        self.replace_document_passages(id);
        remove_file_if_exists(&self.annotations_path(id))?;
        remove_file_if_exists(&path)
    }

    // ---- Document metadata -------------------------------------------------

    /// Replace a document's metadata (title, pov, status, synopsis, goal…)
    /// and write it, keeping the prose as last saved. `meta.id` must not
    /// change. Fails with [`Error::ChangedOnDisk`] like
    /// [`Self::save_document_prose`].
    pub fn set_document_meta(&mut self, meta: DocumentMeta) -> Result<()> {
        let id = meta.id.clone();
        let document = self.documents.get(&id).ok_or_else(|| no_document(&id))?;
        if document.meta() == &meta {
            return Ok(());
        }
        if meta.title.trim().is_empty() {
            return Err(Error::Invalid("a scene needs a title".into()));
        }
        self.check_unchanged_on_disk(&id)?;
        if meta.template.is_some() { self.ensure_format(crate::manifest::TEMPLATE_FORMAT)?; }
        let path = self.document_path(&id);
        let document = self.documents.get_mut(&id).expect("checked");
        let title = meta.title.clone();
        let mut updated = document.clone();
        updated.set_meta(meta)?;
        crate::fsutil::write_checked(&path, Some(&document.file_text()), &updated.checked_text(&path, &crate::draft::effective_styles(&self.manifest.styles))?)?;
        *document = updated;
        self.sync_leaf_title(&id, &title)?;
        Ok(())
    }

    // ---- Statistics -----------------------------------------------------

    /// Words in one document, as last loaded or saved.
    pub fn document_word_count(&self, id: &Slug) -> usize {
        self.words.get(id).copied().unwrap_or(0)
    }

    /// Words in all included (non-excluded) placed documents.
    pub fn manuscript_word_count(&self) -> usize {
        self.structure.included_documents().into_iter().map(|s| self.document_word_count(s)).sum()
    }
}
