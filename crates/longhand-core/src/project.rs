//! A Longhand project: a folder with a `longhand.toml` manifest.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::annotation::{ANNOTATIONS_DIR, SceneAnnotations};
use crate::entity::{self, EntityFile, EntityMeta, EntityType};
use crate::fsutil::{read_to_string, write_atomic};
use crate::mentions::{Linker, MentionIndex};
use crate::manifest::{MANIFEST_FILE, Manifest};
use crate::scene::{SCENES_DIR, SceneFile};
use crate::structure::{STRUCTURE_FILE, Structure};
use crate::vcs::Vcs;
use crate::{Error, Result, Slug};

/// Folders every new project starts with.
const SCAFFOLD_DIRS: &[&str] = &[
    SCENES_DIR,
    entity::TYPES_DIR,
    "codex/calendars",
    "codex/events",
    "codex/facts",
    "codex/facts/groups",
    "threads",
    ANNOTATIONS_DIR,
    crate::review::ENTRY_ANNOTATIONS_DIR,
    crate::issue::ISSUES_DIR,
    crate::record_suggestion::SUGGESTIONS_DIR,
    crate::note::NOTES_DIR,
    "research",
    "stats",
];

/// Something wrong with a file that didn't stop the project from opening.
///
/// A broken file is skipped and reported, never rewritten, so a typo in one
/// scene's metadata can't cost the writer anything.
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
    entry_feedback: BTreeMap<Slug, feedback::Sidecar>,
    pub problems: Vec<Problem>,
    /// What [`Self::refresh`] last saw of each file.
    disk: refresh::DiskCache,
    /// Calendars, events, facts and threads.
    story: StoryStore,
    /// Units, coordinate frames, travel modes, and pairwise routes.
    world: WorldStore,
    findings: findings::FindingStore,
    reviews: BTreeMap<Slug, reviews::SceneReviews>,
    notes: notes::NoteStore,
    pub(crate) research: BTreeMap<String, crate::research::Entry>,
}

impl Project {
    /// Create a new project in `dir`, which must not exist or must be empty.
    /// The project starts with the default levels (`Part › Chapter › Scene`)
    /// and one chapter containing one empty scene.
    pub fn create(dir: impl AsRef<Path>, title: impl Into<String>) -> Result<Self> {
        Self::create_with_levels(dir, title, crate::levels::Levels::default())
    }

    /// Create a new project in `dir` with the chosen structural [`crate::levels::Levels`].
    /// Starts with one empty text file in the primary leaf level (inside a
    /// chapter container when the leaf is a non-heading level like `Scene`,
    /// and inside a first manuscript named after `title` if the schema has a
    /// manuscript level).
    pub fn create_with_levels(
        dir: impl AsRef<Path>,
        title: impl Into<String>,
        levels: crate::levels::Levels,
    ) -> Result<Self> {
        Self::create_with_levels_and_specials(dir, title, levels, None, &[], None)
    }

    /// Create a new project in `dir` from a [`crate::levels::ProjectPreset`]
    /// and optional front/back-matter [`crate::levels::SpecialLeaf`] nodes.
    /// Front-matter leaf files are placed before the starter chapter, and
    /// back-matter leaf files after it.
    pub fn create_with_preset(
        dir: impl AsRef<Path>,
        title: impl Into<String>,
        preset: crate::levels::ProjectPreset,
        specials: &[crate::levels::SpecialLeaf],
    ) -> Result<Self> {
        Self::create_with_levels_and_specials(dir, title, crate::levels::Levels::default(), Some(preset), specials, None)
    }

    /// Create a project with a chosen structure preset, optional special leaf
    /// sections, and an explicit list of initial Codex entity types.
    pub fn create_with_setup(
        dir: impl AsRef<Path>,
        title: impl Into<String>,
        preset: crate::levels::ProjectPreset,
        specials: &[crate::levels::SpecialLeaf],
        entity_types: &[(Slug, EntityType)],
    ) -> Result<Self> {
        Self::create_with_levels_and_specials(dir, title, crate::levels::Levels::default(), Some(preset), specials, Some(entity_types))
    }

    fn create_with_levels_and_specials(
        dir: impl AsRef<Path>,
        title: impl Into<String>,
        levels: crate::levels::Levels,
        preset: Option<crate::levels::ProjectPreset>,
        specials: &[crate::levels::SpecialLeaf],
        entity_types: Option<&[(Slug, EntityType)]>,
    ) -> Result<Self> {
        let title = title.into();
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
        match entity_types {
            Some(types) => {
                for (id, ty) in types {
                    let disk = if entity::builtins::is_builtin_top_level(id) {
                        entity::builtins::overlay_for_disk(id, ty)
                    } else {
                        ty.clone()
                    };
                    write_toml(&root.join(entity::TYPES_DIR).join(format!("{id}.toml")), &disk, "entity type")?;
                }
            }
            None => {
                for (id, ty) in entity::builtins::builtin_types() {
                    let disk = entity::builtins::overlay_for_disk(&id, &ty);
                    write_toml(&root.join(entity::TYPES_DIR).join(format!("{id}.toml")), &disk, "entity type")?;
                }
                for (id, ty) in entity::builtins::default_subtypes() {
                    write_toml(&root.join(entity::TYPES_DIR).join(format!("{id}.toml")), &ty, "entity type")?;
                }
            }
        }

        let mut manifest = Manifest::new(title.clone());
        if levels.has_manuscripts() {
            manifest.format = manifest.format.max(crate::manifest::SERIES_FORMAT);
        }
        manifest.manuscript.level_tree = levels.needs_tree_flag();
        manifest.manuscript.levels = levels;
        write_toml(&root.join(MANIFEST_FILE), &manifest, "manifest")?;
        write_toml(&root.join(STRUCTURE_FILE), &Structure::default(), "structure")?;

        let mut project = Self::open(&root)?;
        if let Some(preset) = preset {
            project.start_preset(preset, specials)?;
        } else {
            let leaf = project.levels().lowest().clone();
            let ms_id = if let Some(ms) = project.levels().manuscript_ancestor(&leaf.id).map(|m| m.id.clone()) {
                Some(project.create_section(&ms, &title, None)?)
            } else {
                None
            };
            let parent_chapter = if !leaf.in_book
                && let Some(parent_id) = leaf.parent.clone()
                && !project.levels().is_manuscript(&parent_id)
                && let Some(parent_level) = project.levels().get(&parent_id).cloned()
            {
                Some(project.create_section(&parent_level.id, &format!("{} 1", parent_level.name), ms_id.as_ref())?)
            } else {
                ms_id.clone()
            };
            if let Some(parent) = parent_chapter {
                if !leaf.in_book {
                    project.create_leaf_item(&leaf.id, crate::scene::UNTITLED, Some(&parent), None, "", |_| {})?;
                } else {
                    let first_title = if project.levels().is_manuscript(&leaf.id) {
                        title
                    } else {
                        format!("{} 1", leaf.name)
                    };
                    project.create_leaf_item(&leaf.id, &first_title, Some(&parent), None, "", |_| {})?;
                }
            } else {
                let first_title = if project.levels().is_manuscript(&leaf.id) {
                    title
                } else if !leaf.in_book {
                    crate::scene::UNTITLED.to_owned()
                } else {
                    format!("{} 1", leaf.name)
                };
                project.create_leaf_item(&leaf.id, &first_title, None, None, "", |_| {})?;
            }
        }

        let mut vcs = Vcs::open_or_init(&root)?;
        let author = vcs.author(&project.manifest.author);
        vcs.commit_all(None, &author, &project.manifest.versioning)?;
        Ok(project)
    }

    /// Open a project from its folder or from its `longhand.toml`.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::load(path.as_ref(), true)
    }

    /// Load saved data for a background reader without touching client
    /// files or interfering with recovery in the live workspace.
    pub(crate) fn saved_snapshot(root: &Path) -> Result<Self> {
        Self::load(root, false)
    }

    fn load(path: &Path, initialize: bool) -> Result<Self> {
        let root = if path.file_name().is_some_and(|n| n == MANIFEST_FILE) {
            path.parent().unwrap_or(Path::new(".")).to_path_buf()
        } else {
            path.to_path_buf()
        };
        review_format::check(&root)?;
        if initialize { references::recover(&root)?; }
        let manifest_path = root.join(MANIFEST_FILE);
        if !manifest_path.is_file() {
            return Err(Error::NotAProject(root));
        }
        let manifest: Manifest = read_toml(&manifest_path)?;
        manifest.check_format()?;
        review_format::check_version(&root, manifest.format)?;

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
            entry_feedback: BTreeMap::new(),
            problems: Vec::new(),
            disk: Default::default(),
            story: Default::default(),
            world: Default::default(),
            findings: Default::default(),
            reviews: Default::default(),
            notes: Default::default(),
            research: Default::default(),
        };
        project.load_scenes_and_codex(&mut problems);
        if project.structure.normalize_legacy(&project.manifest.manuscript.levels) {
            for section in &mut project.structure.sections {
                if section.is_file(&project.manifest.manuscript.levels)
                    && let [scene_id] = section.scenes.as_slice()
                    && let Some(scene) = project.scenes.get(scene_id)
                {
                    section.title = scene.meta().title.clone();
                }
            }
        }
        project.load_annotations(&mut problems);
        project.load_entry_feedback(&mut problems);
        project.load_story(&mut problems);
        project.load_world(&mut problems);
        project.load_findings(&mut problems);
        project.load_reviews(&mut problems);
        project.load_notes(&mut problems);
        project.refresh_research();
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
        if initialize {
            problems.extend(project.stylesheet_problem(None));
            problems.extend(crate::generated::update_client_files(&project.root));
        }
        problems.extend(project.structure_problems());
        project.problems = problems;
        // A failed refresh is recorded in problems and can be retried.
        if initialize {
            project.refresh_guidance().ok();
        }
        project.check_templates();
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
}

const PARALLEL_BATCH: usize = 16;

/// Reuse the same workers for files and mention indexing. On machines
/// with many cores, starting a worker per logical CPU costs more than
/// the saved parsing time. Keep the loader independent of Rayon's global pool.
fn loader_pool(len: usize) -> Option<&'static rayon::ThreadPool> {
    static POOL: LazyLock<Option<rayon::ThreadPool>> = LazyLock::new(|| {
        // If worker creation is unavailable, read the files on the caller.
        let workers = std::thread::available_parallelism().ok()?.get().min(8);
        if workers == 1 {
            return None;
        }
        rayon::ThreadPoolBuilder::new().num_threads(workers).build().ok()
    });
    if len < PARALLEL_BATCH { None } else { POOL.as_ref() }
}

/// Parse independent files in the shared worker pool. Collect in input order
/// so duplicate IDs, problems and suggestions have deterministic ordering.
fn map_batch<T: Send, U: Send>(items: Vec<T>, f: impl Fn(T) -> U + Send + Sync) -> Vec<U> {
    use rayon::prelude::*;
    if let Some(pool) = loader_pool(items.len()) {
        pool.install(|| items.into_par_iter().with_min_len(4).map(f).collect())
    } else {
        items.into_iter().map(f).collect()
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
        if path.extension().is_none_or(|e| e != ext) {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
        if stem.starts_with('.') {
            continue; // editor swap files, our own temp files
        }
        let is_file = entry
            .file_type()
            .map_or_else(|_| path.is_file(), |ft| ft.is_file() || (ft.is_symlink() && path.is_file()));
        if !is_file {
            continue;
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

fn no_entity(id: &Slug) -> Error {
    Error::Invalid(format!("no entity {id}"))
}

fn no_type(id: &Slug) -> Error {
    Error::Invalid(format!("no entity type {id}"))
}

/// Fail if `path` no longer holds `expected`, what Longhand last read or
/// wrote. An ordinary save cannot recreate a file removed outside the app.
fn check_file_unchanged(path: &Path, expected: &str) -> Result<()> {
    match fs::read_to_string(path) {
        Ok(on_disk) if on_disk != expected => Err(Error::ChangedOnDisk(path.to_path_buf())),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(Error::ChangedOnDisk(path.to_path_buf())),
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

fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let text = read_to_string(path)?;
    toml::from_str(&text).map_err(|e| Error::parse(path, e))
}

fn write_toml<T: serde::Serialize>(path: &Path, value: &T, what: &'static str) -> Result<()> {
    let text = toml::to_string_pretty(value).map_err(|e| Error::serialize(what, e))?;
    write_atomic(path, text.as_bytes())
}

mod agent_writes;
mod planning;
mod items;
pub use items::ItemSettings;
mod annotations;
mod entities;
mod navigation;
pub use navigation::neighbours;
mod feedback;
mod entity_types;
pub use entity_types::{DeleteTypeEntries, DeleteTypeOutcome, TypeDeletionImpact};
#[cfg(test)]
pub(crate) fn older_format(project: Project) -> Project {
    let path = project.root().join(MANIFEST_FILE);
    let text = fs::read_to_string(&path).unwrap();
    fs::write(path, text.replace("format = 13", "format = 4")).unwrap();
    Project::open(project.root()).unwrap()
}

pub(crate) mod findings;
mod mentions;
pub(crate) mod notes;
pub(crate) mod references;
pub use notes::EntityUses;
mod refresh;
mod replace;
pub use refresh::ExternalChanges;
mod reviews;
mod scenes;
mod templates;
mod series;
pub mod edition;
mod review_format;
pub(crate) mod sections;
pub use sections::ChapterPlace;
mod settings;
mod split_merge;
mod combine;
pub(crate) mod story;
pub use story::{Stored, StoryReference, StoryStore, StoryTarget};
pub(crate) mod world;
pub use world::WorldStore;

#[cfg(test)]
mod annotation_tests;
#[cfg(test)]
mod finding_tests;

#[cfg(test)]
mod tests;
