//! Scenes: `manuscript/scenes/<id>.md`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::Slug;
use crate::document::Document;

pub(crate) mod compose;

/// Whether a scene with this prose can be split at `at`: there is text before
/// it and after it, apart from footnotes and scene breaks.
pub fn can_split(prose: &str, at: usize) -> bool {
    compose::split(prose, at).is_some()
}

pub const SCENES_DIR: &str = "manuscript/scenes";

pub type SceneFile = Document<SceneMeta>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneMeta {
    pub id: Slug,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pov: Option<Slug>,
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
            pov: None,
            status: SceneStatus::default(),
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn round_trips_exactly() {
        let text = "---\nid: dockside\ntitle: Dockside\n# a comment the writer left\ntime:\n  at: \"1182-03-14\"\n---\n\nThe ship came in.\n";
        let doc = SceneFile::parse(Path::new("x.md"), text, || unreachable!()).unwrap();
        assert_eq!(doc.meta().id.as_str(), "dockside");
        assert_eq!(doc.meta().status, SceneStatus::Draft);
        assert_eq!(doc.meta().time, Some(crate::story::TimeSpec::at("1182-03-14")));
        assert_eq!(doc.prose(), "The ship came in.\n");
        assert_eq!(doc.to_text(), text);
    }

    #[test]
    fn unknown_fields_survive_meta_changes() {
        let text = "---\nid: a\ntitle: A\nmood: grim\n---\n\nText";
        let mut doc = SceneFile::parse(Path::new("a.md"), text, || unreachable!()).unwrap();
        let mut meta = doc.meta().clone();
        meta.status = SceneStatus::Revised;
        doc.set_meta(meta).unwrap();
        let again = SceneFile::parse(Path::new("a.md"), &doc.to_text(), || unreachable!()).unwrap();
        assert_eq!(again.meta().status, SceneStatus::Revised);
        assert_eq!(again.meta().extra["mood"], serde_json::json!("grim"));
        assert_eq!(again.prose(), "Text");
    }

    #[test]
    fn missing_frontmatter_uses_fallback() {
        let mut doc = SceneFile::parse(Path::new("a.md"), "Bare prose.", || {
            SceneMeta::new(Slug::new("a").unwrap(), "A")
        })
        .unwrap();
        assert_eq!(doc.prose(), "Bare prose.");
        assert_eq!(doc.to_text(), "Bare prose.", "as read, until it changes");
        doc.set_prose("Bare prose.");
        assert!(doc.to_text().starts_with("---\n"));
        assert!(doc.to_text().ends_with("---\n\nBare prose."));
    }
}
