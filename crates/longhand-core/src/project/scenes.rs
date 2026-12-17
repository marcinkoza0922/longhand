//! Scenes: creating, saving, renaming, moving and deleting them, their
//! metadata, and their word counts. The chapters that order them are in
//! [`super::sections`].

use std::fs;
use std::path::{Path, PathBuf};

use super::{
    Problem, StoryTarget, check_file_unchanged, files_with_extension, no_scene, remove_file_if_exists,
};
use crate::fsutil::{read_to_string, write_atomic};
use crate::scene::{SCENES_DIR, SceneFile, SceneMeta};
use crate::structure::Section;
use crate::structure::moves::no_section;
use crate::{Error, Project, Result, Slug};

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
        self.check_unchanged_on_disk(id)?;
        self.overwrite_scene_prose(id, prose)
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
        self.ensure_draft_format(updated.prose())?;
        let path = self.scene_path(id);
        let scene = self.scenes.get_mut(id).ok_or_else(|| no_scene(id))?;
        // Memory changes only once the file has: after a failed write, the
        // next save must see that the prose still isn't on disk.
        write_atomic(&path, updated.to_text().as_bytes())?;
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
        let (scene, wrong_id) = parse_scene(id, &path, &text)?;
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
    /// wrote. A missing file is not a conflict: saving recreates it.
    pub(super) fn check_unchanged_on_disk(&self, id: &Slug) -> Result<()> {
        let scene = self.scenes.get(id).ok_or_else(|| no_scene(id))?;
        check_file_unchanged(&self.scene_path(id), &scene.to_text())
    }

    /// Change a scene's title. Its id, and so its file name, stay the same.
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
        write_atomic(&path, updated.to_text().as_bytes())?;
        *scene = updated;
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
        if self.scene_id_taken(new_id) {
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
        let mut plan = self.plan_retarget(&StoryTarget::Scene(id.clone()), new_id);
        self.check_retarget(&plan)?;
        let old_path = self.scene_path(id);
        let mut scene = self.scenes.remove(id).ok_or_else(|| no_scene(id))?;
        // The scene's own time may be relative to itself.
        let mut meta = plan.take_scene(id).unwrap_or_else(|| scene.meta().clone());
        meta.id = new_id.clone();
        scene.set_meta(meta)?;
        if let Err(e) = write_atomic(&self.scene_path(new_id), scene.to_text().as_bytes()) {
            self.scenes.insert(id.clone(), scene);
            return Err(e);
        }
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
        fs::remove_file(&old_path).map_err(|e| Error::io(&old_path, e))?;
        self.apply_retarget(plan).map(|_| ())
    }

    /// Whether a scene, a scene file (one that didn't load, say), or an
    /// entry in `structure.toml` whose file is gone already has this id.
    fn scene_id_taken(&self, id: &Slug) -> bool {
        self.scenes.contains_key(id) || self.scene_path(id).exists() || self.structure.position(id).is_some()
    }

    /// The section `id`, if scenes can be put in it: one of the lowest level.
    fn scene_holder(&self, id: &Slug) -> Result<&Section> {
        let section = self.structure.section(id).ok_or_else(|| no_section(id))?;
        if !self.levels().is_lowest(&section.level) {
            let (title, lowest) = (&section.title, self.levels().lowest_under(&section.level).lower());
            return Err(Error::Invalid(format!("“{title}” can't hold scenes itself; they go in a {lowest}")));
        }
        Ok(section)
    }

    /// Create an empty scene at the end of `chapter`, a section of the
    /// lowest level.
    pub fn create_scene(&mut self, chapter: &Slug, title: &str) -> Result<Slug> {
        let len = self.scene_holder(chapter)?.scenes.len();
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
        self.scene_holder(chapter)?;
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
        let id = Slug::unique(base, |s| {
            self.scene_id_taken(s) || self.annotations_path(s).exists() || self.reviews_path(s).exists()
        });
        let mut meta = SceneMeta::new(id.clone(), title);
        fill(&mut meta);
        meta.id = id.clone();
        if !meta.custom.is_empty() { self.ensure_format(crate::manifest::FORMAT_VERSION)?; }
        else if meta.template.is_some() { self.ensure_format(crate::manifest::TEMPLATE_FORMAT)?; }
        let scene = SceneFile::new(meta, prose)?;
        self.ensure_draft_format(prose)?;
        write_atomic(&self.scene_path(&id), scene.to_text().as_bytes())?;
        self.scenes.insert(id.clone(), scene);
        self.words.insert(id.clone(), crate::text::word_count(prose));
        self.update_scene_mentions(&id);
        Ok(id)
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
    pub fn plan_scene_placement(&self, id: &Slug, target: Option<(&Slug, usize)>) -> Result<crate::structure::Structure> {
        if !self.scenes.contains_key(id) {
            return Err(no_scene(id));
        }
        if let Some((chapter, _)) = target {
            self.scene_holder(chapter)?;
        }
        let mut structure = self.structure.clone();
        structure.unplace(id);
        if let Some((chapter, index)) = target {
            let scenes = &mut structure.section_mut(chapter).expect("checked").scenes;
            scenes.insert(index.min(scenes.len()), id.clone());
        }
        Ok(structure)
    }

    /// Delete a scene's file and its annotations file, and remove it from
    /// the manuscript. Findings' passages in it are orphaned.
    ///
    /// The files are gone from the folder but not from history: callers
    /// commit a snapshot first, so the scene can be restored.
    pub fn delete_scene(&mut self, id: &Slug) -> Result<()> {
        let path = self.scene_path(id);
        if self.structure.unplace(id) {
            self.save_structure()?;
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
        if !meta.custom.is_empty() { self.ensure_format(crate::manifest::FORMAT_VERSION)?; }
        else if meta.template.is_some() { self.ensure_format(crate::manifest::TEMPLATE_FORMAT)?; }
        let path = self.scene_path(&id);
        let scene = self.scenes.get_mut(&id).expect("checked");
        let mut updated = scene.clone();
        updated.set_meta(meta)?;
        write_atomic(&path, updated.to_text().as_bytes())?;
        *scene = updated;
        Ok(())
    }

    // ---- Statistics -----------------------------------------------------

    /// Words in one scene, as last loaded or saved.
    pub fn scene_word_count(&self, id: &Slug) -> usize {
        self.words.get(id).copied().unwrap_or(0)
    }

    /// Words in all placed scenes.
    pub fn manuscript_word_count(&self) -> usize {
        self.structure.scenes().map(|s| self.scene_word_count(s)).sum()
    }

    // ---- Loading --------------------------------------------------------

    pub(super) fn load_scenes(&mut self, problems: &mut Vec<Problem>) {
        let dir = self.root.join(SCENES_DIR);
        let files = files_with_extension(&dir, "html", problems);
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get).min(8);
        if files.len() < 16 || threads <= 1 {
            for (id, path) in files {
                match read_to_string(&path).and_then(|text| parse_scene(&id, &path, &text)) {
                    Ok((scene, wrong_id)) => {
                        problems.extend(wrong_id);
                        self.words.insert(id.clone(), crate::text::word_count(scene.prose()));
                        self.scenes.insert(id, scene);
                    }
                    Err(e) => problems.push(Problem { path, message: e.to_string() }),
                }
            }
            return;
        }
        let chunk_size = files.len().div_ceil(threads);
        let chunks: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = files
                .chunks(chunk_size)
                .map(|chunk| {
                    scope.spawn(move || {
                        let mut loaded = Vec::with_capacity(chunk.len());
                        let mut chunk_problems = Vec::new();
                        for (id, path) in chunk {
                            match read_to_string(path).and_then(|text| parse_scene(id, path, &text)) {
                                Ok((scene, wrong_id)) => {
                                    chunk_problems.extend(wrong_id);
                                    let words = crate::text::word_count(scene.prose());
                                    loaded.push((id.clone(), scene, words));
                                }
                                Err(e) => chunk_problems.push(Problem { path: path.clone(), message: e.to_string() }),
                            }
                        }
                        (loaded, chunk_problems)
                    })
                })
                .collect();
            handles.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        for (loaded, chunk_problems) in chunks {
            problems.extend(chunk_problems);
            for (id, scene, words) in loaded {
                self.words.insert(id.clone(), words);
                self.scenes.insert(id, scene);
            }
        }
    }
}

/// Parse the scene file of `id`. The file name decides the id: later code
/// finds the scene's file by the one in its metadata, so another id in the
/// metadata is corrected there, and reported as the problem returned.
/// The file keeps it until the scene's details are next written.
pub(super) fn parse_scene(id: &Slug, path: &Path, text: &str) -> Result<(SceneFile, Option<Problem>)> {
    let mut scene = SceneFile::parse(path, text, || SceneMeta::new(id.clone(), id.to_string()))?;
    if &scene.meta().id == id {
        return Ok((scene, None));
    }
    let message = format!("metadata id {} doesn't match the file name; using {id}", scene.meta().id);
    scene.correct_meta(|meta| meta.id = id.clone());
    Ok((scene, Some(Problem { path: path.to_path_buf(), message })))
}
