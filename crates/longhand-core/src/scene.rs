//! Scenes: `manuscript/scenes/<id>.html`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Slug;
mod html;
pub use html::SceneFile;
pub(crate) use html::stylesheet;

pub(crate) mod compose;

/// Whether a scene with this prose can be split at `at`: there is text before
/// it and after it, apart from footnotes and scene breaks.
pub fn can_split(prose: &str, at: usize) -> bool {
    compose::split(prose, at).is_some()
}

pub const SCENES_DIR: &str = "manuscript/scenes";

/// The format 4 placeholder for a scene the writer hasn't named.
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
pub struct SceneMeta {
    /// Require a visible separator before this scene when there is preceding prose.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub visible_break: bool,
    pub id: Slug,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<Slug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pov: Option<Slug>,
    /// Optional Codex location (or subtype) where this scene takes place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Slug>,
    /// Optional author override for this scene; inherits from enclosing folder,
    /// manuscript byline, or project author when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default)]
    pub status: SceneStatus,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub synopsis: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<Slug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_words: Option<u32>,
    /// The scene's story time; else the events it depicts give it one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<crate::story::TimeSpec>,
    /// Fields this version doesn't model yet, or that the
    /// writer or an agent added. Kept so they survive a save.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl SceneMeta {
    pub fn new(id: Slug, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            template: None,
            pov: None,
            location: None,
            author: None,
            status: SceneStatus::default(),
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
pub enum SceneStatus {
    Idea,
    Outline,
    #[default]
    Draft,
    Revised,
    Final,
}

impl SceneStatus {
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
