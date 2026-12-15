//! Import (`docs/design/import-export/import.md`). Every import first builds an
//! [`ImportPlan`] without touching anything, for the app to show; only
//! [`apply`] or [`new_project`] write it.
//!
//! - [`scrivener`]: a `.scriv` project, into a new project ([`rtf`]
//!   converts its documents).
//! - [`docx`] and [`split::read_markdown`] read a manuscript into a
//!   [`split::SourceDoc`]; [`split::split`] turns it into chapters and
//!   scenes by the writer's [`split::SplitRules`].

use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::scene::SceneStatus;
use crate::{Error, Project, Result};

pub mod docx;
mod emphasis;
pub mod rtf;
pub mod scrivener;
pub mod split;

/// What an import would write.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportPlan {
    pub chapters: Vec<PlannedChapter>,
    /// Markdown files for `notes/`.
    pub notes: Vec<PlannedNote>,
    /// Files copied into `research/`.
    pub research: Vec<PlannedFile>,
    /// What was dropped or changed, for the writer to read before
    /// importing ("3 parts flattened; their titles are lost").
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlannedChapter {
    pub title: String,
    pub scenes: Vec<PlannedScene>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlannedScene {
    pub title: String,
    /// The prose, in Longhand's Markdown dialect.
    pub prose: String,
    pub synopsis: String,
    /// `None` keeps the default (draft).
    pub status: Option<SceneStatus>,
    /// Frontmatter Longhand doesn't model, kept (`label`,
    /// `scrivener_status`, `compile: false`).
    pub extra: BTreeMap<String, serde_json::Value>,
    /// The document's notes, for `notes/<scene id>.md`.
    pub notes: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedNote {
    /// Relative to `notes/`, ending in `.md`.
    pub path: PathBuf,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedFile {
    /// Where to copy it from.
    pub source: PathBuf,
    /// Relative to `research/`.
    pub dest: PathBuf,
}

impl ImportPlan {
    pub fn scene_count(&self) -> usize {
        self.chapters.iter().map(|c| c.scenes.len()).sum()
    }

    pub fn word_count(&self) -> usize {
        self.chapters.iter().flat_map(|c| &c.scenes).map(|s| crate::text::word_count(&s.prose)).sum()
    }
}

/// What [`apply`] wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportSummary {
    pub chapters: usize,
    pub scenes: usize,
    pub notes: usize,
    pub research: usize,
    /// The commit message for the import: "Imported 42 scenes from
    /// Harbour.scriv".
    pub message: String,
}

/// Write `plan` into `project`, its chapters after the last one. Scene
/// ids come from titles like a new scene's; notes and research files
/// never overwrite (" 2" is added to the name). `source` names what was
/// imported, for the summary's message. The caller commits.
///
/// A scene's own notes go to `notes/<scene id>.md`, under a line that
/// links back to the scene.
pub fn apply(project: &mut Project, plan: &ImportPlan, source: &str) -> Result<ImportSummary> {
    // Check every path before writing anything, so a bad plan writes nothing.
    let notes: Vec<(PathBuf, &str)> =
        plan.notes.iter().map(|n| Ok((safe_relative(&n.path)?, n.text.as_str()))).collect::<Result<_>>()?;
    let research: Vec<(&Path, PathBuf)> = plan
        .research
        .iter()
        .map(|f| {
            if !f.source.is_file() {
                return Err(Error::Invalid(format!("{} isn't a file", f.source.display())));
            }
            Ok((f.source.as_path(), safe_relative(&f.dest)?))
        })
        .collect::<Result<_>>()?;

    let mut summary = ImportSummary::default();
    for chapter in &plan.chapters {
        let title = non_empty(&chapter.title, "Untitled chapter");
        let chapter_id = project.create_chapter(title)?;
        summary.chapters += 1;
        for (index, scene) in chapter.scenes.iter().enumerate() {
            let title = non_empty(&scene.title, "Untitled scene");
            let id = project.create_scene_with(&chapter_id, index, title, &scene.prose, |meta| {
                meta.synopsis = scene.synopsis.clone();
                if let Some(status) = scene.status {
                    meta.status = status;
                }
                meta.extra.extend(scene.extra.iter().map(|(k, v)| (k.clone(), v.clone())));
            })?;
            summary.scenes += 1;
            if let Some(text) = scene.notes.as_deref().filter(|t| !t.trim().is_empty()) {
                let label = title.replace('[', "\\[").replace(']', "\\]");
                let link = format!("Notes for [{label}](../{}/{id}.md)\n\n", crate::scene::SCENES_DIR);
                let text = format!("{link}{}\n", text.trim_end());
                write_new(&project.root().join("notes"), Path::new(&format!("{id}.md")), text.as_bytes())?;
                summary.notes += 1;
            }
        }
    }
    for (path, text) in notes {
        write_new(&project.root().join("notes"), &path, text.as_bytes())?;
        summary.notes += 1;
    }
    for (source, dest) in research {
        let target = unique_path(&project.root().join("research").join(&dest));
        if let Some(dir) = target.parent() {
            fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        fs::copy(source, &target).map_err(|e| Error::io(source, e))?;
        summary.research += 1;
    }
    let scenes = if summary.scenes == 1 { "scene" } else { "scenes" };
    summary.message = format!("Imported {} {scenes} from {source}", summary.scenes);
    Ok(summary)
}

/// Create a project in `dir` (which must not exist or be empty) holding
/// only `plan`: unlike [`Project::create`], with no starting chapter.
pub fn new_project(dir: &Path, title: &str, plan: &ImportPlan, source: &str) -> Result<(Project, ImportSummary)> {
    let mut project = Project::create(dir, title)?;
    let chapters: Vec<_> = project.structure.chapters.iter().map(|c| c.id.clone()).collect();
    for chapter in chapters {
        for scene in project.delete_chapter(&chapter)? {
            project.delete_scene(&scene)?;
        }
    }
    let summary = apply(&mut project, plan, source)?;
    Ok((project, summary))
}

fn non_empty<'a>(text: &'a str, fallback: &'a str) -> &'a str {
    if text.trim().is_empty() { fallback } else { text.trim() }
}

/// `path` as a relative path that stays inside its folder: only its
/// normal parts, no `..`, root or drive.
fn safe_relative(path: &Path) -> Result<PathBuf> {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => out.push(name),
            Component::CurDir => {}
            Component::Prefix(_) | Component::RootDir | Component::ParentDir => {
                return Err(Error::Invalid(format!("{} isn't a path inside the project", path.display())));
            }
        }
    }
    if out.as_os_str().is_empty() {
        return Err(Error::Invalid("an imported file has no name".into()));
    }
    Ok(out)
}

/// Write a new file at `dir/path`, or beside it if that's taken.
fn write_new(dir: &Path, path: &Path, contents: &[u8]) -> Result<PathBuf> {
    let target = unique_path(&dir.join(path));
    crate::fsutil::write_atomic(&target, contents)?;
    Ok(target)
}

/// `path`, or the first of "name 2.ext", "name 3.ext"… that doesn't exist.
fn unique_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..)
        .map(|n| path.with_file_name(format!("{stem} {n}{ext}")))
        .find(|p| !p.exists())
        .expect("some name is free")
}

#[cfg(test)]
mod tests;
