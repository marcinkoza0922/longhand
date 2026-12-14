//! A Longhand project: a folder with a `longhand.toml` manifest.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::entity::{self, EntityFile, EntityMeta, EntityType, Provenance, Reference};
use crate::mentions::{Linker, MentionIndex};
use crate::fsutil::{read_to_string, write_atomic};
use crate::manifest::{FORMAT_VERSION, MANIFEST_FILE, Manifest};
use crate::scene::{SCENES_DIR, SceneFile, SceneMeta};
use crate::structure::{Chapter, STRUCTURE_FILE, Structure};
use crate::vcs::Vcs;
use crate::{Error, Result, Slug};

pub const ANNOTATIONS_DIR: &str = "annotations";

/// Folders every new project starts with.
const SCAFFOLD_DIRS: &[&str] = &[
    SCENES_DIR,
    entity::TYPES_DIR,
    "timeline/calendars",
    "timeline/events",
    "knowledge",
    "threads",
    ANNOTATIONS_DIR,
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
    pub problems: Vec<Problem>,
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
            problems: Vec::new(),
        };
        project.load_scenes(&mut problems);
        project.load_bible(&mut problems);
        for scene in project.structure.scenes() {
            if !project.scenes.contains_key(scene) {
                problems.push(Problem {
                    path: project.scene_path(scene),
                    message: format!("structure.toml lists scene {scene}, but its file is missing or unreadable"),
                });
            }
        }
        project.problems = problems;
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
    pub fn overwrite_scene_prose(&mut self, id: &Slug, prose: &str) -> Result<()> {
        let path = self.scene_path(id);
        let scene = self.scenes.get_mut(id).ok_or_else(|| no_scene(id))?;
        scene.set_prose(prose);
        write_atomic(&path, scene.to_text().as_bytes())?;
        self.words.insert(id.clone(), crate::text::word_count(prose));
        Ok(())
    }

    /// Read a scene from disk again, replacing what's in memory.
    pub fn reload_scene(&mut self, id: &Slug) -> Result<()> {
        let path = self.scene_path(id);
        let text = read_to_string(&path)?;
        let fallback = (id.clone(), id.to_string());
        let scene = SceneFile::parse(&path, &text, || SceneMeta::new(fallback.0, fallback.1))?;
        self.words.insert(id.clone(), crate::text::word_count(scene.prose()));
        self.scenes.insert(id.clone(), scene);
        Ok(())
    }

    /// Fail if the scene's file no longer holds what Longhand last read or
    /// wrote. A missing file is not a conflict: saving recreates it.
    fn check_unchanged_on_disk(&self, id: &Slug) -> Result<()> {
        let path = self.scene_path(id);
        let scene = self.scenes.get(id).ok_or_else(|| no_scene(id))?;
        match fs::read_to_string(&path) {
            Ok(on_disk) if on_disk != scene.to_text() => Err(Error::ChangedOnDisk(path)),
            Ok(_) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(Error::io(path, e)),
        }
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
    /// reference to it. In this version the references are the place in
    /// `structure.toml` and the scene's annotations file.
    pub fn change_scene_id(&mut self, id: &Slug, new_id: &Slug) -> Result<()> {
        if id == new_id {
            return Ok(());
        }
        if self.scenes.contains_key(new_id) || self.scene_path(new_id).exists() {
            return Err(Error::Invalid(format!("a scene with the id {new_id} already exists")));
        }
        self.check_unchanged_on_disk(id)?;
        let old_path = self.scene_path(id);
        let mut scene = self.scenes.remove(id).ok_or_else(|| no_scene(id))?;
        let mut meta = scene.meta().clone();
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
        if let Some((c, s)) = self.structure.position(id) {
            self.structure.chapters[c].scenes[s] = new_id.clone();
            self.save_structure()?;
        }
        let annotations = self.root.join(ANNOTATIONS_DIR);
        let (old_notes, new_notes) =
            (annotations.join(format!("{id}.jsonl")), annotations.join(format!("{new_id}.jsonl")));
        if old_notes.exists() {
            fs::rename(&old_notes, &new_notes).map_err(|e| Error::io(&old_notes, e))?;
        }
        fs::remove_file(&old_path).map_err(|e| Error::io(&old_path, e))
    }

    /// Create an empty scene at the end of `chapter`.
    pub fn create_scene(&mut self, chapter: &Slug, title: &str) -> Result<Slug> {
        let len = self.structure.chapter(chapter).map(|c| c.scenes.len());
        let len = len.ok_or_else(|| Error::Invalid(format!("no chapter {chapter}")))?;
        self.create_scene_at(chapter, len, title)
    }

    /// Create an empty scene at `index` in `chapter`.
    pub fn create_scene_at(&mut self, chapter: &Slug, index: usize, title: &str) -> Result<Slug> {
        if self.structure.chapter(chapter).is_none() {
            return Err(Error::Invalid(format!("no chapter {chapter}")));
        }
        let base = Slug::from_title(title).unwrap_or_else(|| Slug::new("scene").expect("valid"));
        let id = Slug::unique(base, |s| self.scenes.contains_key(s) || self.scene_path(s).exists());
        let scene = SceneFile::new(SceneMeta::new(id.clone(), title), "")?;
        write_atomic(&self.scene_path(&id), scene.to_text().as_bytes())?;
        self.scenes.insert(id.clone(), scene);
        self.words.insert(id.clone(), 0);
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

    /// Delete a scene's file and remove it from the manuscript.
    ///
    /// The file is gone from the folder but not from history: callers commit
    /// a snapshot first, so the scene can be restored.
    pub fn delete_scene(&mut self, id: &Slug) -> Result<()> {
        let path = self.scene_path(id);
        if self.structure.unplace(id) {
            self.save_structure()?;
        }
        self.scenes.remove(id);
        self.words.remove(id);
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(Error::io(path, e)),
        }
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
        let _ = id;
        todo!("core agent")
    }

    /// Create an entity of type `kind` named `name`, with an id derived from
    /// the name (unique across all entities). Written as `human`.
    pub fn create_entity(&mut self, kind: &Slug, name: &str) -> Result<Slug> {
        let _ = (kind, name);
        todo!("core agent")
    }

    /// Replace an entity's metadata and prose and write its file; a no-op if
    /// nothing changed. `meta.id` and `meta.kind` must not change (use
    /// [`Self::change_entity_id`]). If anything changed and the entity was
    /// `agent`, it becomes `human` (`docs/design.md` §3, Provenance).
    ///
    /// Fails with [`Error::ChangedOnDisk`] if the file changed on disk since
    /// it was read or written; nothing is written then.
    pub fn save_entity(&mut self, meta: EntityMeta, prose: &str) -> Result<()> {
        let _ = (meta, prose);
        todo!("core agent")
    }

    /// Like [`Self::save_entity`], but writes even if the file changed on disk.
    pub fn overwrite_entity(&mut self, meta: EntityMeta, prose: &str) -> Result<()> {
        let _ = (meta, prose);
        todo!("core agent")
    }

    /// Read an entity from disk again, replacing what's in memory.
    pub fn reload_entity(&mut self, id: &Slug) -> Result<()> {
        let _ = id;
        todo!("core agent")
    }

    /// Set an entity's provenance (e.g. mark it confirmed) without counting
    /// as an edit.
    pub fn set_entity_provenance(&mut self, id: &Slug, provenance: Provenance) -> Result<()> {
        let _ = (id, provenance);
        todo!("core agent")
    }

    /// Change an entity's id: its file name, frontmatter `id`, and every
    /// [`Reference`] to it (scene `pov`, `ref` fields of other entities).
    /// Returns how many references were updated.
    pub fn change_entity_id(&mut self, id: &Slug, new_id: &Slug) -> Result<usize> {
        let _ = (id, new_id);
        todo!("core agent")
    }

    /// Everything that refers to an entity, sorted.
    pub fn references_to(&self, id: &Slug) -> Vec<Reference> {
        let _ = id;
        todo!("core agent")
    }

    /// Delete an entity's file. References to it are left as they are
    /// (callers warn first). Callers commit a snapshot first.
    pub fn delete_entity(&mut self, id: &Slug) -> Result<()> {
        let _ = id;
        todo!("core agent")
    }

    /// Create an entity type named `name` (plural folder derived from it),
    /// starting with an `aliases` list and a `summary` field.
    pub fn create_entity_type(&mut self, name: &str) -> Result<Slug> {
        let _ = name;
        todo!("core agent")
    }

    /// Replace an entity type's definition and write it. If `plural` changed,
    /// its sheets' folder is renamed.
    pub fn save_entity_type(&mut self, id: &Slug, ty: EntityType) -> Result<()> {
        let _ = (id, ty);
        todo!("core agent")
    }

    /// Change a type's id: its file name and the `type` of every sheet.
    pub fn change_entity_type_id(&mut self, id: &Slug, new_id: &Slug) -> Result<()> {
        let _ = (id, new_id);
        todo!("core agent")
    }

    /// Delete an entity type. Refused while it has entities.
    pub fn delete_entity_type(&mut self, id: &Slug) -> Result<()> {
        let _ = id;
        todo!("core agent")
    }

    // ---- Mentions -------------------------------------------------------

    /// Finds entity names in prose; current with the bible.
    pub fn linker(&self) -> &Linker {
        todo!("core agent")
    }

    /// Which scenes mention which entities; current with the saved prose.
    pub fn mentions(&self) -> &MentionIndex {
        todo!("core agent")
    }

    // ---- Scene metadata -------------------------------------------------

    /// Replace a scene's frontmatter (title, pov, status, synopsis, goal…)
    /// and write it, keeping the prose as last saved. `meta.id` must not
    /// change. Fails with [`Error::ChangedOnDisk`] like
    /// [`Self::save_scene_prose`].
    pub fn set_scene_meta(&mut self, meta: SceneMeta) -> Result<()> {
        let _ = meta;
        todo!("core agent")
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
                        extra: Default::default(),
                    }
                };
                match read_to_string(&path).and_then(|text| EntityFile::parse(&path, &text, fallback)) {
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

fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let text = read_to_string(path)?;
    toml::from_str(&text).map_err(|e| Error::parse(path, e))
}

fn write_toml<T: serde::Serialize>(path: &Path, value: &T, what: &'static str) -> Result<()> {
    let text = toml::to_string_pretty(value).map_err(|e| Error::serialize(what, e))?;
    write_atomic(path, text.as_bytes())
}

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
        fs::write(notes.join(format!("{old}.jsonl")), "{}\n").unwrap();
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
}
