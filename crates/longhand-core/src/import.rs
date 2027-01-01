//! Import (`docs/design/import-export/import.md`). Every import first builds an
//! [`ImportPlan`] without touching anything, for the app to show; only
//! [`apply`] or [`new_project`] write it.
//!
//! - [`scrivener`]: a `.scriv` project, into a new project ([`rtf`]
//!   converts its documents).
//! - [`docx`], [`odt`] and [`split::read_markdown`] read a manuscript into a
//!   [`split::SourceDoc`]; [`split::split`] turns it into chapters and
//!   scenes by the writer's [`split::SplitRules`].

use std::collections::BTreeMap;
use std::fs;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use crate::note::NOTES_DIR;
use crate::scene::DocumentStatus;
use crate::{Error, Project, Result, Slug};

pub mod clipboard;
pub mod docx;
mod draft;
mod emphasis;
mod inline;
pub mod odt;
mod package;
pub mod returned;
pub mod rtf;
pub mod scrivener;
pub mod split;
mod warnings;

/// What an import would write.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportPlan {
    /// Group scenes by input file for the preview, without creating folders.
    pub flat: bool,
    pub chapters: Vec<PlannedChapter>,
    /// The parts and the like that the chapters are in, in reading order,
    /// one before those inside it. Ranges are inside each other or apart,
    /// and none is empty.
    pub sections: Vec<PlannedSection>,
    /// Markdown files for `notes/`.
    pub notes: Vec<PlannedNote>,
    /// Files copied into `research/`.
    pub research: Vec<PlannedFile>,
    /// What was dropped or changed, for the writer to read before
    /// importing ("2 folders flattened; their titles are lost").
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlannedChapter {
    pub title: String,
    pub scenes: Vec<PlannedScene>,
}

/// A section above the chapters.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlannedSection {
    pub title: String,
    /// How many levels above the chapters': 1 for the one next to theirs.
    pub up: usize,
    /// The chapters in it, as indices in [`ImportPlan::chapters`].
    pub chapters: Range<usize>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlannedScene {
    pub title: String,
    /// The prose, in Longhand's Markdown dialect.
    pub prose: String,
    pub synopsis: String,
    /// `None` keeps the default (draft).
    pub status: Option<DocumentStatus>,
    /// Frontmatter Longhand doesn't model, kept (`label`,
    /// `scrivener_status`, `compile: false`).
    pub extra: BTreeMap<String, serde_json::Value>,
    /// The document's notes, for `notes/<document id>.md`.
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
    /// The sections that begin with chapter `index`, the highest first.
    pub fn sections_at(&self, index: usize) -> impl Iterator<Item = &PlannedSection> {
        self.sections.iter().filter(move |s| s.chapters.start == index)
    }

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
    /// Parts and the like.
    pub sections: usize,
    pub chapters: usize,
    pub scenes: usize,
    pub notes: usize,
    pub research: usize,
    /// The commit message for the import: "Imported 42 scenes from
    /// Harbour.scriv".
    pub message: String,
}

/// Write `plan` into `project`, its chapters after the last one. Document
/// IDs come from their titles. Notes and research files
/// never overwrite (" 2" is added to the name). `source` names what was
/// imported, for the summary's message. The caller commits.
///
/// The plan's parts become sections of the project's levels, counted from
/// the one above the lowest; what the project has no level for is left out.
///
/// A document's own notes go to `notes/<document id>.md`, under a line
/// that links back to the document.
pub fn apply(project: &mut Project, plan: &ImportPlan, source: &str) -> Result<ImportSummary> {
    apply_into(project, plan, source, None)
}

/// Append to the selected book. A missing or stale destination fails before
/// writing the first chapter.
pub fn apply_into(project: &mut Project, plan: &ImportPlan, source: &str, manuscript: Option<&Slug>) -> Result<ImportSummary> {
    if project.book_section(manuscript)?.is_some_and(|s| s.is_file(project.levels())) {
        return Err(Error::Invalid("Convert this document to a folder before importing into it.".into()));
    }
    apply_at(project, plan, source, manuscript, None)
}

/// Insert the preview at a direct child position. Only top-level items in
/// the plan advance the cursor. Nested children append to their new folder.
pub fn apply_at(
    project: &mut Project,
    plan: &ImportPlan,
    source: &str,
    manuscript: Option<&Slug>,
    at: Option<usize>,
) -> Result<ImportSummary> {
    use crate::structure::CollationHint;
    project.structure.check_folder_parent(manuscript, project.levels())?;
    let mut cursor = at;
    if at.is_some_and(|n| n > project.structure.direct_children(manuscript).len()) {
        return Err(Error::Invalid("Choose a new import position.".into()));
    }
    let mut next = || {
        cursor.as_mut().map(|n| {
            let at = *n;
            *n += 1;
            at
        })
    };
    let modern = plan.flat
        || at.is_some()
        || project.structure.has_format_11()
        || project.structure.has_roles()
        || project.structure.sections.is_empty();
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
    let levels = project.levels().clone();
    // The sections made so far, by their index in the plan.
    let mut made: BTreeMap<usize, Slug> = BTreeMap::new();
    for (index, chapter) in plan.chapters.iter().enumerate() {
        let mut inside = manuscript.cloned();
        for (ix, section) in plan.sections.iter().enumerate().filter(|(_, s)| s.chapters.contains(&index)) {
            if let Some(id) = made.get(&ix) {
                inside = Some(id.clone());
                continue;
            }
            let title = non_empty(&section.title, "Untitled");
            let id = if modern {
                let hint = match section.up {
                    1 => Some(CollationHint::Part),
                    2 => Some(CollationHint::Book),
                    3 => Some(CollationHint::Volume),
                    _ => None,
                };
                let pos = if inside.as_ref() == manuscript { next() } else { None };
                project.new_folder(title, inside.as_ref(), pos, hint)?
            } else {
                let divisions = levels.divisions();
                let Some(level) = divisions.iter().nth_back(section.up.saturating_sub(1)) else { continue };
                project.append_section(&level.id, title, inside.as_ref())?
            };
            made.insert(ix, id.clone());
            inside = Some(id);
            summary.sections += 1;
        }
        let title = non_empty(&chapter.title, "Untitled chapter");
        let chapter_id = if plan.flat {
            inside
        } else {
            summary.chapters += 1;
            Some(if modern {
                let pos = if inside.as_ref() == manuscript { next() } else { None };
                project.new_folder(title, inside.as_ref(), pos, Some(CollationHint::Chapter))?
            } else {
                project.append_section(&levels.chapter_level().id, title, inside.as_ref())?
            })
        };
        for (index, scene) in chapter.scenes.iter().enumerate() {
            let title = non_empty(&scene.title, crate::scene::UNTITLED);
            let compile_off = scene.extra.get("compile").and_then(serde_json::Value::as_bool) == Some(false);
            let id = if modern {
                let pos = if plan.flat { next() } else { Some(index) };
                project.new_document(title, chapter_id.as_ref(), pos, None, &scene.prose, |meta| {
                    meta.synopsis = scene.synopsis.clone();
                    if let Some(status) = scene.status {
                        meta.status = status;
                    }
                    meta.extra.extend(scene.extra.iter().map(|(k, v)| (k.clone(), v.clone())));
                })?
            } else {
                project.insert_document_with(
                    chapter_id.as_ref().expect("legacy plans always create chapters"),
                    index,
                    title,
                    &scene.prose,
                    |meta| {
                        meta.synopsis = scene.synopsis.clone();
                        if let Some(status) = scene.status {
                            meta.status = status;
                        }
                        meta.extra.extend(scene.extra.iter().map(|(k, v)| (k.clone(), v.clone())));
                    },
                )?
            };
            if compile_off && let Some(sec_id) = project.structure.section_of(&id).map(|s| s.id.clone()) {
                project.set_section_excluded(&sec_id, true)?;
            }
            summary.scenes += 1;
            if let Some(text) = scene.notes.as_deref().filter(|t| !t.trim().is_empty()) {
                let label = title.replace('[', "\\[").replace(']', "\\]");
                let link = format!("Notes for [{label}](../{}/{id}.html)\n\n", crate::scene::SCENES_DIR);
                let text = format!("{link}{}\n", text.trim_end());
                write_new(&project.root().join(NOTES_DIR), Path::new(&format!("{id}.md")), text.as_bytes())?;
                summary.notes += 1;
            }
        }
    }
    for (path, text) in notes {
        write_new(&project.root().join(NOTES_DIR), &path, text.as_bytes())?;
        summary.notes += 1;
    }
    // What can't be read was reported when the project opened; these can.
    project.load_notes(&mut Vec::new());
    for (source, dest) in research {
        let target = unique_path(&project.root().join("research").join(&dest));
        if let Some(dir) = target.parent() {
            fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        fs::copy(source, &target).map_err(|e| Error::io(source, e))?;
        summary.research += 1;
    }
    if summary.research > 0 {
        project.refresh_research();
    }
    let item = if plan.flat { "document" } else { "scene" };
    let suffix = if summary.scenes == 1 { "" } else { "s" };
    summary.message = format!("Imported {} {item}{suffix} from {source}", summary.scenes);
    Ok(summary)
}

/// Create a project in `dir` (which must not exist or be empty) holding
/// only `plan`: unlike [`Project::create`], with no starting chapter.
pub fn new_project(dir: &Path, title: &str, plan: &ImportPlan, source: &str) -> Result<(Project, ImportSummary)> {
    let mut project = Project::create(dir, title)?;
    while let Some(section) = project.structure.sections.first().map(|c| c.id.clone()) {
        for document in project.delete_section(&section)? {
            project.delete_document(&document)?;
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
