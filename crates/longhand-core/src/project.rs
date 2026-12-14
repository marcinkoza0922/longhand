//! A Longhand project: a folder with a `longhand.toml` manifest.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::entity::{self, EntityFile, EntityMeta, EntityType};
use crate::fsutil::{read_to_string, write_atomic};
use crate::manifest::{FORMAT_VERSION, MANIFEST_FILE, Manifest};
use crate::scene::{SCENES_DIR, SceneFile, SceneMeta};
use crate::structure::{Chapter, STRUCTURE_FILE, Structure};
use crate::{Error, Result, Slug};

/// Folders every new project starts with.
const SCAFFOLD_DIRS: &[&str] = &[
    SCENES_DIR,
    entity::TYPES_DIR,
    "timeline/calendars",
    "timeline/events",
    "knowledge",
    "threads",
    "annotations",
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
    pub fn save_scene_prose(&mut self, id: &Slug, prose: &str) -> Result<()> {
        let path = self.scene_path(id);
        let scene = self
            .scenes
            .get_mut(id)
            .ok_or_else(|| Error::Invalid(format!("no scene {id}")))?;
        if scene.prose() == prose {
            return Ok(());
        }
        scene.set_prose(prose);
        write_atomic(&path, scene.to_text().as_bytes())
    }

    /// Create an empty scene at the end of `chapter`.
    pub fn create_scene(&mut self, chapter: &Slug, title: &str) -> Result<Slug> {
        if self.structure.chapter(chapter).is_none() {
            return Err(Error::Invalid(format!("no chapter {chapter}")));
        }
        let base = Slug::from_title(title).unwrap_or_else(|| Slug::new("scene").expect("valid"));
        let id = Slug::unique(base, |s| self.scenes.contains_key(s) || self.scene_path(s).exists());
        let scene = SceneFile::new(SceneMeta::new(id.clone(), title), "")?;
        write_atomic(&self.scene_path(&id), scene.to_text().as_bytes())?;
        self.scenes.insert(id.clone(), scene);
        self.structure.chapter_mut(chapter).expect("checked").scenes.push(id.clone());
        self.save_structure()?;
        Ok(id)
    }

    // ---- Chapters -------------------------------------------------------

    /// Add an empty chapter at the end of the manuscript.
    pub fn create_chapter(&mut self, title: &str) -> Result<Slug> {
        let base = Slug::from_title(title).unwrap_or_else(|| Slug::new("chapter").expect("valid"));
        let id = Slug::unique(base, |s| self.structure.chapter(s).is_some());
        self.structure.chapters.push(Chapter { id: id.clone(), title: title.to_owned(), scenes: Vec::new() });
        self.save_structure()?;
        Ok(id)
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

    // ---- Statistics -----------------------------------------------------

    /// Words in all placed scenes.
    pub fn manuscript_word_count(&self) -> usize {
        self.structure
            .scenes()
            .filter_map(|id| self.scenes.get(id))
            .map(|s| crate::text::word_count(s.prose()))
            .sum()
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
}
