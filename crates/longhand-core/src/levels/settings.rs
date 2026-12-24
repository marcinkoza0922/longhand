//! `[manuscript]` and `[manuscript.books.<id>]` manifest tables.

use serde::{Deserialize, Serialize};

use super::{Level, Levels};
use crate::Slug;

/// `[manuscript]` in `longhand.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ManuscriptSettings {
    #[serde(rename = "field", skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<crate::fields::Field>,
    #[serde(rename = "level", skip_serializing_if = "is_default_levels")]
    pub levels: Levels,
    /// Disambiguates multiple top-level sibling levels (all `parent = None`)
    /// from legacy parentless linear chains.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub level_tree: bool,
    /// Default stylistic settings (`[manuscript.style]`).
    #[serde(default, skip_serializing_if = "crate::manifest::StyleSettings::is_default")]
    pub style: crate::manifest::StyleSettings,
    /// Default agent guidelines and instructions (`[manuscript.agent]`).
    #[serde(default, skip_serializing_if = "crate::manifest::AgentSettings::is_default")]
    pub agent: crate::manifest::AgentSettings,
    /// Overrides keyed by manuscript section id.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub books: std::collections::BTreeMap<Slug, BookSettings>,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
}

#[derive(Deserialize)]
#[serde(default)]
struct RawManuscriptSettings {
    #[serde(rename = "field")]
    fields: Vec<crate::fields::Field>,
    #[serde(rename = "level")]
    levels: Vec<Level>,
    level_tree: bool,
    style: crate::manifest::StyleSettings,
    agent: crate::manifest::AgentSettings,
    books: std::collections::BTreeMap<Slug, BookSettings>,
    #[serde(flatten)]
    extra: toml::Table,
}

impl Default for RawManuscriptSettings {
    fn default() -> Self {
        Self {
            fields: Vec::new(),
            levels: Vec::new(),
            level_tree: false,
            style: crate::manifest::StyleSettings::default(),
            agent: crate::manifest::AgentSettings::default(),
            books: std::collections::BTreeMap::new(),
            extra: toml::Table::new(),
        }
    }
}

impl<'de> Deserialize<'de> for ManuscriptSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let mut raw = RawManuscriptSettings::deserialize(deserializer)?;
        // Upgrade legacy linear `[[manuscript.level]]` lists that omitted `parent`.
        if !raw.level_tree && raw.levels.len() > 1 && raw.levels.iter().all(|l| l.parent.is_none()) {
            for ix in 1..raw.levels.len() {
                if let Some(prev_id) = raw.levels.get(ix - 1).map(|l| l.id.clone())
                    && let Some(cur) = raw.levels.get_mut(ix)
                {
                    cur.parent = Some(prev_id);
                }
            }
        }
        let levels = Levels::try_from(raw.levels).map_err(serde::de::Error::custom)?;
        let level_tree = levels.needs_tree_flag();
        Ok(Self {
            fields: raw.fields,
            levels,
            level_tree,
            style: raw.style,
            agent: raw.agent,
            books: raw.books,
            extra: raw.extra,
        })
    }
}

/// Missing fields inherit the project defaults independently.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BookSettings {
    #[serde(skip_serializing_if = "crate::templates::Offers::is_empty")]
    pub templates: crate::templates::Offers,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub byline: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
    #[serde(skip_serializing_if = "crate::manifest::Goals::is_default")]
    pub goals: crate::manifest::Goals,
    #[serde(skip_serializing_if = "crate::manifest::StyleSettings::is_default")]
    pub style: crate::manifest::StyleSettings,
    #[serde(skip_serializing_if = "crate::manifest::AgentSettings::is_default")]
    pub agent: crate::manifest::AgentSettings,
    /// Retain the original EPUB identifier across a section id refactor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub epub_id: Option<uuid::Uuid>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

fn is_default_levels(levels: &Levels) -> bool {
    levels == &Levels::default()
}

impl ManuscriptSettings {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}
