//! A single edit of the binder settings and the matching document title.

use crate::structure::{CollationHint, Opening, SectionRole, Structure, moves::no_section};
use crate::{Error, Project, Result, Slug};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSettings {
    /// The binder item's section ID.
    pub id: Slug,
    /// The prose file's document ID when the item represents one document.
    pub document: Option<Slug>,
    pub title: String,
    pub hint: Option<CollationHint>,
    pub auto_hint: Option<CollationHint>,
    pub opening: Opening,
    pub show_in_contents: bool,
    pub excluded: bool,
    role: Option<SectionRole>,
}

impl Project {
    /// Only a document with its own section can edit binder settings.
    /// A file in a shared legacy section would change its siblings too.
    pub fn document_settings(&self, scene: &Slug) -> Option<ItemSettings> {
        let section = self.structure.section_of(scene)?;
        if !section.is_file(self.levels()) || section.scenes.len() != 1 {
            return None;
        }
        self.item_settings(&section.id)
    }

    pub fn item_settings(&self, id: &Slug) -> Option<ItemSettings> {
        let section = self.structure.section(id)?;
        let document = match section.scenes.as_slice() {
            [scene] if section.is_file(self.levels()) => Some(scene.clone()),
            _ => None,
        };
        let title = match &document {
            Some(scene) => self.document(scene)?.meta().title.clone(),
            None => section.title.clone(),
        };
        Some(ItemSettings {
            id: id.clone(),
            document,
            title,
            hint: section.hint,
            auto_hint: section.hint.is_none().then(|| section.effective_hint(self.levels())).flatten(),
            opening: section.opening,
            show_in_contents: section.show_in_contents,
            excluded: section.excluded,
            role: section.role,
        })
    }

    pub fn set_item_settings(&mut self, before: &ItemSettings, after: &ItemSettings) -> Result<()> {
        if before.id != after.id
            || before.document != after.document
            || self.item_settings(&before.id).as_ref() != Some(before)
        {
            return Err(Error::Invalid("This item changed. Reopen its settings and try again.".into()));
        }
        let title = after.title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("Give the folder a title.".into()));
        }
        if before == after {
            return Ok(());
        }
        let mut next = self.structure.clone();
        let section = next.section_mut(&before.id).ok_or_else(|| no_section(&before.id))?;
        if title != before.title {
            section.title = title.to_owned();
        }
        if before.hint != after.hint {
            section.hint = after.hint;
            section.role = None;
        }
        section.opening = after.opening;
        section.show_in_contents = after.show_in_contents;
        section.excluded = after.excluded;
        if let Some(id) = &before.document
            && title != before.title
        {
            return self.rename_with_settings(id, title, next);
        }
        self.write_item_settings(next)
    }

    fn write_item_settings(&mut self, next: Structure) -> Result<()> {
        if next.has_format_17() && self.manifest.format < crate::manifest::SECTION_FORMAT {
            let (text, _) = self.read_current_manifest()?;
            return self.write_structure_and_manifest(&next, &text, &text);
        }
        self.apply_move(&self.structure.clone(), next)
    }

    fn rename_with_settings(&mut self, id: &Slug, title: &str, next: Structure) -> Result<()> {
        let path = self.document_path(id);
        let scene = self.document(id).ok_or_else(|| super::no_document(id))?;
        let original = scene.file_text().into_owned();
        let mut updated = scene.clone();
        let mut meta = updated.meta().clone();
        meta.title = title.to_owned();
        updated.set_meta(meta)?;
        let text = updated.checked_text(&path, &crate::draft::effective_styles(&self.manifest.styles))?;
        // docs/spec/workspace.md#ui-005 — roll back only our own write if
        // the structure or format upgrade fails, preserving external edits.
        crate::fsutil::write_checked(&path, Some(&original), &text)?;
        if let Err(error) = self.write_item_settings(next) {
            crate::fsutil::write_checked(&path, Some(&text), &original)?;
            return Err(error);
        }
        self.documents.insert(id.clone(), updated);
        Ok(())
    }
}
