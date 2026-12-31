//! Scenes: creating, saving, renaming, moving and deleting them, their
//! metadata, and their word counts. The chapters that order them are in
//! [`super::sections`].

use std::fs;
use std::path::PathBuf;

use super::{Problem, StoryTarget, check_file_unchanged, no_scene, remove_file_if_exists};
use crate::fsutil::read_to_string;
use crate::structure::SectionRole;
use crate::scene::{SCENES_DIR, SceneFile, SceneMeta};
use crate::structure::Section;
use crate::structure::moves::no_section;
use crate::related::{Kind as RelatedKind, Relations};
use crate::{Error, Project, Result, Slug};

mod load;
pub(super) use load::parse_scene;

impl Project {
    // ---- Scenes ---------------------------------------------------------

    pub fn scene_path(&self, id: &Slug) -> PathBuf {
        self.root.join(SCENES_DIR).join(format!("{id}.html"))
    }

    pub fn scene(&self, id: &Slug) -> Option<&SceneFile> {
        self.scenes.get(id)
    }

    pub fn scenes(&self) -> impl Iterator<Item = (&Slug, &SceneFile)> {
        self.scenes.iter()
    }

    /// The leaf level of `scene` (e.g. `Scene`, `Story`, `Chapter`), if placed
    /// in a leaf section.
    pub fn scene_level(&self, id: &Slug) -> Option<&crate::levels::Level> {
        let section = self.structure.section_of(id)?;
        let level = self.levels().field_type(&section.level)?;
        section.is_file(self.levels()).then_some(level)
    }

    /// The enclosing parent container section of `scene` (e.g. `Chapter 1` for
    /// a `Scene` in `Part › Chapter › Scene`, or `None` for a top-level leaf).
    pub fn scene_parent(&self, id: &Slug) -> Option<&Section> {
        let section = self.structure.section_of(id)?;
        if section.is_file(self.levels()) {
            section.parent.as_ref().and_then(|pid| self.structure.section(pid))
        } else {
            Some(section)
        }
    }

    /// Scenes that have a file but aren't placed in any section.
    pub fn unplaced_scenes(&self) -> Vec<&Slug> {
        let placed: std::collections::HashSet<_> = self.structure.scenes().collect();
        self.scenes.keys().filter(|id| !placed.contains(id)).collect()
    }

    /// Replace a scene's prose and write it to disk.
    ///
    /// Fails with [`Error::ChangedOnDisk`] if the file was changed by someone
    /// else since Longhand read or wrote it; nothing is written then. Use
    /// [`Self::reload_scene`] or [`Self::overwrite_scene_prose`] to resolve it.
    pub fn save_scene_prose(&mut self, id: &Slug, prose: &str) -> Result<()> {
        if self.scene(id).is_some_and(|s| s.prose() == prose) {
            return Ok(());
        }
        let mut updated = self.scene(id).ok_or_else(|| no_scene(id))?.clone();
        updated.set_prose(prose);
        self.write_scene_checked(id, updated, true)
    }

    /// Like [`Self::save_scene_prose`], but writes even if the file changed
    /// on disk.
    ///
    /// The scene's annotations in memory are re-attached to the new prose,
    /// as if it had been edited outside the app, so their ranges stay
    /// valid; the annotations file isn't written. So are findings'
    /// passages. The app, which knows the exact ranges, calls
    /// [`Self::set_annotations`] and [`Self::save_passages`] right after.
    pub fn overwrite_scene_prose(&mut self, id: &Slug, prose: &str) -> Result<()> {
        let mut updated = self.scene(id).ok_or_else(|| no_scene(id))?.clone();
        updated.set_prose(prose);
        self.write_scene(id, updated)
    }

    /// Write a scene's file with other prose, its metadata changed or not,
    /// and re-attach what is anchored to the prose
    /// ([`Self::overwrite_scene_prose`]).
    pub(super) fn write_scene(&mut self, id: &Slug, updated: SceneFile) -> Result<()> {
        self.write_scene_checked(id, updated, false)
    }

    fn write_scene_checked(&mut self, id: &Slug, updated: SceneFile, checked: bool) -> Result<()> {
        self.ensure_draft_format(updated.prose())?;
        let path = self.scene_path(id);
        let styles = crate::draft::effective_styles(&self.manifest.styles);
        let text = updated.checked_text(&path, &styles)?;
        let scene = self.scenes.get_mut(id).ok_or_else(|| no_scene(id))?;
        // Memory changes only once the file has: after a failed write, the
        // next save must see that the prose still isn't on disk.
        let disk = if checked {
            scene.file_text()
        } else {
            // Even an explicit overwrite must preserve an incompatible external edit.
            let disk = read_to_string(&path)?;
            parse_scene(id, &path, disk.clone(), &styles)?;
            std::borrow::Cow::Owned(disk)
        };
        crate::fsutil::write_checked(&path, Some(&disk), &text)?;
        let prose = updated.prose();
        if let Some(annotations) = self.annotations.get_mut(id) {
            annotations.reanchor(scene.prose());
            annotations.attach(prose);
        }
        self.words.insert(id.clone(), crate::text::word_count(prose));
        *scene = updated;
        self.replace_scene_passages(id);
        self.update_scene_mentions(id);
        Ok(())
    }

    /// Read a scene from disk again, replacing what's in memory, and its
    /// annotations file, attached to the prose read. Lines of the
    /// annotations file that don't parse replace the file's old entries in
    /// [`Self::problems`].
    pub fn reload_scene(&mut self, id: &Slug) -> Result<()> {
        let path = self.scene_path(id);
        let text = read_to_string(&path)?;
        let (scene, wrong_id) = parse_scene(id, &path, text, &crate::draft::effective_styles(&self.manifest.styles))?;
        self.words.insert(id.clone(), crate::text::word_count(scene.prose()));
        self.scenes.insert(id.clone(), scene);
        self.replace_scene_passages(id);
        let notes = self.annotations_path(id);
        self.problems.retain(|p| p.path != notes && p.path != path);
        let mut problems: Vec<Problem> = wrong_id.into_iter().collect();
        self.load_scene_annotations(id, &mut problems);
        self.problems.extend(problems);
        self.update_scene_mentions(id);
        Ok(())
    }

    /// Fail if the scene's file no longer holds what Longhand last read or
    /// wrote. Disappearance requires recovery (docs/spec/persistence.md#save-019).
    pub(super) fn check_unchanged_on_disk(&self, id: &Slug) -> Result<()> {
        let scene = self.scenes.get(id).ok_or_else(|| no_scene(id))?;
        check_file_unchanged(&self.scene_path(id), &scene.file_text())
    }

    /// Change a scene's title. Its id, and so its file name, stay the same.
    /// Keeps its owning leaf section's title in sync.
    pub fn rename_scene(&mut self, id: &Slug, title: &str) -> Result<()> {
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("a scene needs a title".into()));
        }
        self.check_unchanged_on_disk(id)?;
        let path = self.scene_path(id);
        let scene = self.scenes.get_mut(id).ok_or_else(|| no_scene(id))?;
        let mut updated = scene.clone();
        let mut meta = updated.meta().clone();
        meta.title = title.to_owned();
        updated.set_meta(meta)?;
        crate::fsutil::write_checked(&path, Some(&scene.file_text()), &updated.checked_text(&path, &crate::draft::effective_styles(&self.manifest.styles))?)?;
        *scene = updated;
        self.sync_leaf_title(id, title)?;
        Ok(())
    }

    fn sync_leaf_title(&mut self, scene_id: &Slug, title: &str) -> Result<()> {
        let Some((ix, _)) = self.structure.position(scene_id) else { return Ok(()) };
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

    /// Change a scene's id: its file name, its metadata `id`, and every
    /// reference to it: the place in `structure.toml`, the scene's
    /// annotations file, findings' passages, and story records, scenes'
    /// times and sheets' `source_hashes` (`docs/design/file-formats/story-records.md`, "Ids").
    pub fn change_scene_id(&mut self, id: &Slug, new_id: &Slug) -> Result<()> {
        if id == new_id {
            return Ok(());
        }
        let related = Relations::read(self.root())?;
        if self.scene_id_taken(new_id) || related.reserved(RelatedKind::Scene, new_id) {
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
        let old_path = self.scene_path(id);
        let mut scene = self.scenes.get(id).ok_or_else(|| no_scene(id))?.clone();
        // The scene's own time may be relative to itself.
        let mut meta = plan.take_scene(id).unwrap_or_else(|| scene.meta().clone());
        meta.id = new_id.clone();
        scene.set_meta(meta)?;
        let path = self.scene_path(new_id);
        let text = scene.checked_text(&path, &crate::draft::effective_styles(&self.manifest.styles))?;
        crate::fsutil::write_checked(&path, None, &text)?;
        self.scenes.remove(id);
        self.scenes.insert(new_id.clone(), scene);
        if let Some(words) = self.words.remove(id) {
            self.words.insert(new_id.clone(), words);
        }
        if let Some(annotations) = self.annotations.remove(id) {
            self.annotations.insert(new_id.clone(), annotations);
        }
        if let Some(text) = self.annotation_files.remove(id) {
            self.annotation_files.insert(new_id.clone(), text);
        }
        self.mentions.remove_scene(id);
        self.update_scene_mentions(new_id);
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

    /// Whether a scene, a scene file (one that didn't load, say), or an
    /// entry in `structure.toml` whose file is gone already has this id.
    fn scene_id_taken(&self, id: &Slug) -> bool {
        self.scenes.contains_key(id) || self.scene_path(id).exists() || self.structure.position(id).is_some()
            || self.annotations_path(id).exists() || !self.findings_in(id).is_empty()
    }

    /// The section `id` and the leaf level to place a scene under it: either a
    /// container section with a direct leaf child level (e.g. `Chapter` above
    /// `Scene`), or a leaf section itself.
    pub(super) fn scene_holder(&self, id: &Slug) -> Result<(&Section, Option<Slug>)> {
        let section = self.structure.section(id).ok_or_else(|| no_section(id))?;
        if let Some(leaf) = self.levels().leaf_child(Some(&section.level)) {
            return Ok((section, Some(leaf.id.clone())));
        }
        if section.is_file(self.levels()) {
            return Ok((section, None));
        }
        Ok((section, Some(Slug::new("document").expect("valid slug"))))
    }

    /// Create a new leaf-level text file (both its `SceneFile` and its leaf
    /// `Section` in `structure.toml`) inside `parent` (`None` = top-level) at
    /// child position `index` (`None` = end). Returns the scene ID.
    pub fn create_leaf_item(
        &mut self,
        level: &Slug,
        title: &str,
        parent: Option<&Slug>,
        index: Option<usize>,
        prose: &str,
        fill: impl FnOnce(&mut SceneMeta),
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
        let id = self.create_unplaced_scene(title, prose, |meta| {
            meta.pov = pov;
            fill(meta);
        })?;
        let mut next = self.structure.clone();
        next.insert_leaf_section(level, title, parent, index, id.clone());
        self.set_structure(next)?;
        Ok(id)
    }

    /// Create an empty scene at the end of `chapter`, a section that holds
    /// leaf text files.
    pub fn create_scene(&mut self, chapter: &Slug, title: &str) -> Result<Slug> {
        let (_, leaf) = self.scene_holder(chapter)?;
        let len = if leaf.is_some() {
            self.structure.direct_children(Some(chapter)).len()
        } else {
            self.structure.section(chapter).map_or(0, |s| s.scenes.len())
        };
        self.create_scene_at(chapter, len, title)
    }

    /// Create an empty scene at `index` in `chapter`.
    pub fn create_scene_at(&mut self, chapter: &Slug, index: usize, title: &str) -> Result<Slug> {
        self.create_scene_with(chapter, index, title, "", |_| {})
    }

    /// Create a scene at `index` in `chapter` with `prose`, and its
    /// metadata (synopsis, status…) filled in by `fill`, in one write;
    /// for imports. The id comes from the title, as for
    /// [`Self::create_scene_at`]; `fill` can't change it.
    pub fn create_scene_with(
        &mut self,
        chapter: &Slug,
        index: usize,
        title: &str,
        prose: &str,
        fill: impl FnOnce(&mut SceneMeta),
    ) -> Result<Slug> {
        if self.structure.has_roles() {
            return self.create_document(SectionRole::Scene, title, Some(chapter), Some(index), prose, fill);
        }
        let leaf = self.scene_holder(chapter)?.1;
        if let Some(leaf_level) = leaf {
            if leaf_level.as_str() == "document" || self.levels().get(&leaf_level).is_none() {
                return self.new_document(title, Some(chapter), Some(index), None, prose, fill);
            }
            return self.create_leaf_item(&leaf_level, title, Some(chapter), Some(index), prose, fill);
        }
        let pov = self.initial_pov(chapter, None);
        let id = self.create_unplaced_scene(title, prose, |meta| { meta.pov = pov; fill(meta); })?;
        let scenes = &mut self.structure.section_mut(chapter).expect("checked").scenes;
        scenes.insert(index.min(scenes.len()), id.clone());
        self.save_structure()?;
        Ok(id)
    }

    /// Create a scene that is in no section, as [`Self::create_scene_with`].
    pub(super) fn create_unplaced_scene(
        &mut self,
        title: &str,
        prose: &str,
        fill: impl FnOnce(&mut SceneMeta),
    ) -> Result<Slug> {
        let base = Slug::from_title(title).unwrap_or_else(|| Slug::new("scene").expect("valid"));
        // A stray annotations file would otherwise be taken for the new scene's.
        let related = Relations::read(self.root())?;
        let id = Slug::unique(base, |s| {
            related.reserved(RelatedKind::Scene, s) || self.scene_id_taken(s) || self.annotations_path(s).exists() || self.reviews_path(s).exists()
        });
        let mut meta = SceneMeta::new(id.clone(), title);
        fill(&mut meta);
        meta.id = id.clone();
        if meta.template.is_some() { self.ensure_format(crate::manifest::TEMPLATE_FORMAT)?; }
        let scene = SceneFile::new(meta, prose)?;
        self.ensure_draft_format(prose)?;
        let path = self.scene_path(&id);
        let text = scene.checked_text(&path, &crate::draft::effective_styles(&self.manifest.styles))?;
        crate::fsutil::write_checked(&path, None, &text)?;
        self.scenes.insert(id.clone(), scene);
        self.words.insert(id.clone(), crate::text::word_count(prose));
        self.update_scene_mentions(&id);
        Ok(id)
    }

    /// Delete a scene's file and its annotations file, and remove it from
    /// the manuscript (also removing its leaf section). Findings' passages in
    /// it are orphaned.
    ///
    /// The files are gone from the folder but not from history: callers
    /// commit a snapshot first, so the scene can be restored.
    pub fn delete_scene(&mut self, id: &Slug) -> Result<()> {
        let path = self.scene_path(id);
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
        self.scenes.remove(id);
        self.words.remove(id);
        self.mentions.remove_scene(id);
        self.annotations.remove(id);
        self.annotation_files.remove(id);
        self.replace_scene_passages(id);
        remove_file_if_exists(&self.annotations_path(id))?;
        remove_file_if_exists(&path)
    }

    // ---- Scene metadata -------------------------------------------------

    /// Replace a scene's metadata (title, pov, status, synopsis, goal…)
    /// and write it, keeping the prose as last saved. `meta.id` must not
    /// change. Fails with [`Error::ChangedOnDisk`] like
    /// [`Self::save_scene_prose`].
    pub fn set_scene_meta(&mut self, meta: SceneMeta) -> Result<()> {
        let id = meta.id.clone();
        let scene = self.scenes.get(&id).ok_or_else(|| no_scene(&id))?;
        if scene.meta() == &meta {
            return Ok(());
        }
        if meta.title.trim().is_empty() {
            return Err(Error::Invalid("a scene needs a title".into()));
        }
        self.check_unchanged_on_disk(&id)?;
        if meta.template.is_some() { self.ensure_format(crate::manifest::TEMPLATE_FORMAT)?; }
        let path = self.scene_path(&id);
        let scene = self.scenes.get_mut(&id).expect("checked");
        let title = meta.title.clone();
        let mut updated = scene.clone();
        updated.set_meta(meta)?;
        crate::fsutil::write_checked(&path, Some(&scene.file_text()), &updated.checked_text(&path, &crate::draft::effective_styles(&self.manifest.styles))?)?;
        *scene = updated;
        self.sync_leaf_title(&id, &title)?;
        Ok(())
    }

    // ---- Statistics -----------------------------------------------------

    /// Words in one scene, as last loaded or saved.
    pub fn scene_word_count(&self, id: &Slug) -> usize {
        self.words.get(id).copied().unwrap_or(0)
    }

    /// Words in all included (non-excluded) placed documents.
    pub fn manuscript_word_count(&self) -> usize {
        self.structure.included_scenes().into_iter().map(|s| self.scene_word_count(s)).sum()
    }
}
