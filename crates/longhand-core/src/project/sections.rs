//! The sections that order the scenes (chapters, and the parts they are in,
//! or whatever levels the novel has): adding, renaming, moving and deleting
//! them, their word counts, and changing the levels themselves.

use super::{MANIFEST_FILE, Problem, check_file_unchanged, write_toml};
use crate::fields::FieldKind;
use crate::levels::{Level, Levels};
use crate::manifest::{DRAFT_FORMAT, SERIES_FORMAT, SINGLE_FORMAT};
use crate::structure::moves::no_section;
use crate::structure::schema::{LevelChange, Reshaped};
use crate::structure::{STRUCTURE_FILE, Section, Structure};
use crate::{Error, Project, Result, Slug};

/// A scene's place among the novel's chapters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChapterPlace<'a> {
    pub section: &'a Section,
    /// The section's number among the chapters, from 1 through the novel.
    pub number: usize,
    /// The scene's number in it, from 1.
    pub scene: usize,
}

impl Project {
    /// The levels above the scene, from the top down.
    pub fn levels(&self) -> &Levels {
        &self.manifest.manuscript.levels
    }

    /// The sections that hold the scenes, in reading order: chapters, or
    /// whatever the lowest level is called ([`Structure::chapters`]).
    pub fn chapters(&self) -> impl Iterator<Item = &Section> {
        self.structure.chapters(self.levels())
    }

    pub fn chapter_place(&self, scene: &Slug) -> Option<ChapterPlace<'_>> {
        self.chapters().enumerate().find_map(|(ix, section)| {
            let at = section.scenes.iter().position(|s| s == scene)?;
            Some(ChapterPlace { section, number: ix + 1, scene: at + 1 })
        })
    }

    /// The titles of the sections that section `id` is in, the top one
    /// first: "Book One › Part Two". Empty if it is in none.
    pub fn section_path(&self, id: &Slug) -> String {
        self.structure.ancestors(id).iter().map(|s| s.title.as_str()).collect::<Vec<_>>().join(" › ")
    }

    /// What a section's level is called ("Chapter"); its id, if the novel
    /// has no such level.
    pub fn level_name(&self, section: &Section) -> String {
        self.levels().get(&section.level).map_or_else(|| section.level.to_string(), |l| l.name.clone())
    }

    /// Words in the scenes of a section and of everything in it.
    pub fn section_word_count(&self, id: &Slug) -> usize {
        self.structure.scenes_in(id).map(|s| self.scene_word_count(s)).sum()
    }

    /// Add an empty section of the lowest level at the end of the
    /// manuscript (in the last part, if there are any).
    pub fn create_chapter(&mut self, title: &str) -> Result<Slug> {
        let level = self.levels().lowest().id.clone();
        self.create_section(&level, title, None)
    }

    /// Add an empty section of `level` near the section `near`, or at the
    /// end ([`Structure::add_section`]).
    pub fn create_section(&mut self, level: &Slug, title: &str, near: Option<&Slug>) -> Result<Slug> {
        let mut structure = self.structure.clone();
        let id = structure.add_section(level, title, near, self.levels())?;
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
        structure.section_mut(id).ok_or_else(|| no_section(id))?.title = title.to_owned();
        self.set_structure(structure)
    }

    /// Change a section's id, here and in the sections that are in it.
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
        self.rename_section_refs(id, new_id, &mut structure)?;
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

    /// Delete a section. What is in it stays, and the scenes it held itself
    /// become unplaced ([`Structure::delete_section`]); returns them.
    pub fn delete_section(&mut self, id: &Slug) -> Result<Vec<Slug>> {
        let mut structure = self.structure.clone();
        let scenes = structure.delete_section(id, self.levels())?;
        if self.manuscript(id).is_some() && self.book_settings(Some(id)).is_some() {
            self.move_book_settings(id, None, &structure)?;
        } else {
            self.set_structure(structure)?;
        }
        Ok(scenes)
    }

    pub fn save_structure(&mut self) -> Result<()> {
        self.set_structure(self.structure.clone())
    }

    /// Commit a previewed move only against the order the writer saw.
    pub fn apply_move(&mut self, before: &Structure, after: Structure) -> Result<()> {
        let path = self.root.join(STRUCTURE_FILE);
        if &self.structure != before || super::read_toml::<Structure>(&path)? != *before {
            return Err(Error::ChangedOnDisk(path));
        }
        self.set_structure(after)
    }

    /// Write `structure`, and have it in memory once it is written.
    pub(super) fn set_structure(&mut self, structure: Structure) -> Result<()> {
        structure.validate()?;
        if structure.sections.iter().any(|s| !s.custom.is_empty()) {
            self.ensure_format(crate::manifest::FORMAT_VERSION)?;
        } else if structure.sections.iter().any(|s| s.template.is_some()) {
            self.ensure_format(crate::manifest::TEMPLATE_FORMAT)?;
        }
        let path = self.root.join(STRUCTURE_FILE);
        write_toml(&path, &structure, "structure")?;
        self.structure = structure;
        self.problems.retain(|p| p.path != path);
        let mistakes = self.structure_problems();
        self.problems.extend(mistakes);
        self.check_templates();
        self.check_fields();
        Ok(())
    }

    /// What `structure.toml` has that the levels don't allow.
    pub(super) fn structure_problems(&self) -> Vec<Problem> {
        let path = self.root.join(STRUCTURE_FILE);
        let mistakes = self.structure.mistakes(self.levels()).into_iter();
        mistakes.map(|m| Problem { path: path.clone(), message: m.message }).collect()
    }

    /// Put `manifest` in place of the one in memory. Other levels make other
    /// mistakes in `structure.toml`.
    pub(super) fn replace_manifest(&mut self, manifest: super::Manifest) {
        let before = self.structure_problems();
        self.manifest = manifest;
        self.problems.retain(|p| !before.contains(p));
        let now = self.structure_problems();
        self.problems.extend(now);
        self.check_templates();
        self.check_fields();
    }

    /// What `change` to the levels would come to, changing nothing.
    pub fn plan_levels(&self, change: &LevelChange) -> Result<Reshaped> {
        let mut plan = self.structure.reshaped(self.levels(), change)?;
        self.level_field_effects(&mut plan);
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
        let planned = self.plan_levels(change)?;
        let path = self.root.join(MANIFEST_FILE);
        let (text, disk) = self.read_current_manifest()?;
        if disk.manuscript != self.manifest.manuscript {
            return Err(Error::ChangedOnDisk(path));
        }
        let stale_books: Vec<Slug> = self
            .structure
            .sections
            .iter()
            .filter(|s| self.levels().is_manuscript(&s.level) && !planned.levels.is_manuscript(&s.level))
            .map(|s| s.id.clone())
            .collect();
        let mut edited = with_levels(&text, &planned.levels, planned.replaced.as_ref(), &stale_books)
            .map_err(|e| Error::parse(&path, e))?;
        let mut view_changes = Vec::new();
        let mut codex_changes = Vec::new();
        if let Some((old, new)) = &planned.replaced
            && old != new
        {
            let mut fields = self.manifest.manuscript.fields.clone();
            let mut fields_changed = false;
            for field in &mut fields {
                if field.on_level(old) {
                    field.target = format!("level:{new}");
                    fields_changed = true;
                }
                if field.kind == FieldKind::Section && field.to.as_ref() == Some(old) {
                    field.to = Some(new.clone());
                    fields_changed = true;
                }
            }
            if fields_changed {
                let table = |data: &crate::levels::ManuscriptSettings| {
                    toml::Table::try_from(data).map_err(|e| Error::serialize("manuscript fields", e))
                };
                let mut before_ms = disk.manuscript.clone();
                before_ms.levels = planned.levels.clone();
                let mut after_ms = before_ms.clone();
                after_ms.fields = fields;
                edited = crate::manifest::edit::section(&edited, "manuscript", &table(&before_ms)?, &table(&after_ms)?)
                    .map_err(Error::Invalid)?;
            }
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
        for (type_id, next) in codex_changes {
            self.save_entity_type(&type_id, next)?;
        }
        self.write_view_changes(&view_changes)?;
        Ok(planned)
    }

    pub(super) fn write_structure_and_manifest(&mut self, next: &Structure, text: &str, edited: &str) -> Result<()> {
        let path = self.root.join(MANIFEST_FILE);
        toml::from_str::<super::Manifest>(edited).map_err(|e| Error::parse(&path, e))?.check_format()?;
        let old = self.structure.clone();
        let path_on_disk = self.root.join(STRUCTURE_FILE);
        if (path_on_disk.is_file() || !old.sections.is_empty()) && super::read_toml::<Structure>(&path_on_disk)? != old {
            return Err(Error::ChangedOnDisk(path_on_disk));
        }
        if next != &old {
            self.set_structure(next.clone())?;
        }
        let written = check_file_unchanged(&path, text).and_then(|()| self.write_manifest_text(edited));
        if let Err(e) = written {
            if next != &old {
                self.set_structure(old)?;
            }
            return Err(e);
        }
        Ok(())
    }
}

/// `longhand.toml` with these levels, everything else in it kept as it is.
fn with_levels(
    text: &str,
    levels: &Levels,
    replaced: Option<&(Slug, Slug)>,
    stale_books: &[Slug],
) -> std::result::Result<String, toml_edit::TomlError> {
    use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};
    let mut doc: DocumentMut = text.parse()?;
    let old = doc.get("manuscript").and_then(|m| m.get("level")).and_then(Item::as_array_of_tables).cloned();
    let old = old.unwrap_or_default();
    let table = |level: &Level| {
        let lookup = match replaced {
            Some((old_id, new_id)) if new_id == &level.id => old_id.as_str(),
            _ => level.id.as_str(),
        };
        let same = |t: &&Table| t.get("id").and_then(Item::as_str) == Some(lookup);
        let mut table = old.iter().find(same).cloned().unwrap_or_default();
        let set = |table: &mut Table, key: &str, mut now: toml_edit::Value| {
            // With the comment beside the old value.
            if let Some(old) = table.get(key).and_then(Item::as_value) {
                *now.decor_mut() = old.decor().clone();
            }
            table.insert(key, Item::Value(now));
        };
        set(&mut table, "id", level.id.as_str().into());
        set(&mut table, "name", level.name.as_str().into());
        if let Some(parent) = &level.parent {
            set(&mut table, "parent", parent.as_str().into());
        } else {
            table.remove("parent");
        }
        table.remove("required");
        if level.role.is_some() {
            set(&mut table, "role", "manuscript".into());
            table.remove("in_book");
        } else {
            table.remove("role");
            if level.in_book {
                if table.contains_key("in_book") {
                    set(&mut table, "in_book", true.into());
                }
            } else {
                set(&mut table, "in_book", false.into());
            }
        }
        table
    };
    let tables: ArrayOfTables = levels.iter().map(table).collect();
    let mut implicit = Table::new();
    implicit.set_implicit(true);
    let version = if let Some(current) = doc.get("format").and_then(Item::as_integer)
        && current >= i64::from(DRAFT_FORMAT) {
        current
    } else if levels.has_manuscripts() {
        i64::from(SERIES_FORMAT)
    } else {
        i64::from(SINGLE_FORMAT)
    };
    if let Some(old) = doc.get_mut("format").and_then(Item::as_value_mut)
        && old.as_integer() != Some(version)
    {
        let mut value = toml_edit::Value::from(version);
        *value.decor_mut() = old.decor().clone();
        *old = value;
    }
    let manuscript = doc.entry("manuscript").or_insert(Item::Table(implicit));
    if let Some(manuscript) = manuscript.as_table_like_mut() {
        if !levels.has_manuscripts() && old.iter().any(|level| level.contains_key("role")) {
            manuscript.remove("books");
        } else if !stale_books.is_empty()
            && let Some(books) = manuscript.get_mut("books").and_then(Item::as_table_like_mut)
        {
            for id in stale_books {
                books.remove(id.as_str());
            }
            if books.is_empty() {
                manuscript.remove("books");
            }
        }
        if levels.needs_tree_flag() {
            manuscript.insert("level_tree", Item::Value(true.into()));
        } else {
            manuscript.remove("level_tree");
        }
        manuscript.insert("level", Item::ArrayOfTables(tables));
    }
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests;
