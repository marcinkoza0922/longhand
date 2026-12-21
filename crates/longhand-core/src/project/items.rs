//! Writer-defined folders and documents. A role change only edits the order
//! file, leaving the prose, links, annotations and stable IDs in place.

#[cfg(test)]
mod tests;

use super::no_scene;
use crate::scene::SceneMeta;
use crate::structure::{SectionRole, Structure, moves::no_section};
use crate::{Error, Project, Result, Slug};

impl Structure {
    pub(super) fn append_folder(&mut self, role: SectionRole, title: &str, parent: Option<&Slug>) -> Slug {
        let id = self.append_section(&role.field_id(false), title, parent);
        self.section_mut(&id).expect("just appended").role = Some(role);
        id
    }
}

impl Project {
    /// A preset creates actual binder items. It imposes no rules on subsequent edits.
    pub(super) fn start_preset(
        &mut self,
        preset: crate::levels::ProjectPreset,
        specials: &[crate::levels::SpecialLeaf],
    ) -> Result<()> {
        use crate::levels::{ProjectPreset, SpecialLeaf};
        let manuscript = if matches!(preset, ProjectPreset::Series | ProjectPreset::Anthology) {
            let title = self.title().to_owned();
            Some(self.create_folder(SectionRole::Manuscript, &title, None)?)
        } else {
            None
        };
        let matter = |project: &mut Self, choices: &[SpecialLeaf]| -> Result<()> {
            for special in choices.iter().filter(|s| specials.contains(s)) {
                project.create_document(
                    SectionRole::Chapter,
                    special.name(),
                    manuscript.as_ref(),
                    None,
                    "",
                    |_| {},
                )?;
            }
            Ok(())
        };
        matter(self, &SpecialLeaf::FRONT)?;
        let mut parent = manuscript.clone();
        if preset == ProjectPreset::BookActChapter {
            parent = Some(self.create_folder(SectionRole::Book, "Book 1", parent.as_ref())?);
        }
        if matches!(
            preset,
            ProjectPreset::ActChapter | ProjectPreset::BookActChapter | ProjectPreset::Series
        ) {
            parent = Some(self.create_folder(SectionRole::Act, "Act 1", parent.as_ref())?);
        }
        match preset {
            ProjectPreset::ShortStory | ProjectPreset::Anthology => {
                self.create_document(
                    SectionRole::Scene,
                    crate::scene::UNTITLED,
                    parent.as_ref(),
                    None,
                    "",
                    |_| {},
                )?;
            }
            ProjectPreset::ActChapter
            | ProjectPreset::ChapterOnly
            | ProjectPreset::BookActChapter
            | ProjectPreset::Series => {
                self.start_chapter("Chapter 1", parent.as_ref(), None, None)?;
            }
        }
        matter(self, &SpecialLeaf::BACK)
    }

    /// Move a scene one step in reading order (see [`Structure::step_scene`]).
    pub fn step_scene(&mut self, id: &Slug, up: bool) -> Result<bool> {
        if !self.scenes.contains_key(id) && self.structure.position(id).is_none() {
            return Err(no_scene(id));
        }
        let moved = self.structure.step_scene(id, up, &self.manifest.manuscript.levels);
        if moved {
            self.save_structure()?;
        }
        Ok(moved)
    }

    /// Place a scene at `index` in `chapter`, or take it out of the
    /// manuscript (keeping its file) with `None`.
    pub fn place_scene(&mut self, id: &Slug, target: Option<(&Slug, usize)>) -> Result<()> {
        let structure = self.plan_scene_placement(id, target)?;
        self.set_structure(structure)
    }

    /// Preview a placement using the same checks and indices as a move.
    pub fn plan_scene_placement(&self, id: &Slug, target: Option<(&Slug, usize)>) -> Result<Structure> {
        let mut structure = self.structure.clone();
        match target {
            None => {
                self.scenes.get(id).ok_or_else(|| no_scene(id))?;
                structure.unplace_with_levels(id, self.levels());
            }
            Some((chapter, index)) => {
                let target_leaf = self.placement_level(chapter)?;
                self.place_one_scene(&mut structure, id, chapter, index, target_leaf.as_ref())?;
            }
        }
        Ok(structure)
    }

    /// Preview placing several scenes together in `chapter`, starting at `at`.
    pub fn plan_scenes_placement(&self, ids: &[Slug], chapter: &Slug, at: usize) -> Result<Structure> {
        let target_leaf = self.placement_level(chapter)?;
        let mut structure = self.structure.clone();
        for (offset, id) in ids.iter().enumerate() {
            self.place_one_scene(&mut structure, id, chapter, at + offset, target_leaf.as_ref())?;
        }
        Ok(structure)
    }

    fn placement_level(&self, parent: &Slug) -> Result<Option<Slug>> {
        let levels = self.levels();
        let target = self.structure.section(parent).ok_or_else(|| no_section(parent))?;
        if target.is_file(levels) {
            return Err(Error::Invalid(format!(
                "“{}” is a document. Choose a folder.",
                target.title
            )));
        }
        Ok(self.scene_holder(parent)?.1)
    }

    fn place_one_scene(
        &self,
        structure: &mut Structure,
        id: &Slug,
        chapter: &Slug,
        index: usize,
        target_leaf: Option<&Slug>,
    ) -> Result<()> {
        let scene = self.scenes.get(id).ok_or_else(|| no_scene(id))?;
        let levels = self.levels();
        let existing_leaf = structure
            .section_of(id)
            .filter(|s| s.is_file(levels) && s.scenes.len() == 1)
            .map(|s| s.id.clone());
        match (target_leaf, existing_leaf) {
            (Some(leaf_level), Some(sec_id)) => {
                if structure.has_roles() {
                    if !structure.can_move_into(&sec_id, Some(chapter), levels) {
                        return Err(Error::Invalid("Choose a folder that allows this role.".into()));
                    }
                    return structure.move_leaf_section(&sec_id, Some(chapter), index, None);
                }
                let keep = structure
                    .section(&sec_id)
                    .zip(structure.section(chapter))
                    .is_some_and(|(s, c)| levels.allows(Some(&c.level), &s.level));
                structure.move_leaf_section(&sec_id, Some(chapter), index, (!keep).then_some(leaf_level))?;
            }
            (Some(leaf_level), None) => {
                structure.unplace_with_levels(id, levels);
                if structure.has_roles() {
                    structure.check_parent(Some(chapter), SectionRole::Scene, levels)?;
                    structure.insert_document(
                        SectionRole::Scene,
                        &scene.meta().title,
                        Some(chapter),
                        Some(index),
                        id.clone(),
                    );
                    return Ok(());
                }
                structure.insert_leaf_section(leaf_level, &scene.meta().title, Some(chapter), Some(index), id.clone());
            }
            (None, _) => {
                structure.unplace_with_levels(id, levels);
                if let Some(sec) = structure.section_mut(chapter) {
                    sec.scenes.insert(index.min(sec.scenes.len()), id.clone());
                }
            }
        }
        Ok(())
    }

    pub fn set_section_role(&mut self, id: &Slug, role: SectionRole) -> Result<()> {
        self.structure.check_role(id, role, self.levels())?;
        let mut next = self.structure.clone();
        let section = next.section_mut(id).ok_or_else(|| no_section(id))?;
        let file = section.is_file(self.levels());
        if section.role == Some(role) {
            return Ok(());
        }
        if section.scenes.len() > 1 {
            return Err(Error::Invalid("Split this legacy section into documents first.".into()));
        }
        section.level = role.field_id(file);
        section.role = Some(role);
        self.apply_move(&self.structure.clone(), next)
    }

    /// Append a folder to a specific parent. An empty folder has no scene.
    pub fn create_folder(&mut self, role: SectionRole, title: &str, parent: Option<&Slug>) -> Result<Slug> {
        self.create_folder_at(role, title, parent, None)
    }

    pub fn create_folder_at(
        &mut self,
        role: SectionRole,
        title: &str,
        parent: Option<&Slug>,
        index: Option<usize>,
    ) -> Result<Slug> {
        self.structure.check_parent(parent, role, self.levels())?;
        if title.trim().is_empty() {
            return Err(Error::Invalid("Give the folder a title.".into()));
        }
        let mut next = self.structure.clone();
        let id = next.append_folder(role, title.trim(), parent);
        if let Some(index) = index {
            next.move_leaf_section(&id, parent, index, None)?;
        }
        self.apply_move(&self.structure.clone(), next)?;
        Ok(id)
    }

    /// Create the chapter and its first scene together, preserving template defaults.
    pub fn start_chapter(
        &mut self,
        title: &str,
        parent: Option<&Slug>,
        index: Option<usize>,
        choice: Option<Slug>,
    ) -> Result<Slug> {
        self.structure
            .check_parent(parent, SectionRole::Chapter, self.levels())?;
        if self.read_structure_on_disk()? != self.structure {
            return Err(Error::ChangedOnDisk(self.root.join(crate::structure::STRUCTURE_FILE)));
        }
        let book = parent.and_then(|p| self.manuscript_of(p)).map(|s| &s.id);
        let first = self
            .template(crate::templates::Kind::Chapter, book, choice.as_ref())
            .first_scene
            .clone();
        let pov = self
            .template(crate::templates::Kind::Scene, book, first.as_ref())
            .pov
            .clone();
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("Give the chapter a title.".into()));
        }
        let mut next = self.structure.clone();
        let id = next.append_section(&SectionRole::Chapter.field_id(false), title, parent);
        let chapter = next.section_mut(&id).expect("just appended");
        chapter.role = Some(SectionRole::Chapter);
        chapter.template = choice;
        if let Some(at) = index {
            next.move_leaf_section(&id, parent, at, None)?;
        }
        let name = crate::scene::UNTITLED;
        let scene = self.create_unplaced_scene(name, "", |m| {
            m.template = first;
            m.pov = pov;
        })?;
        next.insert_document(SectionRole::Scene, name, Some(&id), None, scene.clone());
        self.apply_move(&self.structure.clone(), next)?;
        Ok(scene)
    }

    /// Insert a document, returning its scene ID. A missing index means
    /// append to the folder. Check the destination before creating any file.
    pub fn create_document(
        &mut self,
        role: SectionRole,
        title: &str,
        parent: Option<&Slug>,
        index: Option<usize>,
        prose: &str,
        fill: impl FnOnce(&mut SceneMeta),
    ) -> Result<Slug> {
        self.structure.check_parent(parent, role, self.levels())?;
        if self.read_structure_on_disk()? != self.structure {
            return Err(Error::ChangedOnDisk(self.root.join(crate::structure::STRUCTURE_FILE)));
        }
        let pov = parent.and_then(|p| self.initial_pov(p, None));
        let id = self.create_unplaced_scene(title, prose, |meta| {
            meta.pov = pov;
            fill(meta);
        })?;
        let mut next = self.structure.clone();
        next.insert_document(role, title, parent, index, id.clone());
        self.apply_move(&self.structure.clone(), next)?;
        Ok(id)
    }

    /// Keep the original boundary and its settings when splitting a chapter
    /// or a whole manuscript written as one document.
    pub fn make_folder(&mut self, scene: &Slug) -> Result<Slug> {
        let levels = self.levels();
        let mut next = self.structure.clone();
        let item = self.structure.section_of(scene).ok_or_else(|| no_scene(scene))?;
        if !item.is_file(levels) || item.scenes.len() != 1 {
            return Err(Error::Invalid("Choose a single document.".into()));
        }
        let role = item.role(levels);
        let folder = next.section_mut(&item.id).expect("existing section");
        folder.scenes.clear();
        folder.role = Some(role);
        folder.level = role.field_id(false);
        let child = if self.structure.enclosing_role(Some(&item.id), levels) == SectionRole::Scene {
            SectionRole::Plain
        } else {
            SectionRole::Scene
        };
        next.insert_document(child, &item.title, Some(&item.id), None, scene.clone());
        let id = item.id.clone();
        self.apply_move(&self.structure.clone(), next)?;
        Ok(id)
    }
}

impl Structure {
    pub(super) fn insert_document(
        &mut self,
        role: SectionRole,
        title: &str,
        parent: Option<&Slug>,
        index: Option<usize>,
        scene: Slug,
    ) {
        let section = self.insert_leaf_section(&role.field_id(true), title, parent, index, scene);
        self.section_mut(&section).expect("just inserted").role = Some(role);
    }
}
