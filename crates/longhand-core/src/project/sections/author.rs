//! Author overrides on binder items and prose files.

use crate::scene::DocumentMeta;
use crate::{Error, Project, Result, Slug};

impl Project {
    /// Author inherited by section `section_id`: nearest non-empty ancestor
    /// folder's `author`, then enclosing manuscript's `byline`, then
    /// `[export] byline`, then project `author`.
    pub fn inherited_author_for_section(&self, section_id: &Slug) -> String {
        for ancestor in self.structure.ancestors(section_id).into_iter().rev() {
            if let Some(author) = ancestor.author.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                return author.to_owned();
            }
        }
        self.default_author_for_book(self.manuscript_of(section_id).map(|s| &s.id))
    }

    /// Effective author for section `section_id`: its own non-empty `author`,
    /// else [`Self::inherited_author_for_section`].
    pub fn effective_author_for_section(&self, section_id: &Slug) -> String {
        if let Some(author) = self
            .structure
            .section(section_id)
            .and_then(|s| s.author.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return author.to_owned();
        }
        self.inherited_author_for_section(section_id)
    }

    /// A document with no author in its file inherits from its own
    /// section, then ancestor folders, then the manuscript, export and
    /// project defaults (docs/spec/project.md#project-019).
    pub fn inherited_author_for_document(&self, document_id: &Slug) -> String {
        if let Some(sec) = self.structure.section_of(document_id) {
            if sec.scenes.len() == 1 && sec.scenes.first() == Some(document_id) && sec.is_file(self.levels()) {
                if let Some(author) = sec.author.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    return author.to_owned();
                }
                return self.inherited_author_for_section(&sec.id);
            }
            return self.effective_author_for_section(&sec.id);
        }
        self.default_author_for_book(None)
    }

    /// Effective author for document `document_id`: `pending` (or saved) `author` if
    /// non-empty, else [`Self::inherited_author_for_document`].
    pub fn effective_author_for_document(&self, document_id: &Slug, pending: Option<&DocumentMeta>) -> String {
        let meta = pending.or_else(|| self.document(document_id).map(crate::scene::DocumentFile::meta));
        if let Some(author) = meta.and_then(|m| m.author.as_deref()).map(str::trim).filter(|s| !s.is_empty()) {
            return author.to_owned();
        }
        self.inherited_author_for_document(document_id)
    }

    fn default_author_for_book(&self, manuscript: Option<&Slug>) -> String {
        if let Some(byline) = manuscript
            .and_then(|id| self.book_settings(Some(id)))
            .and_then(|b| b.byline.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return byline.to_owned();
        }
        let export_byline = self.manifest.export.byline.trim();
        if !export_byline.is_empty() {
            return export_byline.to_owned();
        }
        self.manifest.author.trim().to_owned()
    }

    /// Set (or clear) the author override on section `id`.
    pub fn set_section_author(&mut self, id: &Slug, author: Option<String>) -> Result<()> {
        let mut next = self.structure.clone();
        let Some(section) = next.section_mut(id) else {
            return Err(Error::Invalid(format!("no section “{id}”")));
        };
        let normalized = author.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        if section.author == normalized {
            return Ok(());
        }
        section.author = normalized;
        self.apply_move(&self.structure.clone(), next)
    }
}
