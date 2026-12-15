//! Scenes, and the chapters that order them: creating, saving, renaming,
//! moving and deleting them, their frontmatter, and their word counts.

use std::fs;
use std::path::{Path, PathBuf};

use super::{
    Problem, StoryTarget, check_file_unchanged, markdown_files, no_chapter, no_scene, remove_file_if_exists, write_toml,
};
use crate::fsutil::{read_to_string, write_atomic};
use crate::scene::{SCENES_DIR, SceneFile, SceneMeta};
use crate::structure::{Chapter, STRUCTURE_FILE};
use crate::{Error, Project, Result, Slug};

impl Project {
    // ---- Scenes ---------------------------------------------------------

    pub fn scene_path(&self, id: &Slug) -> PathBuf {
        self.root.join(SCENES_DIR).join(format!("{id}.md"))
    }

    pub fn scene(&self, id: &Slug) -> Option<&SceneFile> {
        self.scenes.get(id)
    }

    pub fn scenes(&self) -> impl Iterator<Item = (&Slug, &SceneFile)> {
        self.scenes.iter()
    }

    /// Scenes that have a file but aren't placed in any chapter.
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
        let path = self.scene_path(id);
        let scene = self.scenes.get_mut(id).ok_or_else(|| no_scene(id))?;
        // Memory changes only once the file has: after a failed write, the
        // next save must see that the prose still isn't on disk.
        let mut updated = scene.clone();
        updated.set_prose(prose);
        write_atomic(&path, updated.to_text().as_bytes())?;
        if let Some(annotations) = self.annotations.get_mut(id) {
            annotations.reanchor(scene.prose());
            annotations.attach(prose);
        }
        *scene = updated;
        self.replace_scene_passages(id);
        self.words.insert(id.clone(), crate::text::word_count(prose));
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

    /// Change a scene's id: its file name, its frontmatter `id`, and every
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
        if let Some(slot) = placed.and_then(|(c, s)| self.structure.chapters.get_mut(c)?.scenes.get_mut(s)) {
            *slot = new_id.clone();
            self.save_structure()?;
        }
        let (old_notes, new_notes) = (self.annotations_path(id), self.annotations_path(new_id));
        if old_notes.exists() {
            fs::rename(&old_notes, &new_notes).map_err(|e| Error::io(&old_notes, e))?;
        }
        fs::remove_file(&old_path).map_err(|e| Error::io(&old_path, e))?;
        self.apply_retarget(plan).map(|_| ())
    }

    /// Whether a scene, a scene file (one that didn't load, say), or an
    /// entry in `structure.toml` whose file is gone already has this id.
    fn scene_id_taken(&self, id: &Slug) -> bool {
        self.scenes.contains_key(id) || self.scene_path(id).exists() || self.structure.position(id).is_some()
    }

    /// Create an empty scene at the end of `chapter`.
    pub fn create_scene(&mut self, chapter: &Slug, title: &str) -> Result<Slug> {
        let len = self.structure.chapter(chapter).map(|c| c.scenes.len());
        let len = len.ok_or_else(|| Error::Invalid(format!("no chapter {chapter}")))?;
        self.create_scene_at(chapter, len, title)
    }

    /// Create an empty scene at `index` in `chapter`.
    pub fn create_scene_at(&mut self, chapter: &Slug, index: usize, title: &str) -> Result<Slug> {
        self.create_scene_with(chapter, index, title, "", |_| {})
    }

    /// Create a scene at `index` in `chapter` with `prose`, and its
    /// frontmatter (synopsis, status…) filled in by `fill`, in one write;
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
        if self.structure.chapter(chapter).is_none() {
            return Err(Error::Invalid(format!("no chapter {chapter}")));
        }
        let base = Slug::from_title(title).unwrap_or_else(|| Slug::new("scene").expect("valid"));
        // A stray annotations file would otherwise be taken for the new scene's.
        let id = Slug::unique(base, |s| self.scene_id_taken(s) || self.annotations_path(s).exists());
        let mut meta = SceneMeta::new(id.clone(), title);
        fill(&mut meta);
        meta.id = id.clone();
        let scene = SceneFile::new(meta, prose)?;
        write_atomic(&self.scene_path(&id), scene.to_text().as_bytes())?;
        self.scenes.insert(id.clone(), scene);
        self.words.insert(id.clone(), crate::text::word_count(prose));
        self.update_scene_mentions(&id);
        let scenes = &mut self.structure.chapter_mut(chapter).expect("checked").scenes;
        scenes.insert(index.min(scenes.len()), id.clone());
        self.save_structure()?;
        Ok(id)
    }

    /// Move a scene one step in reading order (see [`Structure::step_scene`]).
    pub fn step_scene(&mut self, id: &Slug, up: bool) -> Result<bool> {
        if !self.scenes.contains_key(id) && self.structure.position(id).is_none() {
            return Err(no_scene(id));
        }
        let moved = self.structure.step_scene(id, up);
        if moved {
            self.save_structure()?;
        }
        Ok(moved)
    }

    /// Place a scene at `index` in `chapter`, or take it out of the
    /// manuscript (keeping its file) with `None`.
    pub fn place_scene(&mut self, id: &Slug, target: Option<(&Slug, usize)>) -> Result<()> {
        if !self.scenes.contains_key(id) {
            return Err(no_scene(id));
        }
        if let Some((chapter, _)) = target
            && self.structure.chapter(chapter).is_none()
        {
            return Err(Error::Invalid(format!("no chapter {chapter}")));
        }
        self.structure.unplace(id);
        if let Some((chapter, index)) = target {
            let scenes = &mut self.structure.chapter_mut(chapter).expect("checked").scenes;
            scenes.insert(index.min(scenes.len()), id.clone());
        }
        self.save_structure()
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

    // ---- Chapters -------------------------------------------------------

    /// Add an empty chapter at the end of the manuscript.
    pub fn create_chapter(&mut self, title: &str) -> Result<Slug> {
        self.create_chapter_at(self.structure.chapters.len(), title)
    }

    /// Add an empty chapter at `index`.
    pub fn create_chapter_at(&mut self, index: usize, title: &str) -> Result<Slug> {
        let base = Slug::from_title(title).unwrap_or_else(|| Slug::new("chapter").expect("valid"));
        let id = Slug::unique(base, |s| self.structure.chapter(s).is_some());
        let chapter = Chapter { id: id.clone(), title: title.to_owned(), scenes: Vec::new() };
        let index = index.min(self.structure.chapters.len());
        self.structure.chapters.insert(index, chapter);
        self.save_structure()?;
        Ok(id)
    }

    pub fn rename_chapter(&mut self, id: &Slug, title: &str) -> Result<()> {
        let title = title.trim();
        if title.is_empty() {
            return Err(Error::Invalid("a chapter needs a title".into()));
        }
        let chapter = self.structure.chapter_mut(id).ok_or_else(|| no_chapter(id))?;
        chapter.title = title.to_owned();
        self.save_structure()
    }

    pub fn change_chapter_id(&mut self, id: &Slug, new_id: &Slug) -> Result<()> {
        if id == new_id {
            return Ok(());
        }
        if self.structure.chapter(new_id).is_some() {
            return Err(Error::Invalid(format!("a chapter with the id {new_id} already exists")));
        }
        let chapter = self.structure.chapter_mut(id).ok_or_else(|| no_chapter(id))?;
        chapter.id = new_id.clone();
        self.save_structure()
    }

    pub fn step_chapter(&mut self, id: &Slug, up: bool) -> Result<bool> {
        if self.structure.chapter(id).is_none() {
            return Err(no_chapter(id));
        }
        let moved = self.structure.step_chapter(id, up);
        if moved {
            self.save_structure()?;
        }
        Ok(moved)
    }

    /// Remove a chapter. Its scenes are kept, as unplaced scenes; returns them.
    pub fn delete_chapter(&mut self, id: &Slug) -> Result<Vec<Slug>> {
        let ix = self.structure.chapter_index(id).ok_or_else(|| no_chapter(id))?;
        let chapter = self.structure.chapters.remove(ix);
        self.save_structure()?;
        Ok(chapter.scenes)
    }

    pub fn save_structure(&self) -> Result<()> {
        self.structure.validate()?;
        write_toml(&self.root.join(STRUCTURE_FILE), &self.structure, "structure")
    }

    // ---- Scene metadata -------------------------------------------------

    /// Replace a scene's frontmatter (title, pov, status, synopsis, goal…)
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

    /// Words in a chapter's scenes.
    pub fn chapter_word_count(&self, id: &Slug) -> usize {
        self.structure.chapter(id).map(|c| c.scenes.iter().map(|s| self.scene_word_count(s)).sum()).unwrap_or(0)
    }

    /// Words in all placed scenes.
    pub fn manuscript_word_count(&self) -> usize {
        self.structure.scenes().map(|s| self.scene_word_count(s)).sum()
    }

    // ---- Loading --------------------------------------------------------

    pub(super) fn load_scenes(&mut self, problems: &mut Vec<Problem>) {
        let dir = self.root.join(SCENES_DIR);
        for (id, path) in markdown_files(&dir, problems) {
            match read_to_string(&path).and_then(|text| parse_scene(&id, &path, &text)) {
                Ok((scene, wrong_id)) => {
                    problems.extend(wrong_id);
                    self.words.insert(id.clone(), crate::text::word_count(scene.prose()));
                    self.scenes.insert(id, scene);
                }
                Err(e) => problems.push(Problem { path, message: e.to_string() }),
            }
        }
    }
}

/// Parse the scene file of `id`. The file name decides the id: later code
/// finds the scene's file by the one in its metadata, so another id in the
/// frontmatter is corrected there, and reported as the problem returned.
/// The file keeps it until the scene's details are next written.
pub(super) fn parse_scene(id: &Slug, path: &Path, text: &str) -> Result<(SceneFile, Option<Problem>)> {
    let mut scene = SceneFile::parse(path, text, || SceneMeta::new(id.clone(), id.to_string()))?;
    if &scene.meta().id == id {
        return Ok((scene, None));
    }
    let message = format!("frontmatter id {} doesn't match the file name; using {id}", scene.meta().id);
    scene.correct_meta(|meta| meta.id = id.clone());
    Ok((scene, Some(Problem { path: path.to_path_buf(), message })))
}
