//! Document prose and metadata in `manuscript/scenes/<id>.html`. The
//! filename stem is the document ID, independent of the binder section ID.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Slug;
mod html;
pub use html::DocumentFile;
pub(crate) use html::stylesheet;

pub(crate) mod compose;

/// A document can split at `at` if there is text on both sides after
/// accounting for footnotes and scene breaks.
pub fn can_split(prose: &str, at: usize) -> bool {
    can_split_with_spans(prose, at, &crate::markdown::spans(prose))
}

/// Check a live cursor using the document's already parsed Markdown.
pub fn can_split_with_spans(prose: &str, at: usize, spans: &[crate::markdown::Span]) -> bool {
    compose::split_ranges(prose, at, spans).is_some()
}

pub const SCENES_DIR: &str = "manuscript/scenes";

/// The format 4 placeholder retained for untitled documents.
pub const UNTITLED: &str = "Untitled scene";

/// The reserved slug for the built-in narrator POV (not a codex character).
pub const NARRATOR_ID: &str = "narrator";

/// The display label for the built-in narrator POV.
pub const NARRATOR_NAME: &str = "Narrator";

/// Returns the reserved [`Slug`] for the built-in narrator POV.
pub fn narrator_slug() -> Slug {
    Slug::new(NARRATOR_ID).expect("narrator is a valid slug")
}

/// Whether `name` is "Narrator" or a common equivalent.
pub fn is_narrator_name(name: &str) -> bool {
    let normalized = name.trim().to_ascii_lowercase();
    let base = normalized.strip_prefix("the ").unwrap_or(&normalized);
    matches!(base, "narrator" | "omniscient" | "omniscient narrator" | "storyteller")
}

/// Whether the built-in narrator option should be included alongside the given
/// `(id, name)` character entries.
pub fn should_include_narrator(characters: impl IntoIterator<Item = (impl AsRef<str>, impl AsRef<str>)>) -> bool {
    !characters.into_iter().any(|(id, name)| id.as_ref() == NARRATOR_ID || is_narrator_name(name.as_ref()))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DocumentMeta {
    /// Require a visible scene break before this document when prose precedes it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub visible_break: bool,
    pub id: Slug,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<Slug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pov: Option<Slug>,
    /// Optional Codex location (or subtype) where this document takes place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Slug>,
    /// Optional document author. A blank inherits from the binder item,
    /// ancestor folders and bylines (docs/spec/project.md#project-019).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default)]
    pub status: DocumentStatus,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub synopsis: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<Slug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_words: Option<u32>,
    /// The document's story time; else the events it depicts give it one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<crate::story::TimeSpec>,
    /// Fields this version doesn't model yet, or that the
    /// writer or an agent added. Kept so they survive a save.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl DocumentMeta {
    pub fn new(id: Slug, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            template: None,
            pov: None,
            location: None,
            author: None,
            status: DocumentStatus::default(),
            visible_break: false,
            synopsis: String::new(),
            threads: Vec::new(),
            goal_words: None,
            time: None,
            extra: BTreeMap::new(),
        }
    }
}

/// Ordered from `Idea` to `Final`, so an export can keep "revised and up".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DocumentStatus {
    Idea,
    Outline,
    #[default]
    Draft,
    Revised,
    Final,
}

impl DocumentStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idea => "Idea",
            Self::Outline => "Outline",
            Self::Draft => "Draft",
            Self::Revised => "Revised",
            Self::Final => "Final",
        }
    }
}
