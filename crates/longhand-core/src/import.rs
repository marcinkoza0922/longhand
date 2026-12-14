//! Import (`docs/design.md` §9). Every import first builds an
//! [`ImportPlan`] without touching anything, for the app to show; only
//! [`apply`] or [`new_project`] write it.
//!
//! - [`scrivener`]: a `.scriv` project, into a new project ([`rtf`]
//!   converts its documents).
//! - [`docx`] and [`split::read_markdown`] read a manuscript into a
//!   [`split::SourceDoc`]; [`split::split`] turns it into chapters and
//!   scenes by the writer's [`split::SplitRules`].

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::scene::SceneStatus;
use crate::{Error, Project, Result};

pub mod docx;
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
pub fn apply(_project: &mut Project, _plan: &ImportPlan, _source: &str) -> Result<ImportSummary> {
    Err(Error::Invalid("import isn't built yet".into()))
}

/// Create a project in `dir` (which must not exist or be empty) holding
/// only `plan`: unlike [`Project::create`], with no starting chapter.
pub fn new_project(_dir: &Path, _title: &str, _plan: &ImportPlan, _source: &str) -> Result<(Project, ImportSummary)> {
    Err(Error::Invalid("import isn't built yet".into()))
}
