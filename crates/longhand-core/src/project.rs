//! A Longhand project: a folder with a `longhand.toml` manifest.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::annotation::{ANNOTATIONS_DIR, SceneAnnotations};
use crate::entity::{self, EntityFile, EntityMeta, EntityType, FieldDef, FieldKind, Provenance, Reference};
use crate::fsutil::{read_to_string, write_atomic};
use crate::mentions::{Linker, MentionIndex};
use crate::manifest::{FORMAT_VERSION, MANIFEST_FILE, Manifest};
use crate::scene::{SCENES_DIR, SceneFile, SceneMeta};
use crate::structure::{Chapter, STRUCTURE_FILE, Structure};
use crate::vcs::Vcs;
use crate::{Error, Result, Slug};

/// Folders every new project starts with.
const SCAFFOLD_DIRS: &[&str] = &[
    SCENES_DIR,
    entity::TYPES_DIR,
    "timeline/calendars",
    "timeline/events",
    "knowledge",
    "threads",
    ANNOTATIONS_DIR,
    crate::proposal::PROPOSALS_DIR,
    "notes",
    "research",
    "stats",
];

/// Something wrong with a file that didn't stop the project from opening.
///
/// A broken file is skipped and reported, never rewritten, so a typo in one
/// scene's frontmatter can't cost the writer anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub path: PathBuf,
    pub message: String,
}

#[derive(Debug)]
pub struct Project {
    root: PathBuf,
    pub manifest: Manifest,
    pub structure: Structure,
    scenes: BTreeMap<Slug, SceneFile>,
    entity_types: Vec<(Slug, EntityType)>,
    /// Entities by id. Ids are unique across all types.
    entities: BTreeMap<Slug, EntityFile>,
    /// Word counts of all scenes, as last loaded or saved.
    words: BTreeMap<Slug, usize>,
    /// Finds entity names; rebuilt whenever names, aliases or ids change.
    linker: Linker,
    /// Mentions in the prose of every scene, as last loaded or saved.
    mentions: MentionIndex,
    /// Every scene's annotations, attached to its prose as last loaded or
    /// saved. A scene without any has no entry.
    annotations: BTreeMap<Slug, SceneAnnotations>,
    /// Each annotations file as last read or written, to tell whether it
    /// changed on disk since.
    annotation_files: BTreeMap<Slug, String>,
    pub problems: Vec<Problem>,
    /// What [`Self::refresh`] last saw of each file.
    disk: refresh::DiskCache,
    /// Calendars, events, facts and threads.
    story: story::StoryStore,
}

impl Project {
    /// Create a new project in `dir`, which must not exist or must be empty.
    /// The project starts with one chapter containing one empty scene.
    pub fn create(dir: impl AsRef<Path>, title: impl Into<String>) -> Result<Self> {
        let root = dir.as_ref().to_path_buf();
        if root.exists() {
            let mut entries = fs::read_dir(&root).map_err(|e| Error::io(&root, e))?;
            if entries.next().is_some() {
                return Err(Error::AlreadyExists(root));
            }
        }
        for sub in SCAFFOLD_DIRS {
            let path = root.join(sub);
            fs::create_dir_all(&path).map_err(|e| Error::io(&path, e))?;
        }
        for (id, text) in entity::DEFAULT_TYPES {
            write_atomic(&root.join(entity::TYPES_DIR).join(format!("{id}.toml")), text.as_bytes())?;
        }

        let manifest = Manifest::new(title);
        write_toml(&root.join(MANIFEST_FILE), &manifest, "manifest")?;
        write_toml(&root.join(STRUCTURE_FILE), &Structure::default(), "structure")?;

        let mut project = Self::open(&root)?;
        let chapter = project.create_chapter("Chapter 1")?;
        project.create_scene(&chapter, "Untitled scene")?;

        let mut vcs = Vcs::open_or_init(&root)?;
        let author = vcs.author(&project.manifest.author);
        vcs.commit_all(None, &author, &project.manifest.versioning)?;
        Ok(project)
    }

    /// Open a project from its folder or from its `longhand.toml`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let root = if path.file_name().is_some_and(|n| n == MANIFEST_FILE) {
            path.parent().unwrap_or(Path::new(".")).to_path_buf()
        } else {
            path.to_path_buf()
        };
        let manifest_path = root.join(MANIFEST_FILE);
        if !manifest_path.is_file() {
            return Err(Error::NotAProject(root));
        }
        let manifest: Manifest = read_toml(&manifest_path)?;
        if manifest.format > FORMAT_VERSION {
            return Err(Error::Invalid(format!(
                "this project uses format {}, but this version of Longhand only understands up to {FORMAT_VERSION}; please update Longhand",
                manifest.format
            )));
        }

        let mut problems = Vec::new();
        let structure_path = root.join(STRUCTURE_FILE);
        let structure = if structure_path.is_file() {
            read_toml::<Structure>(&structure_path)?
        } else {
            Structure::default()
        };
        structure.validate().map_err(|e| Error::parse(&structure_path, e))?;

        let mut project = Self {
            root,
            manifest,
            structure,
            scenes: BTreeMap::new(),
            entity_types: Vec::new(),
            entities: BTreeMap::new(),
            words: BTreeMap::new(),
            linker: Linker::default(),
            mentions: MentionIndex::default(),
            annotations: BTreeMap::new(),
            annotation_files: BTreeMap::new(),
            problems: Vec::new(),
            disk: Default::default(),
            story: Default::default(),
        };
        project.load_scenes(&mut problems);
        project.load_bible(&mut problems);
        project.load_annotations(&mut problems);
        project.load_story(&mut problems);
        for scene in project.structure.scenes() {
            if !project.scenes.contains_key(scene) {
                problems.push(Problem {
                    path: project.scene_path(scene),
                    message: format!("structure.toml lists scene {scene}, but its file is missing or unreadable"),
                });
            }
        }
        // AGENTS.md, CLAUDE.md and .mcp.json: written if missing or out of
        // date (`docs/design/agents/milestone-5.md`, "Generated files"),
        // so new projects get them too.
        problems.extend(crate::generated::update_agent_files(&project.root));
        project.problems = problems;
        project.rebuild_calendars();
        project.rebuild_mentions();
        Ok(project)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn title(&self) -> &str {
        &self.manifest.title
    }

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
    /// valid; the annotations file isn't written. The app, which knows the
    /// exact ranges, calls [`Self::set_annotations`] right after.
    pub fn overwrite_scene_prose(&mut self, id: &Slug, prose: &str) -> Result<()> {
        let path = self.scene_path(id);
        let scene = self.scenes.get_mut(id).ok_or_else(|| no_scene(id))?;
        if let Some(annotations) = self.annotations.get_mut(id) {
            annotations.reanchor(scene.prose());
            annotations.attach(prose);
        }
        scene.set_prose(prose);
        write_atomic(&path, scene.to_text().as_bytes())?;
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
        let fallback = (id.clone(), id.to_string());
        let scene = SceneFile::parse(&path, &text, || SceneMeta::new(fallback.0, fallback.1))?;
        self.words.insert(id.clone(), crate::text::word_count(scene.prose()));
        self.scenes.insert(id.clone(), scene);
        let notes = self.annotations_path(id);
        self.problems.retain(|p| p.path != notes);
        let mut problems = Vec::new();
        self.load_scene_annotations(id, &mut problems);
        self.problems.extend(problems);
        self.update_scene_mentions(id);
        Ok(())
    }

    /// Fail if the scene's file no longer holds what Longhand last read or
    /// wrote. A missing file is not a conflict: saving recreates it.
    fn check_unchanged_on_disk(&self, id: &Slug) -> Result<()> {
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
        let mut meta = scene.meta().clone();
        meta.title = title.to_owned();
        scene.set_meta(meta)?;
        write_atomic(&path, scene.to_text().as_bytes())
    }

    /// Change a scene's id: its file name, its frontmatter `id`, and every
    /// reference to it: the place in `structure.toml`, the scene's
    /// annotations file, and story records, scenes' times and sheets'
    /// `source_hashes` (`docs/design/file-formats/story-records.md`, "Ids").
    pub fn change_scene_id(&mut self, id: &Slug, new_id: &Slug) -> Result<()> {
        if id == new_id {
            return Ok(());
        }
        if self.scenes.contains_key(new_id) || self.scene_path(new_id).exists() {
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
        if let Some((c, s)) = self.structure.position(id) {
            self.structure.chapters[c].scenes[s] = new_id.clone();
            self.save_structure()?;
        }
        let (old_notes, new_notes) = (self.annotations_path(id), self.annotations_path(new_id));
        if old_notes.exists() {
            fs::rename(&old_notes, &new_notes).map_err(|e| Error::io(&old_notes, e))?;
        }
        fs::remove_file(&old_path).map_err(|e| Error::io(&old_path, e))?;
        self.apply_retarget(plan).map(|_| ())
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
        let id = Slug::unique(base, |s| {
            self.scenes.contains_key(s) || self.scene_path(s).exists() || self.annotations_path(s).exists()
        });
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
    /// the manuscript.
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

    // ---- Bible ----------------------------------------------------------

    /// Entity types, sorted by name.
    pub fn entity_types(&self) -> impl Iterator<Item = (&Slug, &EntityType)> {
        self.entity_types.iter().map(|(id, ty)| (id, ty))
    }

    /// Entities of one type, sorted by name.
    pub fn entities_of(&self, kind: &Slug) -> Vec<&EntityFile> {
        let mut out: Vec<_> = self.entities.values().filter(|e| &e.meta().kind == kind).collect();
        out.sort_by_key(|e| e.meta().name.to_lowercase());
        out
    }

    pub fn entity(&self, id: &Slug) -> Option<&EntityFile> {
        self.entities.get(id)
    }

    /// All entities, by id.
    pub fn entities(&self) -> impl Iterator<Item = (&Slug, &EntityFile)> {
        self.entities.iter()
    }

    pub fn entity_type(&self, id: &Slug) -> Option<&EntityType> {
        self.entity_types.iter().find(|(t, _)| t == id).map(|(_, ty)| ty)
    }

    /// `bible/types/<id>.toml`.
    pub fn entity_type_path(&self, id: &Slug) -> PathBuf {
        self.root.join(entity::TYPES_DIR).join(format!("{id}.toml"))
    }

    /// `bible/<plural>/<id>.md`, if the entity and its type exist.
    pub fn entity_path(&self, id: &Slug) -> Option<PathBuf> {
        let entity = self.entities.get(id)?;
        let ty = self.entity_type(&entity.meta().kind)?;
        Some(self.sheet_path(&ty.plural, id))
    }

    /// Create an entity of type `kind` named `name`, with an id derived from
    /// the name (unique across all entities). Written as `human`.
    pub fn create_entity(&mut self, kind: &Slug, name: &str) -> Result<Slug> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("an entity needs a name".into()));
        }
        let plural = self.entity_type(kind).ok_or_else(|| no_type(kind))?.plural.clone();
        let base = Slug::from_title(name).unwrap_or_else(|| Slug::new("entity").expect("valid"));
        let id = Slug::unique(base, |s| self.entity_id_taken(s));
        let entity = EntityFile::new(EntityMeta::new(id.clone(), kind.clone(), name), "")?;
        write_atomic(&self.sheet_path(&plural, &id), entity.to_text().as_bytes())?;
        self.entities.insert(id.clone(), entity);
        self.rebuild_mentions();
        Ok(id)
    }

    /// Replace an entity's metadata and prose and write its file; a no-op if
    /// nothing changed. `meta.id` and `meta.kind` must not change (use
    /// [`Self::change_entity_id`]). If anything changed and the entity was
    /// `agent`, it becomes `human` (`docs/design/file-formats/provenance.md`).
    ///
    /// Fails with [`Error::ChangedOnDisk`] if the file changed on disk since
    /// it was read or written; nothing is written then.
    pub fn save_entity(&mut self, meta: EntityMeta, prose: &str) -> Result<()> {
        let entity = self.entities.get(&meta.id).ok_or_else(|| no_entity(&meta.id))?;
        if entity.meta() == &meta && entity.prose() == prose {
            return Ok(());
        }
        self.check_entity_unchanged_on_disk(&meta.id)?;
        self.overwrite_entity(meta, prose)
    }

    /// Like [`Self::save_entity`], but writes even if the file changed on disk.
    pub fn overwrite_entity(&mut self, mut meta: EntityMeta, prose: &str) -> Result<()> {
        let id = meta.id.clone();
        let path = self.entity_path(&id).ok_or_else(|| no_entity(&id))?;
        let entity = self.entities.get_mut(&id).expect("entity_path checked");
        let old = entity.meta();
        if old.kind != meta.kind {
            return Err(Error::Invalid(format!("{id} is a {}; an entity's type can't be changed", old.kind)));
        }
        let changed = old != &meta || entity.prose() != prose;
        if changed && old.provenance == Provenance::Agent && meta.provenance == Provenance::Agent {
            meta.provenance = Provenance::Human;
        }
        let names_changed = old.name != meta.name || old.aliases != meta.aliases;
        let mut updated = entity.clone();
        updated.set_meta(meta)?;
        updated.set_prose(prose);
        write_atomic(&path, updated.to_text().as_bytes())?;
        *entity = updated;
        if names_changed {
            self.rebuild_mentions();
        }
        Ok(())
    }

    /// Read an entity from disk again, replacing what's in memory.
    pub fn reload_entity(&mut self, id: &Slug) -> Result<()> {
        let path = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        let kind = self.entities[id].meta().kind.clone();
        let text = read_to_string(&path)?;
        let entity = EntityFile::parse(&path, &text, || EntityMeta::new(id.clone(), kind.clone(), id.to_string()))?;
        if &entity.meta().id != id || entity.meta().kind != kind {
            return Err(Error::parse(
                &path,
                format!("the frontmatter must keep id {id} and type {kind}; change them from Longhand instead"),
            ));
        }
        let old = self.entities.insert(id.clone(), entity).expect("checked");
        let new = self.entities[id].meta();
        if old.meta().name != new.name || old.meta().aliases != new.aliases {
            self.rebuild_mentions();
        }
        Ok(())
    }

    /// Set an entity's provenance (e.g. mark it confirmed) without counting
    /// as an edit.
    pub fn set_entity_provenance(&mut self, id: &Slug, provenance: Provenance) -> Result<()> {
        let path = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        if self.entities[id].meta().provenance == provenance {
            return Ok(());
        }
        self.check_entity_unchanged_on_disk(id)?;
        let entity = self.entities.get_mut(id).expect("checked");
        let mut meta = entity.meta().clone();
        meta.provenance = provenance;
        let mut updated = entity.clone();
        updated.set_meta(meta)?;
        write_atomic(&path, updated.to_text().as_bytes())?;
        *entity = updated;
        Ok(())
    }

    /// Change an entity's id: its file name, frontmatter `id`, every
    /// [`Reference`] to it (scene `pov`, `ref` fields of other entities),
    /// every `link` annotation to it, and story records' references
    /// (events' `participants` and `location`, facts' `who` and `source`).
    /// Returns how many references were updated: each [`Reference`] and
    /// [`StoryReference`] (link annotations not counted).
    pub fn change_entity_id(&mut self, id: &Slug, new_id: &Slug) -> Result<usize> {
        let old_path = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        if id == new_id {
            return Ok(0);
        }
        if self.entity_id_taken(new_id) {
            return Err(Error::Invalid(format!("an entity with the id {new_id} already exists")));
        }
        // Check every file this touches before changing any of them.
        let refs = self.references_to(id);
        self.check_entity_unchanged_on_disk(id)?;
        for r in &refs {
            match r {
                Reference::ScenePov(scene) => self.check_unchanged_on_disk(scene)?,
                Reference::EntityField { entity, .. } => self.check_entity_unchanged_on_disk(entity)?,
            }
        }
        let linking = self.scenes_linking_to(id);
        for scene in &linking {
            self.check_annotations_unchanged_on_disk(scene)?;
        }
        let plan = self.plan_retarget(&StoryTarget::Entity(id.clone()), new_id);
        self.check_retarget(&plan)?;
        let story_refs = plan.refs.len();

        let mut entity = self.entities.remove(id).expect("entity_path checked");
        let mut meta = entity.meta().clone();
        meta.id = new_id.clone();
        entity.set_meta(meta)?;
        let new_path = old_path.with_file_name(format!("{new_id}.md"));
        if let Err(e) = write_atomic(&new_path, entity.to_text().as_bytes()) {
            self.entities.insert(id.clone(), entity);
            return Err(e);
        }
        self.entities.insert(new_id.clone(), entity);
        remove_file_if_exists(&old_path)?;

        let result = self
            .retarget_references(&refs, id, new_id)
            .and_then(|()| self.retarget_links(&linking, id, new_id))
            .and_then(|()| self.apply_retarget(plan));
        self.rebuild_mentions();
        result.map(|_| refs.len() + story_refs)
    }

    /// Scenes with a `link` annotation to an entity.
    fn scenes_linking_to(&self, id: &Slug) -> Vec<Slug> {
        self.annotations
            .iter()
            .filter(|(_, set)| set.iter().any(|(a, _)| a.target.as_ref() == Some(id)))
            .map(|(scene, _)| scene.clone())
            .collect()
    }

    /// Point the `link` annotations of `scenes` at `new`, writing each file.
    fn retarget_links(&mut self, scenes: &[Slug], old: &Slug, new: &Slug) -> Result<()> {
        for scene in scenes {
            let Some(mut set) = self.annotations.get(scene).cloned() else { continue };
            set.retarget(old, new);
            self.set_annotations(scene, set)?;
        }
        Ok(())
    }

    /// Point `refs` (to `old`) at `new`, writing each file.
    fn retarget_references(&mut self, refs: &[Reference], old: &Slug, new: &Slug) -> Result<()> {
        for r in refs {
            match r {
                Reference::ScenePov(scene_id) => {
                    let path = self.scene_path(scene_id);
                    let scene = self.scenes.get_mut(scene_id).ok_or_else(|| no_scene(scene_id))?;
                    let mut meta = scene.meta().clone();
                    meta.pov = Some(new.clone());
                    scene.set_meta(meta)?;
                    write_atomic(&path, scene.to_text().as_bytes())?;
                }
                Reference::EntityField { entity, field } => {
                    // The renamed entity may refer to itself.
                    let entity_id = if entity == old { new } else { entity };
                    let path = self.entity_path(entity_id).ok_or_else(|| no_entity(entity_id))?;
                    let file = self.entities.get_mut(entity_id).expect("entity_path checked");
                    let mut meta = file.meta().clone();
                    let value = meta.field(field).map(|v| retarget_value(v, old, new));
                    meta.set_field(field, value);
                    file.set_meta(meta)?;
                    write_atomic(&path, file.to_text().as_bytes())?;
                }
            }
        }
        Ok(())
    }

    /// Everything that refers to an entity, sorted.
    pub fn references_to(&self, id: &Slug) -> Vec<Reference> {
        let mut out = std::collections::BTreeSet::new();
        for (scene_id, scene) in &self.scenes {
            if scene.meta().pov.as_ref() == Some(id) {
                out.insert(Reference::ScenePov(scene_id.clone()));
            }
        }
        for (entity_id, entity) in &self.entities {
            let Some(ty) = self.entity_type(&entity.meta().kind) else { continue };
            for (field, target) in entity.meta().refs(ty) {
                if &target == id {
                    out.insert(Reference::EntityField { entity: entity_id.clone(), field: field.to_owned() });
                }
            }
        }
        out.into_iter().collect()
    }

    /// Delete an entity's file. References to it, and `link` annotations to
    /// it, are left as they are (callers warn first); such links are no
    /// longer mentions ([`Linker::has_entity`]). Callers commit a snapshot
    /// first.
    pub fn delete_entity(&mut self, id: &Slug) -> Result<()> {
        let path = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        remove_file_if_exists(&path)?;
        self.entities.remove(id);
        self.rebuild_mentions();
        Ok(())
    }

    /// Create an entity type named `name` (plural folder derived from it),
    /// starting with an `aliases` list and a `summary` field.
    pub fn create_entity_type(&mut self, name: &str) -> Result<Slug> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("a type needs a name".into()));
        }
        let base = Slug::from_title(name).unwrap_or_else(|| Slug::new("type").expect("valid"));
        // The plural comes from the name, not the de-duplicated id, so a
        // second "Ship" gets `ships-2` rather than `ship-2s`.
        let plural = Slug::new(english_plural(base.as_str())).expect("plural of a slug is a slug");
        let id = Slug::unique(base, |s| self.entity_type(s).is_some() || self.entity_type_path(s).exists());
        let plural = Slug::unique(plural, |s| {
            s.as_str() == TYPES_FOLDER || self.entity_types.iter().any(|(_, ty)| &ty.plural == s)
        });
        let mut aliases = FieldDef::new("aliases", FieldKind::List);
        aliases.help = format!("Other names for this {}. Used for automatic links.", name.to_lowercase());
        let ty = EntityType {
            id: Some(id.clone()),
            name: name.to_owned(),
            plural: plural.clone(),
            icon: None,
            fields: vec![aliases, FieldDef::new("summary", FieldKind::Longtext)],
            extra: toml::Table::new(),
        };
        write_toml(&self.entity_type_path(&id), &ty, "entity type")?;
        let dir = self.root.join(entity::BIBLE_DIR).join(plural.as_str());
        fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        self.entity_types.push((id.clone(), ty));
        self.sort_entity_types();
        Ok(id)
    }

    /// Replace an entity type's definition and write it. If `plural` changed,
    /// its sheets' folder is renamed.
    pub fn save_entity_type(&mut self, id: &Slug, mut ty: EntityType) -> Result<()> {
        let ix = self.entity_types.iter().position(|(t, _)| t == id).ok_or_else(|| no_type(id))?;
        ty.name = ty.name.trim().to_owned();
        self.validate_entity_type(id, &ty)?;
        ty.id = Some(id.clone());

        let old_plural = self.entity_types[ix].1.plural.clone();
        let bible = self.root.join(entity::BIBLE_DIR);
        let (old_dir, new_dir) = (bible.join(old_plural.as_str()), bible.join(ty.plural.as_str()));
        let moved = old_plural != ty.plural && old_dir.exists();
        if moved {
            if new_dir.exists() {
                let empty = fs::read_dir(&new_dir).map_err(|e| Error::io(&new_dir, e))?.next().is_none();
                if !empty {
                    return Err(Error::Invalid(format!(
                        "can't rename the folder to bible/{}: it already exists and isn't empty",
                        ty.plural
                    )));
                }
                fs::remove_dir(&new_dir).map_err(|e| Error::io(&new_dir, e))?;
            }
            fs::rename(&old_dir, &new_dir).map_err(|e| Error::io(&old_dir, e))?;
        }
        if let Err(e) = write_toml(&self.entity_type_path(id), &ty, "entity type") {
            if moved {
                let _ = fs::rename(&new_dir, &old_dir);
            }
            return Err(e);
        }
        self.entity_types[ix].1 = ty;
        self.sort_entity_types();
        Ok(())
    }

    fn validate_entity_type(&self, id: &Slug, ty: &EntityType) -> Result<()> {
        let invalid = |message: String| Err(Error::Invalid(message));
        if ty.name.is_empty() {
            return invalid("a type needs a name".into());
        }
        if ty.plural.as_str() == TYPES_FOLDER {
            return invalid(format!("the folder name \"{TYPES_FOLDER}\" is reserved for type definitions"));
        }
        if let Some((other, other_ty)) = self.entity_types.iter().find(|(t, o)| t != id && o.plural == ty.plural) {
            return invalid(format!(
                "the folder name \"{}\" is already used by the type {} ({other})",
                ty.plural, other_ty.name
            ));
        }
        let mut seen = std::collections::HashSet::new();
        for (n, field) in ty.fields.iter().enumerate() {
            let key = field.key.as_str();
            if key.is_empty() {
                return invalid(format!("field {} has no key", n + 1));
            }
            if !key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
                return invalid(format!(
                    "the field key \"{key}\" may only use lowercase letters, digits and underscores"
                ));
            }
            if entity::RESERVED_KEYS.contains(&key) {
                return invalid(format!("\"{key}\" is built in and can't be used as a field key"));
            }
            if !seen.insert(key) {
                return invalid(format!("the field key \"{key}\" is used more than once"));
            }
            if field.kind == FieldKind::Enum && field.options.is_empty() {
                return invalid(format!("the choice field \"{key}\" needs at least one option"));
            }
        }
        Ok(())
    }

    /// Change a type's id: its file name and the `type` of every sheet.
    /// Fields of other types that refer to it (`to`) are updated too.
    pub fn change_entity_type_id(&mut self, id: &Slug, new_id: &Slug) -> Result<()> {
        let ix = self.entity_types.iter().position(|(t, _)| t == id).ok_or_else(|| no_type(id))?;
        if id == new_id {
            return Ok(());
        }
        if self.entity_type(new_id).is_some() || self.entity_type_path(new_id).exists() {
            return Err(Error::Invalid(format!("a type with the id {new_id} already exists")));
        }
        let sheets: Vec<Slug> =
            self.entities.iter().filter(|(_, e)| &e.meta().kind == id).map(|(s, _)| s.clone()).collect();
        for sheet in &sheets {
            self.check_entity_unchanged_on_disk(sheet)?;
        }

        let old_path = self.entity_type_path(id);
        let mut ty = self.entity_types[ix].1.clone();
        ty.id = Some(new_id.clone());
        retarget_fields(&mut ty, id, new_id);
        write_toml(&self.entity_type_path(new_id), &ty, "entity type")?;
        self.entity_types[ix] = (new_id.clone(), ty);
        remove_file_if_exists(&old_path)?;

        let plural = self.entity_types[ix].1.plural.clone();
        for sheet in &sheets {
            let path = self.sheet_path(&plural, sheet);
            let file = self.entities.get_mut(sheet).expect("listed above");
            let mut meta = file.meta().clone();
            meta.kind = new_id.clone();
            file.set_meta(meta)?;
            write_atomic(&path, file.to_text().as_bytes())?;
        }
        for i in 0..self.entity_types.len() {
            let (other_id, other) = &mut self.entity_types[i];
            if other_id != new_id && retarget_fields(other, id, new_id) {
                let (other_id, other) = (other_id.clone(), other.clone());
                write_toml(&self.entity_type_path(&other_id), &other, "entity type")?;
            }
        }
        self.sort_entity_types();
        Ok(())
    }

    /// Delete an entity type. Refused while it has entities.
    pub fn delete_entity_type(&mut self, id: &Slug) -> Result<()> {
        let ix = self.entity_types.iter().position(|(t, _)| t == id).ok_or_else(|| no_type(id))?;
        let count = self.entities.values().filter(|e| &e.meta().kind == id).count();
        if count > 0 {
            let ty = &self.entity_types[ix].1;
            return Err(Error::Invalid(format!(
                "the type {} still has {count} {}; delete or move them first",
                ty.name,
                if count == 1 { "entity" } else { "entities" }
            )));
        }
        remove_file_if_exists(&self.entity_type_path(id))?;
        let (_, ty) = self.entity_types.remove(ix);
        let dir = self.root.join(entity::BIBLE_DIR).join(ty.plural.as_str());
        if fs::read_dir(&dir).is_ok_and(|mut entries| entries.next().is_none()) {
            fs::remove_dir(&dir).map_err(|e| Error::io(&dir, e))?;
        }
        Ok(())
    }

    /// `bible/<plural>/<id>.md`.
    fn sheet_path(&self, plural: &Slug, id: &Slug) -> PathBuf {
        self.root.join(entity::BIBLE_DIR).join(plural.as_str()).join(format!("{id}.md"))
    }

    /// Whether an entity, or a sheet file of any type, already has this id.
    fn entity_id_taken(&self, id: &Slug) -> bool {
        self.entities.contains_key(id)
            || self.entity_types.iter().any(|(_, ty)| self.sheet_path(&ty.plural, id).exists())
    }

    fn check_entity_unchanged_on_disk(&self, id: &Slug) -> Result<()> {
        let path = self.entity_path(id).ok_or_else(|| no_entity(id))?;
        check_file_unchanged(&path, &self.entities[id].to_text())
    }

    fn sort_entity_types(&mut self) {
        self.entity_types.sort_by(|(a, x), (b, y)| x.name.to_lowercase().cmp(&y.name.to_lowercase()).then(a.cmp(b)));
    }

    // ---- Mentions -------------------------------------------------------

    /// Finds entity names in prose; current with the bible.
    pub fn linker(&self) -> &Linker {
        &self.linker
    }

    /// Which scenes mention which entities; current with the saved prose.
    pub fn mentions(&self) -> &MentionIndex {
        &self.mentions
    }

    /// Rebuild the linker from the bible and the index from every scene.
    fn rebuild_mentions(&mut self) {
        self.linker = Linker::new(
            self.entities.iter().map(|(id, e)| (id, e.meta().name.as_str(), e.meta().aliases.as_slice())),
        );
        self.mentions = MentionIndex::default();
        for (id, scene) in &self.scenes {
            let overrides = self.annotations.get(id).map(SceneAnnotations::link_overrides).unwrap_or_default();
            self.mentions.update_scene(&self.linker, id, scene.prose(), &overrides);
        }
    }

    /// Recount one scene's mentions from its prose in memory.
    fn update_scene_mentions(&mut self, id: &Slug) {
        match self.scenes.get(id) {
            Some(scene) => {
                let overrides = self.annotations.get(id).map(SceneAnnotations::link_overrides).unwrap_or_default();
                self.mentions.update_scene(&self.linker, id, scene.prose(), &overrides)
            }
            None => self.mentions.remove_scene(id),
        }
    }

    // ---- Annotations ----------------------------------------------------

    pub fn annotations_path(&self, scene: &Slug) -> PathBuf {
        self.root.join(ANNOTATIONS_DIR).join(format!("{scene}.jsonl"))
    }

    /// A scene's annotations, attached to its prose as last loaded or saved.
    pub fn annotations(&self, scene: &Slug) -> SceneAnnotations {
        self.annotations.get(scene).cloned().unwrap_or_default()
    }

    /// Replace a scene's annotations and write them. Their ranges must
    /// refer to the scene's prose as last saved (save the prose first). The
    /// file is written only if its content changes; the anchors are
    /// rewritten from the prose, in memory too.
    ///
    /// If someone else changed the file since Longhand last read or wrote
    /// it (an agent, through the MCP server), their version is merged in
    /// first ([`SceneAnnotations::merge`]: base is what was last read), so
    /// nothing they wrote is lost; [`Self::annotations`] then returns the
    /// merged set, which callers holding their own copy (the editor) should
    /// take in. When the merge adds nothing of ours to their file, it is
    /// left as they wrote it.
    ///
    /// An empty set removes the file. A file that can't be read as text is
    /// never overwritten: that fails instead.
    pub fn set_annotations(&mut self, scene: &Slug, mut annotations: SceneAnnotations) -> Result<()> {
        let prose = self.scenes.get(scene).ok_or_else(|| no_scene(scene))?.prose();
        let path = self.annotations_path(scene);
        let on_disk = read_if_exists(&path)?;
        let last_read = self.annotation_files.get(scene).map_or("", String::as_str);
        let mut theirs_text = None;
        if let Some(disk) = on_disk.as_deref().filter(|disk| *disk != last_read) {
            let attached = |text: &str| {
                let mut set = SceneAnnotations::parse(text).0;
                set.attach(prose);
                set
            };
            let theirs = attached(disk);
            annotations.merge(&attached(last_read), &theirs, prose);
            if annotations.to_jsonl(prose) == theirs.to_jsonl(prose) {
                theirs_text = Some(disk.to_owned());
            }
        }
        if let Some(text) = theirs_text {
            // Nothing of ours to add: keep their file as it is.
            if annotations.is_empty() {
                self.annotations.remove(scene);
            } else {
                self.annotations.insert(scene.clone(), annotations);
            }
            self.annotation_files.insert(scene.clone(), text);
        } else if annotations.is_empty() {
            remove_file_if_exists(&path)?;
            self.annotations.remove(scene);
            self.annotation_files.remove(scene);
        } else {
            annotations.reanchor(prose);
            let text = annotations.to_jsonl(prose);
            if on_disk.as_deref() != Some(text.as_str()) {
                write_atomic(&path, text.as_bytes())?;
            }
            self.annotations.insert(scene.clone(), annotations);
            self.annotation_files.insert(scene.clone(), text);
        }
        self.update_scene_mentions(scene);
        Ok(())
    }

    /// Fail if a scene's annotations file no longer holds what Longhand
    /// last read or wrote. A missing file is not a conflict.
    fn check_annotations_unchanged_on_disk(&self, scene: &Slug) -> Result<()> {
        let expected = self.annotation_files.get(scene).map_or("", String::as_str);
        check_file_unchanged(&self.annotations_path(scene), expected)
    }

    /// Load every scene's annotations file and attach it to the prose. A
    /// file for a scene that doesn't exist is reported, and left alone.
    fn load_annotations(&mut self, problems: &mut Vec<Problem>) {
        let ids: Vec<Slug> = self.scenes.keys().cloned().collect();
        for id in &ids {
            self.load_scene_annotations(id, problems);
        }
        for (id, path) in files_with_extension(&self.root.join(ANNOTATIONS_DIR), "jsonl", problems) {
            if !self.scenes.contains_key(&id) {
                problems.push(Problem {
                    path,
                    message: format!("annotations for scene {id}, which doesn't exist (or didn't load); not loaded"),
                });
            }
        }
    }

    /// Read one scene's annotations file (if any) and attach it to the
    /// scene's prose in memory, replacing what was loaded before. Lines
    /// that don't parse are reported, and kept.
    fn load_scene_annotations(&mut self, id: &Slug, problems: &mut Vec<Problem>) {
        self.annotations.remove(id);
        self.annotation_files.remove(id);
        let Some(scene) = self.scenes.get(id) else { return };
        let path = self.annotations_path(id);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
            Err(e) => {
                problems.push(Problem { path, message: format!("can't read annotations: {e}") });
                return;
            }
        };
        let (mut annotations, bad) = SceneAnnotations::parse(&text);
        for b in bad {
            problems.push(Problem { path: path.clone(), message: format!("line {}: {}", b.line, b.message) });
        }
        annotations.attach(scene.prose());
        if !annotations.is_empty() {
            self.annotations.insert(id.clone(), annotations);
            self.annotation_files.insert(id.clone(), text);
        }
    }

    // ---- Language -------------------------------------------------------

    /// A spelling and grammar checker for this project: its `[language]`
    /// settings plus every entity name and alias. Rebuild it when those
    /// change.
    pub fn language_checker(&self) -> crate::language::Checker {
        self.language_checker_builder()()
    }

    /// Like [`Self::language_checker`], but returns the work of building it,
    /// to run on another thread: the first checker in a process takes a few
    /// hundred milliseconds while Harper loads its dictionary.
    pub fn language_checker_builder(&self) -> impl FnOnce() -> crate::language::Checker + Send + 'static {
        let settings = self.manifest.language.clone();
        let names: Vec<String> = self
            .entities
            .values()
            .flat_map(|e| std::iter::once(&e.meta().name).chain(&e.meta().aliases))
            .cloned()
            .collect();
        move || crate::language::Checker::new(&settings, names.iter().map(String::as_str))
    }

    /// Accept `word` as correctly spelled in this project: add it to
    /// `[language] dictionary` in `longhand.toml` (once).
    pub fn add_to_dictionary(&mut self, word: &str) -> Result<()> {
        let word = word.trim();
        if word.is_empty() || self.manifest.language.dictionary.iter().any(|w| w == word) {
            return Ok(());
        }
        self.manifest.language.dictionary.push(word.to_owned());
        write_toml(&self.root.join(MANIFEST_FILE), &self.manifest, "manifest")
    }

    /// Replace `[goals]` in `longhand.toml`
    /// (`docs/design/editor/writing-aids.md`) and write the manifest,
    /// if they changed.
    pub fn set_goals(&mut self, goals: crate::manifest::Goals) -> Result<()> {
        if self.manifest.goals == goals {
            return Ok(());
        }
        self.manifest.goals = goals;
        write_toml(&self.root.join(MANIFEST_FILE), &self.manifest, "manifest")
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

    fn load_scenes(&mut self, problems: &mut Vec<Problem>) {
        let dir = self.root.join(SCENES_DIR);
        for (id, path) in markdown_files(&dir, problems) {
            let fallback_title = id.to_string();
            let fallback_id = id.clone();
            let loaded = read_to_string(&path).and_then(|text| {
                SceneFile::parse(&path, &text, || SceneMeta::new(fallback_id, fallback_title))
            });
            match loaded {
                Ok(scene) => {
                    if scene.meta().id != id {
                        problems.push(Problem {
                            path: path.clone(),
                            message: format!(
                                "frontmatter id {} doesn't match the file name; using {id}",
                                scene.meta().id
                            ),
                        });
                    }
                    self.words.insert(id.clone(), crate::text::word_count(scene.prose()));
                    self.scenes.insert(id, scene);
                }
                Err(e) => problems.push(Problem { path, message: e.to_string() }),
            }
        }
    }

    fn load_bible(&mut self, problems: &mut Vec<Problem>) {
        let types_dir = self.root.join(entity::TYPES_DIR);
        for (id, path) in files_with_extension(&types_dir, "toml", problems) {
            match read_toml::<EntityType>(&path) {
                Ok(mut ty) => {
                    ty.id = Some(id.clone());
                    self.entity_types.push((id, ty));
                }
                Err(e) => problems.push(Problem { path, message: e.to_string() }),
            }
        }
        self.entity_types.sort_by_key(|(_, ty)| ty.name.to_lowercase());

        let types: Vec<_> = self.entity_types.iter().map(|(id, ty)| (id.clone(), ty.plural.clone())).collect();
        for (kind, plural) in types {
            let dir = self.root.join(entity::BIBLE_DIR).join(plural.as_str());
            if !dir.is_dir() {
                continue;
            }
            for (id, path) in markdown_files(&dir, problems) {
                let fallback = {
                    let (id, kind) = (id.clone(), kind.clone());
                    move || EntityMeta {
                        name: id.to_string(),
                        id,
                        kind,
                        aliases: Vec::new(),
                        provenance: Default::default(),
                        source_hashes: Default::default(),
                        extra: Default::default(),
                    }
                };
                match read_to_string(&path).and_then(|text| EntityFile::parse(&path, &text, fallback)) {
                    // Skipped rather than kept under the file name: saving it
                    // would then write to the wrong file.
                    Ok(entity) if entity.meta().id != id => problems.push(Problem {
                        path,
                        message: format!(
                            "frontmatter id {} doesn't match the file name; file skipped until they match",
                            entity.meta().id
                        ),
                    }),
                    Ok(entity) if entity.meta().kind != kind => problems.push(Problem {
                        path,
                        message: format!(
                            "frontmatter type {} doesn't match the folder (bible/{plural} holds {kind} sheets); \
                             file skipped",
                            entity.meta().kind
                        ),
                    }),
                    Ok(_) if self.entities.contains_key(&id) => problems.push(Problem {
                        path,
                        message: format!(
                            "another entity already uses the id {id}; ids must be unique across all types"
                        ),
                    }),
                    Ok(entity) => {
                        self.entities.insert(id, entity);
                    }
                    Err(e) => problems.push(Problem { path, message: e.to_string() }),
                }
            }
        }
    }
}

/// `*.md` files in `dir` whose stems are valid slugs.
fn markdown_files(dir: &Path, problems: &mut Vec<Problem>) -> Vec<(Slug, PathBuf)> {
    files_with_extension(dir, "md", problems)
}

fn files_with_extension(dir: &Path, ext: &str, problems: &mut Vec<Problem>) -> Vec<(Slug, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || path.extension().is_none_or(|e| e != ext) {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
        if stem.starts_with('.') {
            continue; // editor swap files, our own temp files
        }
        match Slug::new(stem) {
            Ok(id) => out.push((id, path)),
            Err(e) => problems.push(Problem { path, message: format!("{e}; file skipped") }),
        }
    }
    out.sort();
    out
}

fn no_scene(id: &Slug) -> Error {
    Error::Invalid(format!("no scene {id}"))
}

fn no_chapter(id: &Slug) -> Error {
    Error::Invalid(format!("no chapter {id}"))
}

fn no_entity(id: &Slug) -> Error {
    Error::Invalid(format!("no entity {id}"))
}

fn no_type(id: &Slug) -> Error {
    Error::Invalid(format!("no entity type {id}"))
}

/// The folder under `bible/` that holds type definitions, so no type may use
/// it for its sheets.
const TYPES_FOLDER: &str = "types";

/// Fail if `path` no longer holds `expected`, what Longhand last read or
/// wrote. A missing file is not a conflict: saving recreates it.
fn check_file_unchanged(path: &Path, expected: &str) -> Result<()> {
    match fs::read_to_string(path) {
        Ok(on_disk) if on_disk != expected => Err(Error::ChangedOnDisk(path.to_path_buf())),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::io(path, e)),
    }
}

/// A file's text, or `None` if it doesn't exist.
fn read_if_exists(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io(path, e)),
    }
}

fn remove_file_if_exists(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::io(path, e)),
    }
}

/// A naive English plural: `city` → `cities`, `class` → `classes`,
/// `faction` → `factions`.
fn english_plural(word: &str) -> String {
    let consonant_y = word.strip_suffix('y').filter(|stem| {
        stem.chars().next_back().is_some_and(|c| c.is_ascii_alphabetic() && !"aeiou".contains(c))
    });
    if let Some(stem) = consonant_y {
        format!("{stem}ies")
    } else if ["s", "x", "ch", "sh"].iter().any(|end| word.ends_with(end)) {
        format!("{word}es")
    } else {
        format!("{word}s")
    }
}

/// A `ref` field's value (one id or a list) with `old` replaced by `new`.
fn retarget_value(value: serde_json::Value, old: &Slug, new: &Slug) -> serde_json::Value {
    match value {
        serde_json::Value::String(s) if s == old.as_str() => serde_json::Value::String(new.to_string()),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(|v| retarget_value(v, old, new)).collect())
        }
        other => other,
    }
}

/// Point a type's fields that refer to type `old` at `new`. Returns whether
/// anything changed.
fn retarget_fields(ty: &mut EntityType, old: &Slug, new: &Slug) -> bool {
    let mut changed = false;
    for field in &mut ty.fields {
        if field.to.as_ref() == Some(old) {
            field.to = Some(new.clone());
            changed = true;
        }
    }
    changed
}

fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let text = read_to_string(path)?;
    toml::from_str(&text).map_err(|e| Error::parse(path, e))
}

fn write_toml<T: serde::Serialize>(path: &Path, value: &T, what: &'static str) -> Result<()> {
    let text = toml::to_string_pretty(value).map_err(|e| Error::serialize(what, e))?;
    write_atomic(path, text.as_bytes())
}

// ---- Agent writes ------------------------------------------------------
//
// Helpers for `agent.rs`, which checks what an agent may write; these only
// write. Unlike `save_entity`, they never turn `agent` into `human`.
impl Project {
    /// Whether a new entity may take `id`: no entity, and no sheet file of
    /// any type (one that didn't load, say), has it.
    pub(crate) fn entity_id_free(&self, id: &Slug) -> bool {
        !self.entity_id_taken(id)
    }

    /// Fail with [`Error::ChangedOnDisk`] if an entity's file no longer holds
    /// what Longhand last read or wrote.
    pub(crate) fn check_entity_on_disk(&self, id: &Slug) -> Result<()> {
        self.check_entity_unchanged_on_disk(id)
    }

    /// Check a type definition as [`Self::save_entity_type`] would.
    pub(crate) fn check_entity_type(&self, id: &Slug, ty: &EntityType) -> Result<()> {
        self.validate_entity_type(id, ty)
    }

    /// Write an entity's file exactly as given, provenance included, adding
    /// the entity if it is new. An existing entity keeps its type, and its
    /// file must not have changed on disk since it was read. Returns the
    /// file's path.
    pub(crate) fn put_entity(&mut self, entity: EntityFile) -> Result<PathBuf> {
        let id = entity.meta().id.clone();
        let kind = entity.meta().kind.clone();
        let plural = self.entity_type(&kind).ok_or_else(|| no_type(&kind))?.plural.clone();
        let old_names = match self.entities.get(&id) {
            Some(old) if old.meta().kind != kind => {
                return Err(Error::Invalid(format!("{id} is a {}; an entity's type can't be changed", old.meta().kind)));
            }
            Some(old) => {
                self.check_entity_unchanged_on_disk(&id)?;
                Some((old.meta().name.clone(), old.meta().aliases.clone()))
            }
            None => None,
        };
        let path = self.sheet_path(&plural, &id);
        write_atomic(&path, entity.to_text().as_bytes())?;
        let names_changed =
            old_names.is_none_or(|(name, aliases)| name != entity.meta().name || aliases != entity.meta().aliases);
        self.entities.insert(id, entity);
        if names_changed {
            self.rebuild_mentions();
        }
        Ok(path)
    }

    /// Add a new entity type, checked as [`Self::save_entity_type`] checks
    /// a change, and make its sheets' folder. Returns the type file's path.
    pub(crate) fn add_entity_type(&mut self, id: &Slug, mut ty: EntityType) -> Result<PathBuf> {
        if self.entity_type(id).is_some() || self.entity_type_path(id).exists() {
            return Err(Error::Invalid(format!("a type with the id {id} already exists")));
        }
        ty.name = ty.name.trim().to_owned();
        self.validate_entity_type(id, &ty)?;
        ty.id = Some(id.clone());
        let path = self.entity_type_path(id);
        write_toml(&path, &ty, "entity type")?;
        let dir = self.root.join(entity::BIBLE_DIR).join(ty.plural.as_str());
        fs::create_dir_all(&dir).map_err(|e| Error::io(&dir, e))?;
        self.entity_types.push((id.clone(), ty));
        self.sort_entity_types();
        Ok(path)
    }
}

mod refresh;
pub use refresh::ExternalChanges;
mod revision;
pub use revision::next_pass_color;
pub(crate) mod story;
pub use story::{Stored, StoryReference, StoryStore, StoryTarget};

#[cfg(test)]
mod annotation_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_project() -> (tempfile::TempDir, Project) {
        let dir = tempfile::tempdir().unwrap();
        let project = Project::create(dir.path().join("Novel"), "My Novel").unwrap();
        (dir, project)
    }

    #[test]
    fn create_then_open() {
        let (_dir, project) = temp_project();
        assert!(project.problems.is_empty(), "{:?}", project.problems);
        assert_eq!(project.structure.chapters.len(), 1);
        let scene = &project.structure.chapters[0].scenes[0];
        assert_eq!(scene.as_str(), "untitled-scene");

        let reopened = Project::open(project.root().join(MANIFEST_FILE)).unwrap();
        assert_eq!(reopened.manifest.id, project.manifest.id);
        assert_eq!(reopened.structure, project.structure);
        assert_eq!(reopened.entity_types().count(), entity::DEFAULT_TYPES.len());
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
    }

    #[test]
    fn refuses_non_empty_dir() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("x"), "").unwrap();
        assert!(matches!(Project::create(dir.path(), "X"), Err(Error::AlreadyExists(_))));
    }

    #[test]
    fn save_prose_round_trips() {
        let (_dir, mut project) = temp_project();
        let id = project.structure.chapters[0].scenes[0].clone();
        project.save_scene_prose(&id, "The ship came in on the *evening* tide.\n").unwrap();
        let reopened = Project::open(project.root()).unwrap();
        assert_eq!(reopened.scene(&id).unwrap().prose(), "The ship came in on the *evening* tide.\n");
        assert_eq!(reopened.manuscript_word_count(), 8);
    }

    #[test]
    fn unique_scene_ids() {
        let (_dir, mut project) = temp_project();
        let ch = project.structure.chapters[0].id.clone();
        let id = project.create_scene(&ch, "Untitled scene").unwrap();
        assert_eq!(id.as_str(), "untitled-scene-2");
    }

    #[test]
    fn broken_files_are_reported_not_fatal() {
        let (_dir, project) = temp_project();
        let root = project.root().to_path_buf();
        fs::write(root.join(SCENES_DIR).join("broken.md"), "---\nid: [unclosed\n---\nText").unwrap();
        fs::write(root.join(SCENES_DIR).join("Bad Name.md"), "x").unwrap();
        fs::write(root.join(SCENES_DIR).join("loose.md"), "No frontmatter here.").unwrap();
        let reopened = Project::open(&root).unwrap();
        assert_eq!(reopened.problems.len(), 2, "{:?}", reopened.problems);
        let loose = Slug::new("loose").unwrap();
        assert_eq!(reopened.unplaced_scenes(), vec![&loose]);
        // Nothing was rewritten.
        let broken = fs::read_to_string(root.join(SCENES_DIR).join("broken.md")).unwrap();
        assert_eq!(broken, "---\nid: [unclosed\n---\nText");
    }

    #[test]
    fn loads_entities() {
        let (_dir, project) = temp_project();
        let root = project.root().to_path_buf();
        let chars = root.join("bible/characters");
        fs::create_dir_all(&chars).unwrap();
        fs::write(
            chars.join("mara-voss.md"),
            "---\nid: mara-voss\ntype: character\nname: Mara Voss\naliases: [Mara]\nrole: protagonist\n---\n\nNotes.\n",
        )
        .unwrap();
        let reopened = Project::open(&root).unwrap();
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
        let kind = Slug::new("character").unwrap();
        let chars = reopened.entities_of(&kind);
        assert_eq!(chars.len(), 1);
        assert_eq!(chars[0].meta().aliases, vec!["Mara".to_string()]);
        assert_eq!(chars[0].meta().extra["role"], serde_json::json!("protagonist"));
    }

    #[test]
    fn create_commits_the_new_project() {
        let (_dir, project) = temp_project();
        let repo = gix::open(project.root()).unwrap();
        let head = repo.head_commit().unwrap();
        assert_eq!(head.message().unwrap().summary().to_string(), "Created project");
    }

    #[test]
    fn refuses_to_overwrite_changes_made_on_disk() {
        let (_dir, mut project) = temp_project();
        let id = project.structure.chapters[0].scenes[0].clone();
        let path = project.scene_path(&id);
        fs::write(&path, "---\nid: untitled-scene\ntitle: Untitled scene\n---\n\nWritten elsewhere.\n").unwrap();

        let err = project.save_scene_prose(&id, "Mine.").unwrap_err();
        assert!(matches!(err, Error::ChangedOnDisk(_)), "{err}");
        assert!(fs::read_to_string(&path).unwrap().contains("Written elsewhere."));

        project.reload_scene(&id).unwrap();
        assert_eq!(project.scene(&id).unwrap().prose(), "Written elsewhere.\n");
        assert_eq!(project.scene_word_count(&id), 2);
        project.save_scene_prose(&id, "Mine now.").unwrap();
        assert!(fs::read_to_string(&path).unwrap().ends_with("\nMine now."));
    }

    #[test]
    fn structure_editing() {
        let (_dir, mut project) = temp_project();
        let one = project.structure.chapters[0].id.clone();
        let a = project.structure.chapters[0].scenes[0].clone();
        let two = project.create_chapter("Chapter 2").unwrap();
        let b = project.create_scene(&two, "Second").unwrap();
        let c = project.create_scene_at(&two, 0, "First of two").unwrap();
        assert_eq!(project.structure.chapter(&two).unwrap().scenes, vec![c.clone(), b.clone()]);

        project.rename_chapter(&one, "  The Arrival ").unwrap();
        project.rename_scene(&a, "Dockside").unwrap();
        assert!(project.step_scene(&c, true).unwrap());
        assert!(project.step_chapter(&two, true).unwrap());

        let reopened = Project::open(project.root()).unwrap();
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
        assert_eq!(reopened.structure.chapters[0].id, two);
        assert_eq!(reopened.structure.chapters[1].title, "The Arrival");
        assert_eq!(reopened.structure.chapters[1].scenes, vec![a.clone(), c.clone()]);
        assert_eq!(reopened.scene(&a).unwrap().meta().title, "Dockside");
        assert_eq!(reopened.scene(&a).unwrap().meta().id, a, "renaming keeps the id");

        let unplaced = project.delete_chapter(&two).unwrap();
        assert_eq!(unplaced, vec![b.clone()]);
        assert_eq!(project.unplaced_scenes(), vec![&b]);
        project.place_scene(&b, Some((&one, 0))).unwrap();
        assert_eq!(project.structure.chapters[0].scenes, vec![b.clone(), a.clone(), c.clone()]);

        project.delete_scene(&c).unwrap();
        assert!(!project.scene_path(&c).exists());
        assert!(project.structure.position(&c).is_none());
    }

    #[test]
    fn changing_ids_updates_references() {
        let (_dir, mut project) = temp_project();
        let chapter = project.structure.chapters[0].id.clone();
        let old = project.structure.chapters[0].scenes[0].clone();
        let new = Slug::new("dockside").unwrap();
        let notes = project.root().join(ANNOTATIONS_DIR);
        fs::write(notes.join(format!("{old}.jsonl")), "{\"id\":\"a1\",\"kind\":\"comment\",\"body\":\"Note\"}\n").unwrap();
        project.save_scene_prose(&old, "Some prose here.").unwrap();

        project.change_scene_id(&old, &new).unwrap();
        assert!(!project.scene_path(&old).exists());
        assert!(notes.join("dockside.jsonl").is_file());
        let reopened = Project::open(project.root()).unwrap();
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
        assert_eq!(reopened.structure.chapters[0].scenes, vec![new.clone()]);
        assert_eq!(reopened.scene(&new).unwrap().meta().id, new);
        assert_eq!(reopened.scene(&new).unwrap().prose(), "Some prose here.");
        assert_eq!(reopened.chapter_word_count(&chapter), 3);

        let taken = project.create_scene(&chapter, "Other").unwrap();
        assert!(project.change_scene_id(&taken, &new).is_err());

        let arrival = Slug::new("arrival").unwrap();
        project.change_chapter_id(&chapter, &arrival).unwrap();
        assert_eq!(Project::open(project.root()).unwrap().structure.chapters[0].id, arrival);
    }

    fn slug(s: &str) -> Slug {
        Slug::new(s).unwrap()
    }

    fn first_scene(project: &Project) -> Slug {
        project.structure.chapters[0].scenes[0].clone()
    }

    /// Create an entity and give it aliases.
    fn entity_with_aliases(project: &mut Project, kind: &str, name: &str, aliases: &[&str]) -> Slug {
        let id = project.create_entity(&slug(kind), name).unwrap();
        let mut meta = project.entity(&id).unwrap().meta().clone();
        meta.aliases = aliases.iter().map(|a| a.to_string()).collect();
        project.save_entity(meta, "").unwrap();
        id
    }

    fn set_field(project: &mut Project, id: &Slug, key: &str, value: serde_json::Value) {
        let entity = project.entity(id).unwrap();
        let (mut meta, prose) = (entity.meta().clone(), entity.prose().to_owned());
        meta.set_field(key, Some(value));
        project.save_entity(meta, &prose).unwrap();
    }

    #[test]
    fn create_entity_writes_a_sheet() {
        let (_dir, mut project) = temp_project();
        let id = project.create_entity(&slug("character"), "  Mara Voss ").unwrap();
        assert_eq!(id.as_str(), "mara-voss");
        let path = project.entity_path(&id).unwrap();
        assert_eq!(path, project.root().join("bible/characters/mara-voss.md"));
        let reopened = Project::open(project.root()).unwrap();
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
        let meta = reopened.entity(&id).unwrap().meta();
        assert_eq!((meta.name.as_str(), meta.kind.as_str()), ("Mara Voss", "character"));
        assert_eq!(meta.provenance, Provenance::Human);

        // Ids are unique across types, and across files Longhand didn't load.
        let place = project.create_entity(&slug("location"), "Mara Voss").unwrap();
        assert_eq!(place.as_str(), "mara-voss-2");
        fs::create_dir_all(project.root().join("bible/items")).unwrap();
        fs::write(project.root().join("bible/items/gull.md"), "not loaded yet").unwrap();
        assert_eq!(project.create_entity(&slug("character"), "Gull").unwrap().as_str(), "gull-2");
        assert_eq!(project.create_entity(&slug("concept"), "?!").unwrap().as_str(), "entity");

        assert!(project.create_entity(&slug("starship"), "Gull").is_err());
        assert!(project.create_entity(&slug("character"), "  ").is_err());
        assert_eq!(project.entity_path(&slug("nobody")), None);
    }

    #[test]
    fn save_entity_round_trips_and_flips_agent_to_human() {
        let (_dir, mut project) = temp_project();
        let id = project.create_entity(&slug("character"), "Mara").unwrap();
        let mut meta = project.entity(&id).unwrap().meta().clone();
        meta.provenance = Provenance::Agent;
        meta.set_field("role", Some(serde_json::json!("protagonist")));
        project.overwrite_entity(meta.clone(), "Notes.\n").unwrap();
        assert_eq!(project.entity(&id).unwrap().meta().provenance, Provenance::Agent, "no previous agent edit");

        // Saving without changes doesn't count as an edit.
        project.save_entity(meta.clone(), "Notes.\n").unwrap();
        assert_eq!(project.entity(&id).unwrap().meta().provenance, Provenance::Agent);

        project.save_entity(meta.clone(), "More notes.\n").unwrap();
        assert_eq!(project.entity(&id).unwrap().meta().provenance, Provenance::Human);

        let reopened = Project::open(project.root()).unwrap();
        let entity = reopened.entity(&id).unwrap();
        assert_eq!(entity.meta().provenance, Provenance::Human);
        assert_eq!(entity.meta().field("role"), Some(serde_json::json!("protagonist")));
        assert_eq!(entity.prose(), "More notes.\n");

        let mut other_kind = entity.meta().clone();
        other_kind.kind = slug("location");
        assert!(project.save_entity(other_kind, "").is_err());
    }

    #[test]
    fn entity_changes_on_disk_are_not_overwritten() {
        let (_dir, mut project) = temp_project();
        let id = project.create_entity(&slug("character"), "Mara").unwrap();
        let path = project.entity_path(&id).unwrap();
        let theirs = "---\nid: mara\ntype: character\nname: Mara\naliases: [Miss Voss]\n---\n\nWritten elsewhere.\n";
        fs::write(&path, theirs).unwrap();

        let meta = project.entity(&id).unwrap().meta().clone();
        // Unchanged in memory: nothing to save, so no conflict either.
        project.save_entity(meta.clone(), "").unwrap();
        let err = project.save_entity(meta.clone(), "Mine.").unwrap_err();
        assert!(matches!(err, Error::ChangedOnDisk(_)), "{err}");
        assert!(project.set_entity_provenance(&id, Provenance::Confirmed).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), theirs);

        project.reload_entity(&id).unwrap();
        assert_eq!(project.entity(&id).unwrap().prose(), "Written elsewhere.\n");
        assert_eq!(project.linker().find("Miss Voss").len(), 1, "reload rebuilds the linker");

        fs::write(&path, theirs.replace("elsewhere", "again")).unwrap();
        project.overwrite_entity(meta, "Mine.").unwrap();
        assert!(fs::read_to_string(&path).unwrap().ends_with("\nMine."));
        assert!(project.linker().find("Miss Voss").is_empty());
    }

    #[test]
    fn set_entity_provenance_is_not_an_edit() {
        let (_dir, mut project) = temp_project();
        let id = project.create_entity(&slug("concept"), "The Tide").unwrap();
        let mut meta = project.entity(&id).unwrap().meta().clone();
        meta.provenance = Provenance::Agent;
        project.overwrite_entity(meta, "").unwrap();
        project.set_entity_provenance(&id, Provenance::Confirmed).unwrap();
        let reopened = Project::open(project.root()).unwrap();
        assert_eq!(reopened.entity(&id).unwrap().meta().provenance, Provenance::Confirmed);
        project.set_entity_provenance(&id, Provenance::Agent).unwrap();
        assert_eq!(project.entity(&id).unwrap().meta().provenance, Provenance::Agent);
    }

    #[test]
    fn change_entity_id_updates_references() {
        let (_dir, mut project) = temp_project();
        let scene = first_scene(&project);
        let mara = project.create_entity(&slug("character"), "Mara").unwrap();
        let tobin = project.create_entity(&slug("character"), "Tobin").unwrap();
        let guild = project.create_entity(&slug("faction"), "Guild").unwrap();
        let coat = project.create_entity(&slug("item"), "Coat").unwrap();
        let port = project.create_entity(&slug("location"), "Port").unwrap();
        set_field(&mut project, &guild, "members", serde_json::json!(["tobin", "mara"]));
        set_field(&mut project, &coat, "owner", serde_json::json!("mara"));
        set_field(&mut project, &port, "within", serde_json::json!("port"));
        let mut meta = project.scene(&scene).unwrap().meta().clone();
        meta.pov = Some(mara.clone());
        project.set_scene_meta(meta).unwrap();

        assert_eq!(
            project.references_to(&mara),
            vec![
                Reference::ScenePov(scene.clone()),
                Reference::EntityField { entity: coat.clone(), field: "owner".into() },
                Reference::EntityField { entity: guild.clone(), field: "members".into() },
            ]
        );
        assert!(project.change_entity_id(&mara, &tobin).is_err(), "taken");

        let voss = slug("mara-voss");
        assert_eq!(project.change_entity_id(&mara, &voss).unwrap(), 3);
        assert!(project.entity(&mara).is_none());
        assert!(!project.root().join("bible/characters/mara.md").exists());
        let reopened = Project::open(project.root()).unwrap();
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
        assert_eq!(reopened.entity(&voss).unwrap().meta().id, voss);
        assert_eq!(reopened.scene(&scene).unwrap().meta().pov, Some(voss.clone()));
        let members = reopened.entity(&guild).unwrap().meta().field("members");
        assert_eq!(members, Some(serde_json::json!(["tobin", "mara-voss"])));
        assert_eq!(reopened.entity(&coat).unwrap().meta().field("owner"), Some(serde_json::json!("mara-voss")));
        assert!(reopened.references_to(&mara).is_empty());
        assert_eq!(reopened.references_to(&voss).len(), 3);

        // An entity that refers to itself.
        let harbour = slug("harbour");
        assert_eq!(project.change_entity_id(&port, &harbour).unwrap(), 1);
        assert_eq!(project.entity(&harbour).unwrap().meta().field("within"), Some(serde_json::json!("harbour")));
        assert_eq!(project.change_entity_id(&harbour, &harbour).unwrap(), 0);
    }

    #[test]
    fn change_entity_id_checks_every_file_first() {
        let (_dir, mut project) = temp_project();
        let scene = first_scene(&project);
        let mara = project.create_entity(&slug("character"), "Mara").unwrap();
        let mut meta = project.scene(&scene).unwrap().meta().clone();
        meta.pov = Some(mara.clone());
        project.set_scene_meta(meta).unwrap();
        let scene_path = project.scene_path(&scene);
        let edited = fs::read_to_string(&scene_path).unwrap() + "Edited elsewhere.\n";
        fs::write(&scene_path, &edited).unwrap();

        let err = project.change_entity_id(&mara, &slug("mara-voss")).unwrap_err();
        assert!(matches!(err, Error::ChangedOnDisk(_)), "{err}");
        assert!(project.entity(&mara).is_some());
        assert!(project.entity_path(&mara).unwrap().is_file());
        assert_eq!(fs::read_to_string(&scene_path).unwrap(), edited);
    }

    #[test]
    fn delete_entity_removes_file_and_links() {
        let (_dir, mut project) = temp_project();
        let scene = first_scene(&project);
        let mara = entity_with_aliases(&mut project, "character", "Mara Voss", &["Mara"]);
        project.save_scene_prose(&scene, "Mara waited.").unwrap();
        assert_eq!(project.mentions().entities_in(&scene), vec![(mara.clone(), 1)]);
        let path = project.entity_path(&mara).unwrap();
        project.delete_entity(&mara).unwrap();
        assert!(!path.exists());
        assert!(project.entity(&mara).is_none());
        assert!(project.linker().is_empty());
        assert!(project.mentions().entities_in(&scene).is_empty());
        assert!(project.delete_entity(&mara).is_err());
    }

    #[test]
    fn mention_index_follows_scenes_and_bible() {
        let (_dir, mut project) = temp_project();
        let chapter = project.structure.chapters[0].id.clone();
        let scene = first_scene(&project);
        let mara = entity_with_aliases(&mut project, "character", "Mara Voss", &["Mara"]);
        project.save_scene_prose(&scene, "Mara Voss came in. Mara sat. Tobin didn't.").unwrap();
        assert_eq!(project.mentions().scenes_mentioning(&mara), vec![(scene.clone(), 2)]);

        // A new entity is linked in existing prose at once.
        let tobin = project.create_entity(&slug("character"), "Tobin").unwrap();
        assert_eq!(project.mentions().entities_in(&scene), vec![(mara.clone(), 2), (tobin.clone(), 1)]);

        // Changing aliases rebuilds the linker.
        let mut meta = project.entity(&mara).unwrap().meta().clone();
        meta.aliases.clear();
        project.save_entity(meta, "").unwrap();
        assert_eq!(project.mentions().scenes_mentioning(&mara), vec![(scene.clone(), 1)]);

        // Opening builds the index from the files.
        let reopened = Project::open(project.root()).unwrap();
        assert_eq!(reopened.mentions().entities_in(&scene), vec![(mara.clone(), 1), (tobin.clone(), 1)]);

        // Renaming a scene's id moves its counts.
        let dock = slug("dockside");
        project.change_scene_id(&scene, &dock).unwrap();
        assert!(project.mentions().entities_in(&scene).is_empty());
        assert_eq!(project.mentions().scenes_mentioning(&tobin), vec![(dock.clone(), 1)]);

        // Reloading counts the prose on disk.
        let path = project.scene_path(&dock);
        let text = fs::read_to_string(&path).unwrap().replace("Tobin", "Nobody");
        fs::write(&path, text).unwrap();
        project.reload_scene(&dock).unwrap();
        assert!(project.mentions().scenes_mentioning(&tobin).is_empty());

        let other = project.create_scene(&chapter, "Other").unwrap();
        project.overwrite_scene_prose(&other, "Tobin.").unwrap();
        assert_eq!(project.mentions().scenes_mentioning(&tobin), vec![(other.clone(), 1)]);
        project.delete_scene(&other).unwrap();
        assert!(project.mentions().scenes_mentioning(&tobin).is_empty());

        // Renaming an entity's id relinks under the new id.
        let voss = slug("voss");
        project.change_entity_id(&mara, &voss).unwrap();
        assert_eq!(project.mentions().scenes_mentioning(&voss), vec![(dock.clone(), 1)]);
    }

    #[test]
    fn mismatched_sheets_are_skipped() {
        let (_dir, project) = temp_project();
        let root = project.root().to_path_buf();
        let chars = root.join("bible/characters");
        fs::create_dir_all(&chars).unwrap();
        fs::write(chars.join("a.md"), "---\nid: b\ntype: character\nname: B\n---\n").unwrap();
        fs::write(chars.join("c.md"), "---\nid: c\ntype: location\nname: C\n---\n").unwrap();
        fs::write(chars.join("d.md"), "Just notes.").unwrap();
        let reopened = Project::open(&root).unwrap();
        assert_eq!(reopened.problems.len(), 2, "{:?}", reopened.problems);
        let ids: Vec<_> = reopened.entities().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, vec!["d"]);
    }

    #[test]
    fn english_plurals() {
        for (word, plural) in [
            ("city", "cities"),
            ("day", "days"),
            ("class", "classes"),
            ("box", "boxes"),
            ("church", "churches"),
            ("ship", "ships"),
            ("secret-society", "secret-societies"),
            ("y", "ys"),
        ] {
            assert_eq!(english_plural(word), plural);
        }
    }

    #[test]
    fn create_entity_type() {
        let (_dir, mut project) = temp_project();
        let ship = project.create_entity_type(" Ship ").unwrap();
        let ty = project.entity_type(&ship).unwrap();
        assert_eq!((ty.name.as_str(), ty.plural.as_str()), ("Ship", "ships"));
        assert_eq!(ty.id.as_ref(), Some(&ship));
        let keys: Vec<_> = ty.fields.iter().map(|f| (f.key.as_str(), f.kind)).collect();
        assert_eq!(keys, vec![("aliases", FieldKind::List), ("summary", FieldKind::Longtext)]);
        assert!(project.root().join("bible/ships").is_dir());
        let names: Vec<_> = project.entity_types().map(|(_, t)| t.name.as_str()).collect();
        assert_eq!(names, vec!["Character", "Concept", "Faction", "Item", "Location", "Ship"]);

        let again = project.create_entity_type("Ship").unwrap();
        assert_eq!((again.as_str(), project.entity_type(&again).unwrap().plural.as_str()), ("ship-2", "ships-2"));
        let city = project.create_entity_type("City").unwrap();
        assert_eq!(project.entity_type(&city).unwrap().plural.as_str(), "cities");
        let ty = project.create_entity_type("Type").unwrap();
        assert_eq!(project.entity_type(&ty).unwrap().plural.as_str(), "types-2", "bible/types is taken");
        assert_eq!(project.create_entity_type("…").unwrap().as_str(), "type-2");
        assert!(project.create_entity_type(" ").is_err());

        let reopened = Project::open(project.root()).unwrap();
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
        assert_eq!(reopened.entity_type(&ship).unwrap().fields.len(), 2);
        assert_eq!(project.create_entity(&ship, "The Gull").unwrap().as_str(), "the-gull");
    }

    #[test]
    fn entity_types_round_trip_with_unknown_keys() {
        let (_dir, project) = temp_project();
        let root = project.root().to_path_buf();
        let text = r#"
name = "Ship"
plural = "ships"
color = "blue"

[[field]]
key = "class"
kind = "enum"
options = ["sloop", "brig"]
widget = "radio"

[[field]]
key = "captain"
kind = "ref"
to = "character"

[display]
compact = true
"#;
        fs::write(root.join("bible/types/ship.toml"), text).unwrap();
        let mut project = Project::open(&root).unwrap();
        let id = slug("ship");
        let mut ty = project.entity_type(&id).unwrap().clone();
        ty.icon = Some("anchor".into());
        project.save_entity_type(&id, ty).unwrap();

        let written = fs::read_to_string(project.entity_type_path(&id)).unwrap();
        assert!(!written.contains("help"), "{written}");
        assert!(!written.contains("multiple"), "{written}");
        let reopened = Project::open(&root).unwrap();
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
        let ty = reopened.entity_type(&id).unwrap();
        assert_eq!(ty.icon.as_deref(), Some("anchor"));
        assert_eq!(ty.extra["color"].as_str(), Some("blue"));
        assert_eq!(ty.extra["display"]["compact"].as_bool(), Some(true));
        assert_eq!(ty.fields[0].options, vec!["sloop", "brig"]);
        assert_eq!(ty.fields[0].extra["widget"].as_str(), Some("radio"));
        assert_eq!(ty.fields[1].to.as_ref(), Some(&slug("character")));
        assert!(ty.fields[0].to.is_none() && !ty.fields[0].multiple);

        // The default types survive a write unchanged in meaning.
        for (id, _) in entity::DEFAULT_TYPES {
            let id = slug(id);
            let mut project = Project::open(&root).unwrap();
            let before = format!("{:?}", project.entity_type(&id).unwrap());
            project.save_entity_type(&id, project.entity_type(&id).unwrap().clone()).unwrap();
            let after = format!("{:?}", Project::open(&root).unwrap().entity_type(&id).unwrap());
            assert_eq!(before, after);
        }
    }

    #[test]
    fn save_entity_type_validates() {
        let (_dir, mut project) = temp_project();
        let id = slug("character");
        let base = project.entity_type(&id).unwrap().clone();
        let check = |project: &mut Project, change: &dyn Fn(&mut EntityType), needle: &str| {
            let mut ty = base.clone();
            change(&mut ty);
            match project.save_entity_type(&id, ty) {
                Err(Error::Invalid(message)) => assert!(message.contains(needle), "{message}"),
                other => panic!("expected Invalid containing {needle:?}, got {other:?}"),
            }
        };
        check(&mut project, &|t| t.name = "  ".into(), "name");
        check(&mut project, &|t| t.plural = slug("types"), "reserved");
        check(&mut project, &|t| t.plural = slug("locations"), "Location");
        check(&mut project, &|t| t.fields.push(FieldDef::new("", FieldKind::Text)), "no key");
        check(&mut project, &|t| t.fields.push(FieldDef::new("role", FieldKind::Text)), "more than once");
        check(&mut project, &|t| t.fields.push(FieldDef::new("provenance", FieldKind::Text)), "built in");
        check(&mut project, &|t| t.fields.push(FieldDef::new("Eye Colour", FieldKind::Text)), "lowercase");
        check(&mut project, &|t| t.fields.push(FieldDef::new("mood", FieldKind::Enum)), "option");
        assert_eq!(format!("{:?}", project.entity_type(&id).unwrap()), format!("{base:?}"));

        let mut ty = base.clone();
        ty.name = " People ".into();
        ty.fields.push(FieldDef::new("eye_colour_2", FieldKind::Text));
        project.save_entity_type(&id, ty).unwrap();
        assert_eq!(project.entity_type(&id).unwrap().name, "People");
        let names: Vec<_> = project.entity_types().map(|(_, t)| t.name.as_str()).collect();
        assert_eq!(names, vec!["Concept", "Faction", "Item", "Location", "People"]);
    }

    #[test]
    fn changing_plural_moves_the_folder() {
        let (_dir, mut project) = temp_project();
        let id = slug("character");
        let mara = project.create_entity(&id, "Mara").unwrap();
        let mut ty = project.entity_type(&id).unwrap().clone();
        ty.plural = slug("people");
        project.save_entity_type(&id, ty.clone()).unwrap();
        assert!(!project.root().join("bible/characters").exists());
        assert_eq!(project.entity_path(&mara).unwrap(), project.root().join("bible/people/mara.md"));
        assert!(project.entity_path(&mara).unwrap().is_file());
        let reopened = Project::open(project.root()).unwrap();
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
        assert!(reopened.entity(&mara).is_some());

        // A non-empty folder in the way is refused; an empty one isn't.
        let crowd = project.root().join("bible/crowd");
        fs::create_dir_all(&crowd).unwrap();
        fs::write(crowd.join("x.md"), "").unwrap();
        ty.plural = slug("crowd");
        assert!(matches!(project.save_entity_type(&id, ty.clone()), Err(Error::Invalid(_))));
        assert!(project.entity_path(&mara).unwrap().is_file());
        fs::create_dir_all(project.root().join("bible/folk")).unwrap();
        ty.plural = slug("folk");
        project.save_entity_type(&id, ty).unwrap();
        assert!(project.root().join("bible/folk/mara.md").is_file());
    }

    #[test]
    fn change_entity_type_id_updates_sheets_and_refs() {
        let (_dir, mut project) = temp_project();
        let old = slug("character");
        let new = slug("person");
        let mara = project.create_entity(&old, "Mara").unwrap();
        assert!(project.change_entity_type_id(&old, &slug("location")).is_err());

        project.change_entity_type_id(&old, &new).unwrap();
        assert!(project.entity_type(&old).is_none());
        assert!(!project.entity_type_path(&old).exists());
        assert_eq!(project.entity(&mara).unwrap().meta().kind, new);
        let reopened = Project::open(project.root()).unwrap();
        assert!(reopened.problems.is_empty(), "{:?}", reopened.problems);
        assert_eq!(reopened.entity(&mara).unwrap().meta().kind, new);
        assert_eq!(reopened.entity_type(&new).unwrap().plural.as_str(), "characters");
        let faction = reopened.entity_type(&slug("faction")).unwrap();
        let members = faction.fields.iter().find(|f| f.key == "members").unwrap();
        assert_eq!(members.to.as_ref(), Some(&new));

        // A type that refers to itself follows its own rename.
        project.change_entity_type_id(&slug("location"), &slug("place")).unwrap();
        let place = project.entity_type(&slug("place")).unwrap();
        assert_eq!(place.fields.iter().find(|f| f.key == "within").unwrap().to.as_ref(), Some(&slug("place")));
    }

    #[test]
    fn delete_entity_type() {
        let (_dir, mut project) = temp_project();
        let ship = project.create_entity_type("Ship").unwrap();
        let gull = project.create_entity(&ship, "Gull").unwrap();
        assert!(matches!(project.delete_entity_type(&ship), Err(Error::Invalid(_))));
        project.delete_entity(&gull).unwrap();
        project.delete_entity_type(&ship).unwrap();
        assert!(project.entity_type(&ship).is_none());
        assert!(!project.entity_type_path(&ship).exists());
        assert!(!project.root().join("bible/ships").exists());
        assert!(project.delete_entity_type(&ship).is_err());

        // A folder with other files in it is kept.
        let item = slug("item");
        fs::create_dir_all(project.root().join("bible/items")).unwrap();
        fs::write(project.root().join("bible/items/README.txt"), "mine").unwrap();
        project.delete_entity_type(&item).unwrap();
        assert!(project.root().join("bible/items/README.txt").is_file());
    }

    #[test]
    fn set_scene_meta_keeps_prose() {
        let (_dir, mut project) = temp_project();
        let id = first_scene(&project);
        project.save_scene_prose(&id, "The ship came in.").unwrap();
        let mut meta = project.scene(&id).unwrap().meta().clone();
        meta.pov = Some(slug("mara"));
        meta.status = crate::scene::SceneStatus::Revised;
        meta.synopsis = "Arrival.".into();
        project.set_scene_meta(meta.clone()).unwrap();
        let reopened = Project::open(project.root()).unwrap();
        assert_eq!(reopened.scene(&id).unwrap().meta(), &meta);
        assert_eq!(reopened.scene(&id).unwrap().prose(), "The ship came in.");

        let mut untitled = meta.clone();
        untitled.title = " ".into();
        assert!(project.set_scene_meta(untitled).is_err());
        let mut missing = meta.clone();
        missing.id = slug("missing");
        assert!(project.set_scene_meta(missing).is_err());

        let path = project.scene_path(&id);
        fs::write(&path, fs::read_to_string(&path).unwrap() + " More.").unwrap();
        meta.synopsis = "Changed.".into();
        assert!(matches!(project.set_scene_meta(meta), Err(Error::ChangedOnDisk(_))));
    }

    #[test]
    fn dictionary_and_language_checker() {
        let (_dir, project) = temp_project();
        // Settings this version doesn't know survive a save.
        let manifest = project.root().join(MANIFEST_FILE);
        let text = fs::read_to_string(&manifest).unwrap();
        fs::write(&manifest, format!("{text}\n[language]\ndialect = \"british\"\n\n[custom]\nkey = \"kept\"\n"))
            .unwrap();
        let mut project = Project::open(project.root()).unwrap();
        assert_eq!(project.manifest.language.dialect.as_deref(), Some("british"));

        let id = project.create_entity(&Slug::new("character").unwrap(), "Mara Voss").unwrap();
        let mut meta = project.entity(&id).unwrap().meta().clone();
        meta.aliases = vec!["the Voss girl".into(), "Tobin".into()];
        project.save_entity(meta, "").unwrap();

        let prose = "Mara’s boat and Tobin’s net lay at Wexmoor. The colour of the harbour.";
        let flagged = |project: &Project| -> Vec<String> {
            project.language_checker().check(prose).into_iter().map(|d| prose[d.range].to_owned()).collect()
        };
        assert_eq!(flagged(&project), ["Wexmoor"]);

        project.add_to_dictionary(" Wexmoor ").unwrap();
        project.add_to_dictionary("Wexmoor").unwrap();
        project.add_to_dictionary("").unwrap();
        assert_eq!(project.manifest.language.dictionary, ["Wexmoor"]);
        assert_eq!(flagged(&project), Vec::<String>::new());

        let reopened = Project::open(project.root()).unwrap();
        assert_eq!(reopened.manifest.language.dictionary, ["Wexmoor"]);
        assert_eq!(reopened.manifest.language.dialect.as_deref(), Some("british"));
        assert_eq!(flagged(&reopened), Vec::<String>::new());
        let text = fs::read_to_string(&manifest).unwrap();
        assert!(text.contains("[custom]") && text.contains("key = \"kept\""), "{text}");
    }

    #[test]
    fn goals_are_saved_in_the_manifest() {
        let (_dir, project) = temp_project();
        let manifest = project.root().join(MANIFEST_FILE);
        let text = fs::read_to_string(&manifest).unwrap();
        assert!(!text.contains("[goals]"), "no goals, no table: {text}");
        fs::write(&manifest, format!("{text}\n[goals]\nwords = 1000\nsprint = 15\n")).unwrap();
        let mut project = Project::open(project.root()).unwrap();
        assert_eq!(project.manifest.goals.words, Some(1000));

        let mut goals = project.manifest.goals.clone();
        goals.words = Some(90_000);
        goals.deadline = Some("2027-06-30".into());
        goals.daily = Some(1000);
        project.set_goals(goals.clone()).unwrap();
        let reopened = Project::open(project.root()).unwrap();
        assert_eq!(reopened.manifest.goals, goals);
        let text = fs::read_to_string(&manifest).unwrap();
        assert!(text.contains("words = 90000") && text.contains("deadline = \"2027-06-30\""), "{text}");
        assert!(text.contains("sprint = 15"), "keys it doesn't know are kept: {text}");
        assert!(!text.contains("session ="), "unset goals aren't written: {text}");
    }
}
