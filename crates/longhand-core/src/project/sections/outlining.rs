//! Binder synopses, title suggestions and checks for blank documents and folders.

use crate::structure::Section;
use crate::structure::moves::no_section;
use crate::structure::naming;
use crate::{Project, Result, Slug};

impl Project {
    /// Update the section synopsis and, for a single document, its file metadata.
    pub fn set_section_synopsis(&mut self, id: &Slug, synopsis: &str) -> Result<()> {
        let synopsis = synopsis.trim().to_owned();
        let mut structure = self.structure.clone();
        let leaf_scene = {
            let section = structure.section_mut(id).ok_or_else(|| no_section(id))?;
            if section.synopsis == synopsis {
                return Ok(());
            }
            section.synopsis.clone_from(&synopsis);
            (section.is_file(self.levels()) && section.scenes.len() == 1)
                .then(|| section.scenes.first().cloned())
                .flatten()
        };
        self.set_structure(structure)?;
        if let Some(document_id) = leaf_scene
            && let Some(scene) = self.document(&document_id)
            && scene.meta().synopsis != synopsis
        {
            let mut meta = scene.meta().clone();
            meta.synopsis = synopsis;
            self.set_document_meta(meta)?;
        }
        Ok(())
    }

    fn item_title<'a>(&'a self, sec: &'a Section, is_leaf: bool) -> &'a str {
        if is_leaf {
            sec.scenes
                .first()
                .and_then(|sid| self.document(sid))
                .map_or(sec.title.as_str(), |s| s.meta().title.as_str())
        } else {
            sec.title.as_str()
        }
    }

    /// Suggest a title for a new section or leaf item of `level`, following
    /// any detected numbering pattern among siblings (or same-level items in
    /// the manuscript when the parent has none yet).
    pub fn suggest_next_title(&self, level: &Slug, parent: Option<&Slug>, default_roman: bool) -> String {
        let Some(level_def) = self.levels().field_type(level) else { return String::new() };
        let is_leaf = self.levels().is_leaf(level) || level.as_str() == "scene";
        let number_by_default = !is_leaf || level_def.in_book && level.as_str() != "scene";
        let book = parent.and_then(|p| self.manuscript_of(p)).filter(|b| &b.level != level);
        let slice = book
            .and_then(|b| self.structure.subtree(&b.id))
            .and_then(|range| self.structure.sections.get(range))
            .unwrap_or(&self.structure.sections);
        let all_of_level: Vec<&str> = slice.iter().filter(|s| &s.level == level).map(|s| self.item_title(s, is_leaf)).collect();
        let mut titles: Vec<&str> = self
            .structure
            .direct_children(parent)
            .into_iter()
            .filter_map(|ix| self.structure.sections.get(ix))
            .filter(|s| &s.level == level)
            .map(|s| self.item_title(s, is_leaf))
            .collect();
        if titles.is_empty() && !is_leaf {
            titles.clone_from(&all_of_level);
        }
        let fallback_number = if is_leaf { titles.len() + 1 } else { all_of_level.len() + 1 };
        naming::suggest_next_title_with_count(&titles, fallback_number, &level_def.name, default_roman, number_by_default)
    }

    /// Whether the document is blank enough to delete without confirmation,
    /// including pending changes to prose and details.
    pub fn is_blank_document(
        &self,
        id: &Slug,
        pending: Option<&crate::scene::DocumentMeta>,
        live_prose: Option<&str>,
    ) -> bool {
        let Some(scene) = self.document(id) else { return false };
        if self.check_unchanged_on_disk(id).is_err() {
            return false;
        }
        let meta = pending.unwrap_or_else(|| scene.meta());
        let prose = live_prose.unwrap_or_else(|| scene.prose());
        if !prose.trim().is_empty()
            || !meta.synopsis.trim().is_empty()
            || meta.pov.is_some()
            || meta.time.is_some()
            || meta.goal_words.is_some()
            || meta.location.is_some()
            || meta.author.is_some()
            || !meta.threads.is_empty()
            || meta.status != crate::scene::DocumentStatus::default()
            || !self.annotations(id).is_empty()
        {
            return false;
        }
        let level_name = self.document_level(id).map_or("Scene", |l| l.name.as_str());
        let inherited = self.document_parent(id).is_some_and(|p| p.title == meta.title);
        inherited || naming::is_default_title(&meta.title, level_name)
    }

    /// Whether container section `id` is completely empty and untouched, so it
    /// can be deleted without a confirmation dialog.
    pub fn is_blank_section(&self, id: &Slug) -> bool {
        let Some(section) = self.structure.section(id) else { return false };
        if !section.scenes.is_empty()
            || !self.structure.direct_children(Some(id)).is_empty()
            || !section.synopsis.trim().is_empty()
            || section.author.is_some()
            || self.book_settings(Some(id)).is_some()
        {
            return false;
        }
        naming::is_default_title(&section.title, &self.level_name(section))
    }
}
