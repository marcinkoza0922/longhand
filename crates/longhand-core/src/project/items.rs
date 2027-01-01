//! Binder folders and documents. Placement and collation hints live in
//! the structure so a move preserves each prose file and its links.

#[cfg(test)]
mod tests;
mod settings;
pub use settings::ItemSettings;

use super::no_document;
use crate::scene::DocumentMeta;
use crate::structure::{CollationHint, SectionRole, Structure, moves::no_section};
use crate::{Error, Project, Result, Slug};

impl Structure {
    pub(super) fn append_folder(&mut self, role: SectionRole, title: &str, parent: Option<&Slug>) -> Slug {
        let id = self.append_section(&role.field_id(false), title, parent);
        self.section_mut(&id).expect("just appended").role = Some(role);
        id
    }

    pub(super) fn append_plain_folder(
        &mut self,
        title: &str,
        parent: Option<&Slug>,
        hint: Option<CollationHint>,
    ) -> Slug {
        let level = Slug::new("folder").expect("valid slug");
        let id = self.append_section(&level, title, parent);
        self.section_mut(&id).expect("just appended").hint = hint;
        id
    }
}

impl Project {
    /// A preset creates actual binder folders and documents with optional hints.
    /// It imposes no schema rules on subsequent edits.
    pub(super) fn start_preset(
        &mut self,
        preset: crate::levels::ProjectPreset,
        specials: &[crate::levels::SpecialLeaf],
    ) -> Result<()> {
        use crate::levels::{ProjectPreset, SpecialLeaf};
        // A Book hint groups the opening and closing documents with the
        // body. The manuscript remains implicit (docs/spec/project.md#project-017).
        let book_folder = if matches!(preset, ProjectPreset::Series | ProjectPreset::Anthology) {
            let title = self.title().to_owned();
            Some(self.new_folder(&title, None, None, Some(CollationHint::Book))?)
        } else {
            None
        };
        let matter = |project: &mut Self, choices: &[SpecialLeaf]| -> Result<()> {
            for special in choices.iter().filter(|s| specials.contains(s)) {
                let hint = CollationHint::from_slug(special.key());
                project.new_document(special.name(), book_folder.as_ref(), None, hint, "", |_| {})?;
            }
            Ok(())
        };
        matter(self, &SpecialLeaf::FRONT)?;
        let mut parent = book_folder.clone();
        if preset == ProjectPreset::BookActChapter {
            parent = Some(self.new_folder("Book 1", parent.as_ref(), None, Some(CollationHint::Book))?);
        }
        if matches!(
            preset,
            ProjectPreset::ActChapter | ProjectPreset::BookActChapter | ProjectPreset::Series
        ) {
            parent = Some(self.new_folder("Act 1", parent.as_ref(), None, Some(CollationHint::Act))?);
        }
        match preset {
            ProjectPreset::ShortStory | ProjectPreset::Anthology => {
                self.new_document(crate::scene::UNTITLED, parent.as_ref(), None, None, "", |_| {})?;
            }
            ProjectPreset::ActChapter
            | ProjectPreset::ChapterOnly
            | ProjectPreset::BookActChapter
            | ProjectPreset::Series => {
                let chap = self.new_folder("Chapter 1", parent.as_ref(), None, Some(CollationHint::Chapter))?;
                self.new_document(crate::scene::UNTITLED, Some(&chap), None, None, "", |_| {})?;
            }
        }
        matter(self, &SpecialLeaf::BACK)
    }

    /// Move a document one step in binder order (see [`Structure::step_document`]).
    pub fn step_document(&mut self, id: &Slug, up: bool) -> Result<bool> {
        if !self.documents.contains_key(id) && self.structure.position(id).is_none() {
            return Err(no_document(id));
        }
        let moved = self.structure.step_document(id, up, &self.manifest.manuscript.levels);
        if moved {
            self.save_structure()?;
        }
        Ok(moved)
    }

    /// Place a document at a folder's child index. Passing `None` removes
    /// its placement and keeps the prose file.
    pub fn place_document(&mut self, id: &Slug, target: Option<(&Slug, usize)>) -> Result<()> {
        let structure = self.plan_document_placement(id, target)?;
        self.set_structure(structure)
    }

    /// Preview a placement using the same checks and indices as a move.
    pub fn plan_document_placement(&self, id: &Slug, target: Option<(&Slug, usize)>) -> Result<Structure> {
        let mut structure = self.structure.clone();
        match target {
            None => {
                self.documents.get(id).ok_or_else(|| no_document(id))?;
                structure.unplace_with_levels(id, self.levels());
            }
            Some((folder, index)) => {
                let target_leaf = self.placement_level(folder)?;
                self.place_one_document(&mut structure, id, folder, index, target_leaf.as_ref())?;
            }
        }
        Ok(structure)
    }

    /// Preview placing several documents together in `folder`, starting at `at`.
    pub fn plan_documents_placement(&self, ids: &[Slug], folder: &Slug, at: usize) -> Result<Structure> {
        let target_leaf = self.placement_level(folder)?;
        let mut structure = self.structure.clone();
        for (offset, id) in ids.iter().enumerate() {
            self.place_one_document(&mut structure, id, folder, at + offset, target_leaf.as_ref())?;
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
        Ok(self.document_destination(parent)?.1)
    }

    fn place_one_document(
        &self,
        structure: &mut Structure,
        document_id: &Slug,
        folder: &Slug,
        index: usize,
        target_leaf: Option<&Slug>,
    ) -> Result<()> {
        let document = self.documents.get(document_id).ok_or_else(|| no_document(document_id))?;
        let levels = self.levels();
        let existing_section = structure
            .section_of(document_id)
            .filter(|s| s.is_file(levels) && s.scenes.len() == 1)
            .map(|s| s.id.clone());
        match (target_leaf, existing_section) {
            (Some(_), Some(section_id)) => {
                if !structure.can_move_into(&section_id, Some(folder), levels) {
                    return Err(Error::Invalid("Choose a folder outside this item.".into()));
                }
                structure.move_section_to_index(&section_id, Some(folder), index, None)?;
            }
            (Some(leaf_level), None) => {
                structure.unplace_with_levels(document_id, levels);
                if leaf_level.as_str() == "document" || structure.has_format_11() {
                    structure.insert_plain_document(&document.meta().title, Some(folder), Some(index), None, document_id.clone());
                } else {
                    structure.insert_leaf_section(leaf_level, &document.meta().title, Some(folder), Some(index), document_id.clone());
                }
            }
            (None, _) => {
                structure.unplace_with_levels(document_id, levels);
                if let Some(section) = structure.section_mut(folder) {
                    section.scenes.insert(index.min(section.scenes.len()), document_id.clone());
                }
            }
        }
        Ok(())
    }

    /// Exclude or include a folder or document (and its subtree) in the active draft.
    pub fn set_section_excluded(&mut self, id: &Slug, excluded: bool) -> Result<()> {
        let mut next = self.structure.clone();
        let section = next.section_mut(id).ok_or_else(|| no_section(id))?;
        if section.excluded == excluded {
            return Ok(());
        }
        section.excluded = excluded;
        self.apply_move(&self.structure.clone(), next)
    }

    pub fn set_navigation(&mut self, id: &Slug, opening: crate::structure::Opening, show: bool) -> Result<()> {
        let mut next = self.structure.clone();
        let section = next.section_mut(id).ok_or_else(|| no_section(id))?;
        if section.opening == opening && section.show_in_contents == show {
            return Ok(());
        }
        section.opening = opening;
        section.show_in_contents = show;
        self.apply_move(&self.structure.clone(), next)
    }

    /// Set or clear the optional non-enforcing collation hint on a binder item.
    pub fn set_section_hint(&mut self, id: &Slug, hint: Option<CollationHint>) -> Result<()> {
        let mut next = self.structure.clone();
        let section = next.section_mut(id).ok_or_else(|| no_section(id))?;
        if section.hint == hint && section.role.is_none() {
            return Ok(());
        }
        section.hint = hint;
        // Explicit hint supersedes any legacy Format 10 role on this item.
        section.role = None;
        self.apply_move(&self.structure.clone(), next)
    }

    /// Create a folder with an optional collation hint and return its section ID.
    pub fn new_folder(
        &mut self,
        title: &str,
        parent: Option<&Slug>,
        index: Option<usize>,
        hint: Option<CollationHint>,
    ) -> Result<Slug> {
        self.structure.check_folder_parent(parent, self.levels())?;
        if title.trim().is_empty() {
            return Err(Error::Invalid("Give the folder a title.".into()));
        }
        let mut next = self.structure.clone();
        let id = next.append_plain_folder(title.trim(), parent, hint);
        if let Some(index) = index {
            next.move_section_to_index(&id, parent, index, None)?;
        }
        self.apply_move(&self.structure.clone(), next)?;
        Ok(id)
    }

    /// Create a document with an optional collation hint and return its file ID.
    /// Use [`Structure::section_of`] to find the corresponding binder item.
    pub fn new_document(
        &mut self,
        title: &str,
        parent: Option<&Slug>,
        index: Option<usize>,
        hint: Option<CollationHint>,
        prose: &str,
        fill: impl FnOnce(&mut DocumentMeta),
    ) -> Result<Slug> {
        self.structure.check_folder_parent(parent, self.levels())?;
        if self.read_structure_on_disk()? != self.structure {
            return Err(Error::ChangedOnDisk(self.root.join(crate::structure::STRUCTURE_FILE)));
        }
        let pov = parent.and_then(|p| self.initial_pov(p, None));
        let id = self.create_unplaced_document(title, prose, |meta| {
            meta.pov = pov;
            fill(meta);
        })?;
        let mut next = self.structure.clone();
        next.insert_plain_document(title, parent, index, hint, id.clone());
        self.apply_move(&self.structure.clone(), next)?;
        Ok(id)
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

    /// Append a folder with an explicit role, including a new manuscript.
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
            next.move_section_to_index(&id, parent, index, None)?;
        }
        self.apply_move(&self.structure.clone(), next)?;
        Ok(id)
    }

    /// Create a chapter folder and its first document with the template
    /// defaults. Return the document's file ID.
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
        let id = next.append_plain_folder(title, parent, Some(CollationHint::Chapter));
        let chapter = next.section_mut(&id).expect("just appended");
        chapter.template = choice;
        if let Some(at) = index {
            next.move_section_to_index(&id, parent, at, None)?;
        }
        let name = crate::scene::UNTITLED;
        let document_id = self.create_unplaced_document(name, "", |m| {
            m.template = first;
            m.pov = pov;
        })?;
        next.insert_plain_document(name, Some(&id), None, None, document_id.clone());
        self.apply_move(&self.structure.clone(), next)?;
        Ok(document_id)
    }

    /// Insert a document with a legacy role and return its file ID. A missing index means
    /// append to the folder. Check the destination before creating any file.
    pub fn create_document(
        &mut self,
        role: SectionRole,
        title: &str,
        parent: Option<&Slug>,
        index: Option<usize>,
        prose: &str,
        fill: impl FnOnce(&mut DocumentMeta),
    ) -> Result<Slug> {
        self.structure.check_parent(parent, role, self.levels())?;
        if self.read_structure_on_disk()? != self.structure {
            return Err(Error::ChangedOnDisk(self.root.join(crate::structure::STRUCTURE_FILE)));
        }
        let pov = parent.and_then(|p| self.initial_pov(p, None));
        let id = self.create_unplaced_document(title, prose, |meta| {
            meta.pov = pov;
            fill(meta);
        })?;
        let mut next = self.structure.clone();
        next.insert_document(role, title, parent, index, id.clone());
        self.apply_move(&self.structure.clone(), next)?;
        Ok(id)
    }

    /// Convert a document to a folder. The folder keeps the section ID,
    /// hint and exclusion flag. Its first child keeps the original document ID
    /// and prose file (docs/spec/project.md#project-011).
    pub fn make_folder(&mut self, document: &Slug) -> Result<Slug> {
        self.group_documents(document, None)
    }

    /// Convert and place the second document in a single structure write.
    pub fn group_documents(&mut self, document: &Slug, other: Option<&Slug>) -> Result<Slug> {
        let levels = self.levels();
        let mut next = self.structure.clone();
        let item = self.structure.section_of(document);
        if let Some(other) = other && !item.is_some_and(|item| item.is_file(levels) && item.scenes.len() == 1) {
            let title = &self.document(document).ok_or_else(|| no_document(document))?.meta().title;
            let parent = item.map(|section| &section.id);
            let id = next.append_plain_folder(title, parent, None);
            for (index, doc) in [document, other].into_iter().enumerate() {
                self.place_one_document(&mut next, doc, &id, index, Some(&Slug::new("document").expect("valid slug")))?;
            }
            self.apply_move(&self.structure.clone(), next)?;
            return Ok(id);
        }
        let item = item.ok_or_else(|| no_document(document))?;
        if !item.is_file(levels) || item.scenes.len() != 1 {
            return Err(Error::Invalid("Choose a single document.".into()));
        }
        next.subdivide(item, document, item.effective_hint(levels), None, item.is_manuscript(levels));
        let id = item.id.clone();
        if let Some(other) = other {
            self.place_one_document(&mut next, other, &id, 1, Some(&Slug::new("document").expect("valid slug")))?;
        }
        self.apply_move(&self.structure.clone(), next)?;
        Ok(id)
    }
}

impl Structure {
    /// Preserve the binder item and its navigation settings. The prose file
    /// becomes the first child, with its own original identity.
    pub(super) fn subdivide(
        &mut self,
        item: &crate::structure::Section,
        document: &Slug,
        parent_hint: Option<CollationHint>,
        child_hint: Option<CollationHint>,
        manuscript: bool,
    ) {
        let folder = self.section_mut(&item.id).expect("existing section");
        folder.scenes.clear();
        folder.role = manuscript.then_some(SectionRole::Manuscript);
        folder.hint = parent_hint;
        folder.level = Slug::new("folder").expect("valid slug");
        self.insert_plain_document(&item.title, Some(&item.id), None, child_hint, document.clone());
    }

    pub(super) fn insert_document(
        &mut self,
        role: SectionRole,
        title: &str,
        parent: Option<&Slug>,
        index: Option<usize>,
        document: Slug,
    ) {
        let section = self.insert_leaf_section(&role.field_id(true), title, parent, index, document);
        self.section_mut(&section).expect("just inserted").role = Some(role);
    }

    pub(super) fn insert_plain_document(
        &mut self,
        title: &str,
        parent: Option<&Slug>,
        index: Option<usize>,
        hint: Option<CollationHint>,
        document: Slug,
    ) {
        let level = Slug::new("document").expect("valid slug");
        let section = self.insert_leaf_section(&level, title, parent, index, document);
        self.section_mut(&section).expect("just inserted").hint = hint;
    }
}
