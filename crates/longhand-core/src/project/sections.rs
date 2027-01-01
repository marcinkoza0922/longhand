//! Binder order, chapter positions and word counts. Section edits affect
//! placement. A document rename also updates the title in its prose file.

use std::collections::BTreeMap;

use super::{MANIFEST_FILE, Problem, check_file_unchanged, write_toml};
use crate::fields::FieldKind;
use crate::levels::Levels;
use crate::manifest::DRAFT_FORMAT;
use crate::scene::DocumentFile;
use crate::structure::moves::no_section;
use crate::structure::schema::{LevelChange, Reshaped};
use crate::structure::{STRUCTURE_FILE, Section, Structure};
use crate::{Error, Project, Result, Slug};

mod author;
mod levels;
mod outlining;
use levels::with_levels;

/// Only a legacy conversion (docs/spec/project.md#project-012) refreshes
/// titles from prose files. It covers existing documents as well as new ones.
pub(super) fn normalize_structure(structure: &mut Structure, levels: &Levels, documents: &BTreeMap<Slug, DocumentFile>) {
    if !structure.normalize_legacy(levels) {
        return;
    }
    for section in &mut structure.sections {
        if let [document_id] = section.scenes.as_slice()
            && section.is_file(levels)
            && let Some(document) = documents.get(document_id)
        {
            section.title.clone_from(&document.meta().title);
        }
    }
}

/// A document's position within a manuscript chapter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChapterPlace<'a> {
    pub section: &'a Section,
    /// The section's number from 1 within the containing manuscript.
    pub number: usize,
    /// One-based position of the prose file in the chapter.
    pub scene: usize,
}

impl Project {
    /// Legacy level definitions, including leaf levels.
    pub fn levels(&self) -> &Levels {
        &self.manifest.manuscript.levels
    }

    /// Chapter documents and folders, including those from older level definitions.
    pub fn chapters(&self) -> impl Iterator<Item = &Section> {
        self.structure.chapters(self.levels())
    }

    pub fn chapter_place(&self, scene: &Slug) -> Option<ChapterPlace<'_>> {
        let levels = self.levels();
        let is_chapter = |s: &Section| s.is_chapter(levels);
        let mut chapter_num = 0usize;
        let mut active: Option<(&Section, usize, usize)> = None;
        let mut stack: [&Slug; 16] = [scene; 16];
        let mut depth = 0usize;
        for section in &self.structure.sections {
            if section.is_manuscript(levels) {
                chapter_num = 0;
            }
            if active.is_some() {
                let pos = section
                    .parent
                    .as_ref()
                    .and_then(|p| stack.get(..depth).and_then(|s| s.iter().rposition(|&a| a == p)));
                match pos {
                    Some(pos) if pos + 1 < stack.len() => {
                        depth = pos + 1;
                        if let Some(slot) = stack.get_mut(depth) {
                            *slot = &section.id;
                            depth += 1;
                        }
                    }
                    Some(_) => {
                        return self.chapters().find_map(|section| {
                            let at = self.structure.documents_in(&section.id).position(|s| s == scene)?;
                            Some(ChapterPlace { section, number: self.chapter_number(section), scene: at + 1 })
                        });
                    }
                    None => {
                        active = None;
                        depth = 0;
                    }
                }
            }
            if active.is_none() && is_chapter(section) {
                chapter_num += 1;
                active = Some((section, chapter_num, 0));
                if let Some(slot) = stack.get_mut(0) {
                    *slot = &section.id;
                    depth = 1;
                }
            }
            if let Some((chap, num, count)) = &mut active {
                for s in &section.scenes {
                    *count += 1;
                    if s == scene {
                        return Some(ChapterPlace { section: chap, number: *num, scene: *count });
                    }
                }
            }
        }
        None
    }

    /// Map document IDs to [`ChapterPlace`] for documents within chapters.
    pub fn chapter_places(&self) -> std::collections::HashMap<&Slug, ChapterPlace<'_>> {
        let mut out = std::collections::HashMap::with_capacity(self.documents.len());
        let mut number = 0;
        for section in &self.structure.sections {
            if section.is_manuscript(self.levels()) {
                number = 0;
            }
            if !section.is_chapter(self.levels()) {
                continue;
            }
            number += 1;
            for (at, scene) in self.structure.documents_in(&section.id).enumerate() {
                out.entry(scene).or_insert(ChapterPlace { section, number, scene: at + 1 });
            }
        }
        out
    }

    /// The titles of the sections that section `id` is in, the top one
    /// first: "Book One › Part Two". Empty if it is in none.
    pub fn section_path(&self, id: &Slug) -> String {
        self.structure.ancestors(id).iter().map(|s| s.title.as_str()).collect::<Vec<_>>().join(" › ")
    }

    /// What a section's hint or level is called ("Chapter", "Act", "Folder").
    pub fn level_name(&self, section: &Section) -> String {
        if let Some(hint) = section.hint {
            return hint.name().to_owned();
        }
        self.levels().field_type(&section.level).map_or_else(|| section.level.to_string(), |l| l.name.clone())
    }

    /// Active draft words in the section and its descendants.
    pub fn section_word_count(&self, id: &Slug) -> usize {
        self.structure.included_documents_in(id).map(|s| self.document_word_count(s)).sum()
    }

    /// Add a section of the primary chapter level at the end of the
    /// manuscript (in the last part, if there are any). If the chapter level
    /// is itself a leaf text file, creates its backing text file too.
    pub fn create_chapter(&mut self, title: &str) -> Result<Slug> {
        let level = self.levels().chapter_level().id.clone();
        self.create_section(&level, title, None)
    }

    /// Add a section of `level` near the section `near`, or at the
    /// end ([`Structure::add_section`]). Leaf levels always get a backing text
    /// file; parent container levels start empty.
    pub fn create_section(&mut self, level: &Slug, title: &str, near: Option<&Slug>) -> Result<Slug> {
        let mut structure = self.structure.clone();
        let id = structure.add_section(level, title, near, self.levels())?;
        if self.levels().is_leaf(level) {
            let parent = structure.section(&id).and_then(|s| s.parent.clone());
            let pov = parent.as_ref().and_then(|p| self.initial_pov(p, None));
            let document_id = self.create_unplaced_document(title, "", |meta| meta.pov = pov)?;
            if let Some(section) = structure.section_mut(&id) {
                section.scenes.push(document_id);
            }
        }
        self.set_structure(structure)?;
        Ok(id)
    }

    /// Add an empty section of `level` at the end of section `into`, or on
    /// its own after everything else; for imports.
    pub(crate) fn append_section(&mut self, level: &Slug, title: &str, into: Option<&Slug>) -> Result<Slug> {
        if !self.levels().allows(into.and_then(|id| self.structure.section(id)).map(|s| &s.level), level) {
            return self.create_section(level, title, into);
        }
        let mut structure = self.structure.clone();
        let id = structure.append_section(level, title, into);
        self.set_structure(structure)?;
        Ok(id)
    }

    pub fn rename_section(&mut self, id: &Slug, title: &str) -> Result<()> {
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("a section needs a title".into()));
        }
        let mut structure = self.structure.clone();
        let leaf_scene = {
            let section = structure.section_mut(id).ok_or_else(|| no_section(id))?;
            section.title = title.to_owned();
            (section.is_file(self.levels()) && section.scenes.len() == 1)
                .then(|| section.scenes.first().cloned())
                .flatten()
        };
        self.set_structure(structure)?;
        if let Some(document_id) = leaf_scene
            && self.document(&document_id).is_some_and(|s| s.meta().title != title)
        {
            self.rename_document(&document_id, title)?;
        }
        Ok(())
    }

    /// Change the section ID and retarget its references, leaving any
    /// document ID unchanged (docs/spec/project.md#project-008).
    pub fn change_section_id(&mut self, id: &Slug, new_id: &Slug) -> Result<()> {
        if id == new_id {
            return Ok(());
        }
        if self.structure.section(new_id).is_some() {
            return Err(Error::Invalid(format!("a section with the id {new_id} already exists")));
        }
        let mut structure = self.structure.clone();
        structure.section_mut(id).ok_or_else(|| no_section(id))?.id = new_id.clone();
        for section in &mut structure.sections {
            if section.parent.as_ref() == Some(id) {
                section.parent = Some(new_id.clone());
            }
        }
        let views = self.view_changes(None, id, new_id)?;
        let links = self.sheet_links(None, id, new_id);
        self.check_retarget(&links)?;
        self.apply_retarget(links)?;
        self.write_view_changes(&views)?;
        if self.manuscript(id).is_some() {
            return self.move_book_settings(id, Some(new_id), &structure);
        }
        self.set_structure(structure)
    }

    /// Move a section one place up or down ([`Structure::step_section`]).
    pub fn step_section(&mut self, id: &Slug, up: bool) -> Result<bool> {
        if self.structure.section(id).is_none() {
            return Err(no_section(id));
        }
        let mut structure = self.structure.clone();
        let moved = structure.step_section(id, up, self.levels());
        if moved {
            self.set_structure(structure)?;
        }
        Ok(moved)
    }

    /// Move a section to the end of another, or out of those it is in
    /// ([`Structure::move_section`]).
    pub fn move_section(&mut self, id: &Slug, into: Option<&Slug>) -> Result<()> {
        let mut structure = self.structure.clone();
        structure.move_section(id, into, self.levels())?;
        self.set_structure(structure)
    }

    /// Move a section to right before or after another
    /// ([`Structure::move_section_beside`]).
    pub fn move_section_beside(&mut self, id: &Slug, beside: &Slug, after: bool) -> Result<()> {
        let mut structure = self.structure.clone();
        structure.move_section_beside(id, beside, after, self.levels())?;
        self.set_structure(structure)
    }

    /// Delete a section, promote its children and return the IDs of the
    /// newly unplaced files ([`Structure::delete_section`]).
    pub fn delete_section(&mut self, id: &Slug) -> Result<Vec<Slug>> {
        let mut structure = self.structure.clone();
        let scenes = structure.delete_section(id, self.levels())?;
        if self.book_settings(Some(id)).is_some() {
            self.move_book_settings(id, None, &structure)?;
        } else {
            self.set_structure(structure)?;
        }
        Ok(scenes)
    }

    pub fn save_structure(&mut self) -> Result<()> {
        self.set_structure(self.structure.clone())
    }

    /// Read `structure.toml` from disk, applying the same legacy normalization
    /// used on project load so change-detection comparisons match.
    pub(super) fn read_structure_on_disk(&self) -> Result<Structure> {
        let path = self.root.join(STRUCTURE_FILE);
        let mut disk = super::read_toml::<Structure>(&path)?;
        normalize_structure(&mut disk, self.levels(), &self.documents);
        Ok(disk)
    }

    /// Commit a previewed move only against the order the writer saw.
    pub fn apply_move(&mut self, before: &Structure, after: Structure) -> Result<()> {
        let path = self.root.join(STRUCTURE_FILE);
        if &self.structure != before || self.read_structure_on_disk()? != *before {
            return Err(Error::ChangedOnDisk(path));
        }
        self.set_structure(after)
    }

    /// Set the thread tags on a manuscript section (part, chapter, etc.).
    pub fn set_section_threads(&mut self, id: &Slug, threads: Vec<Slug>) -> Result<()> {
        let mut next = self.structure.clone();
        let section = next.section_mut(id).ok_or_else(|| Error::Invalid(format!("Unknown section “{id}”")))?;
        if section.threads == threads {
            return Ok(());
        }
        section.threads = threads;
        self.apply_move(&self.structure.clone(), next)
    }

    /// Write `structure`, and have it in memory once it is written.
    pub(super) fn set_structure(&mut self, structure: Structure) -> Result<()> {
        structure.validate()?;
        let min = structure.has_format_17().then_some(crate::manifest::SECTION_FORMAT)
            .or_else(|| structure.has_format_12().then_some(crate::manifest::IMAGE_FORMAT))
            .or_else(|| structure.has_format_11().then_some(crate::manifest::COLLATION_FORMAT))
            .or_else(|| structure.has_roles().then_some(crate::manifest::ITEM_FORMAT))
            .or_else(|| structure.sections.iter().any(|s| s.template.is_some()).then_some(crate::manifest::TEMPLATE_FORMAT));
        if let Some(version) = min { self.ensure_format(version)?; }
        self.write_structure(structure)
    }

    fn write_structure(&mut self, structure: Structure) -> Result<()> {
        let path = self.root.join(STRUCTURE_FILE);
        write_toml(&path, &structure, "structure")?;
        self.structure = structure;
        self.problems.retain(|p| p.path != path);
        let mistakes = self.structure_problems();
        self.problems.extend(mistakes);
        self.check_templates();
        Ok(())
    }

    /// Report tree errors against the structure file.
    pub(super) fn structure_problems(&self) -> Vec<Problem> {
        let path = self.root.join(STRUCTURE_FILE);
        let mistakes = self.structure.mistakes(self.levels()).into_iter();
        mistakes.map(|m| Problem { path: path.clone(), message: m.message }).collect()
    }

    /// Recheck tree integrity when replacing the manifest. Legacy level
    /// definitions can change which items count as documents.
    pub(super) fn replace_manifest(&mut self, manifest: super::Manifest) {
        let before = self.structure_problems();
        self.manifest = manifest;
        self.problems.retain(|p| !before.contains(p));
        let now = self.structure_problems();
        self.problems.extend(now);
        self.check_templates();
    }

    /// What `change` to the levels would come to, changing nothing.
    pub fn plan_levels(&self, change: &LevelChange) -> Result<Reshaped> {
        let mut plan = self.structure.reshaped(self.levels(), change)?;
        let before_ms = self.levels().has_manuscripts();
        let after_ms = plan.levels.has_manuscripts();
        match (before_ms, after_ms) {
            (false, true) => {
                if self.manifest.format < DRAFT_FORMAT {
                    plan.effects.push("Older versions of Longhand cannot open a series (format 5).".into());
                }
            }
            (true, false) => {
                let count = self.manifest.manuscript.books.len();
                plan.effects.push(format!(
                    "One book uses the project title “{}”, byline, cover and goals. All per-manuscript settings ({count}) are removed.",
                    self.title()
                ));
            }
            (true, true) => {
                // Check if any specific manuscript level was un-marked while another remains.
                let removed_ms_books = self
                    .structure
                    .sections
                    .iter()
                    .filter(|s| self.levels().is_manuscript(&s.level) && !plan.levels.is_manuscript(&s.level))
                    .filter(|s| self.manifest.manuscript.books.contains_key(&s.id))
                    .count();
                if removed_ms_books > 0 {
                    plan.effects.push(format!(
                        "Per-manuscript settings for {removed_ms_books} {} are removed.",
                        if removed_ms_books == 1 { "section" } else { "sections" }
                    ));
                }
            }
            (false, false) => {}
        }
        Ok(plan)
    }

    /// Change the levels, and the novel's sections with them. The structure
    /// is written first: if the app stops between the two, the sections are
    /// shown marked, and none are lost. The caller commits before and after
    /// a change that has effects on the sections.
    pub fn change_levels(&mut self, change: &LevelChange) -> Result<Reshaped> {
        let mut planned = self.plan_levels(change)?;
        let path = self.root.join(MANIFEST_FILE);
        let (text, disk) = self.read_current_manifest()?;
        if disk.manuscript != self.manifest.manuscript {
            return Err(Error::ChangedOnDisk(path));
        }
        let old_levels = self.levels().clone();
        let scene_meta_updates = self.prepare_leaf_conversions(&old_levels, &mut planned)?;
        let stale_books: Vec<Slug> = self
            .structure
            .sections
            .iter()
            .filter(|s| self.levels().is_manuscript(&s.level) && !planned.levels.is_manuscript(&s.level))
            .map(|s| s.id.clone())
            .collect();
        let edited = with_levels(&text, &planned.levels, planned.replaced.as_ref(), &stale_books)
            .map_err(|e| Error::parse(&path, e))?;
        let mut view_changes = Vec::new();
        let mut codex_changes = Vec::new();
        if let Some((old, new)) = &planned.replaced
            && old != new
        {
            view_changes = self.view_level_changes(old, new)?;
            for (type_id, ty) in &self.entity_types {
                let mut next = ty.clone();
                let mut touched = false;
                for field in &mut next.fields {
                    if field.kind == FieldKind::Section && field.to.as_ref() == Some(old) {
                        field.to = Some(new.clone());
                        touched = true;
                    }
                }
                if touched {
                    codex_changes.push((type_id.clone(), next));
                }
            }
        }
        // A longhand.toml that can't be written back must not cost the
        // sections their levels.
        self.write_structure_and_manifest(&planned.structure, &text, &edited)?;
        for meta in scene_meta_updates {
            self.set_document_meta(meta)?;
        }
        for (type_id, next) in codex_changes {
            self.save_entity_type(&type_id, next)?;
        }
        self.write_view_changes(&view_changes)?;
        Ok(planned)
    }

    pub(super) fn write_structure_and_manifest(&mut self, next: &Structure, text: &str, edited: &str) -> Result<()> {
        let path = self.root.join(MANIFEST_FILE);
        // Include any format upgrade in this same manifest write so the on-disk check stays valid.
        let min_format = next.has_format_17().then_some(crate::manifest::SECTION_FORMAT)
            .or_else(|| next.has_format_12().then_some(crate::manifest::IMAGE_FORMAT))
            .or_else(|| next.has_format_11().then_some(crate::manifest::COLLATION_FORMAT))
            .or_else(|| next.has_roles().then_some(crate::manifest::ITEM_FORMAT));
        let upgraded;
        let edited = if let Some(min) = min_format.filter(|&min| self.manifest.format < min) {
            upgraded = crate::manifest::edit::set_key(edited, "format", Some(&i64::from(min).into())).map_err(Error::Invalid)?;
            &upgraded
        } else {
            edited
        };
        toml::from_str::<super::Manifest>(edited).map_err(|e| Error::parse(&path, e))?.check_format()?;
        let old = self.structure.clone();
        let path_on_disk = self.root.join(STRUCTURE_FILE);
        if (path_on_disk.is_file() || !old.sections.is_empty()) && self.read_structure_on_disk()? != old {
            return Err(Error::ChangedOnDisk(path_on_disk));
        }
        if next != &old {
            next.validate()?;
            self.write_structure(next.clone())?;
        }
        let written = check_file_unchanged(&path, text).and_then(|()| self.write_manifest_text(edited));
        if let Err(e) = written {
            if next != &old {
                self.write_structure(old)?;
            }
            return Err(e);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
