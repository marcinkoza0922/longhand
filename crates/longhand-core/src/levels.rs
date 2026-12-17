//! The manuscript's levels above the scene, the writer's own schema
//! (`[[manuscript.level]]` in `longhand.toml`): Part › Chapter by default
//! (`docs/design/sections/manuscript-levels.md`).

use serde::{Deserialize, Serialize};

use crate::{Error, Result, Slug};

/// More would leave headings inside scenes no room under the levels'.
pub const MAX_LEVELS: usize = 4;

/// Schemas the writer can choose as a whole, by their levels' names from
/// the top down.
pub const PRESETS: &[&[&str]] = &[&["Chapter"], &["Part", "Chapter"], &["Act", "Chapter"], &["Book", "Part", "Chapter"]];

/// Only an explicit role makes sections independent works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Manuscript,
}

/// One level, such as Part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Level {
    /// What sections name it by in `structure.toml`; stays when it is renamed.
    pub id: Slug,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// Whether everything below it must be in one. Means nothing on the
    /// lowest level, which every scene is in.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    /// Whether its titles are printed in exports. Means nothing on the
    /// lowest level, whose always are.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub in_book: bool,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
}

fn yes() -> bool {
    true
}

// Serde passes a reference.
#[expect(clippy::trivially_copy_pass_by_ref, reason = "skip_serializing_if's signature")]
fn is_true(value: &bool) -> bool {
    *value
}

impl Level {
    pub fn new(id: Slug, name: impl Into<String>) -> Self {
        Self { id, name: name.into(), role: None, required: false, in_book: true, extra: toml::Table::new() }
    }

    /// The name inside a sentence: "chapter".
    pub fn lower(&self) -> String {
        self.name.to_lowercase()
    }

    /// "1 chapter", "3 chapters".
    pub fn count(&self, n: usize) -> String {
        if n == 1 { format!("1 {}", self.lower()) } else { format!("{n} {}", plural(&self.lower())) }
    }
}

/// The plural of a level's name by the regular English rules: "parts",
/// "stories", "branches".
pub fn plural(name: &str) -> String {
    let vowel = |c: char| matches!(c.to_ascii_lowercase(), 'a' | 'e' | 'i' | 'o' | 'u');
    if let Some(stem) = name.strip_suffix('y')
        && !stem.ends_with(vowel)
        && !stem.is_empty()
    {
        return format!("{stem}ies");
    }
    if ["s", "x", "z", "ch", "sh"].iter().any(|end| name.ends_with(end)) { format!("{name}es") } else { format!("{name}s") }
}

/// The schema, from the top level down: one to [`MAX_LEVELS`] levels with
/// ids of their own. The lowest holds the scenes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Level>", into = "Vec<Level>")]
pub struct Levels(Vec<Level>);

impl Default for Levels {
    fn default() -> Self {
        let level = |id: &str, name: &str| Level::new(Slug::new(id).expect("a valid id"), name);
        Self(vec![level("part", "Part"), level("chapter", "Chapter")])
    }
}

impl TryFrom<Vec<Level>> for Levels {
    type Error = Error;

    /// No levels at all mean the default ones.
    fn try_from(levels: Vec<Level>) -> Result<Self> {
        if levels.is_empty() {
            return Ok(Self::default());
        }
        if levels.len() > MAX_LEVELS {
            return Err(Error::Invalid(format!("a manuscript has at most {MAX_LEVELS} levels, not {}", levels.len())));
        }
        for (ix, level) in levels.iter().enumerate() {
            if level.role.is_some() && (ix != 0 || levels.len() < 2 || !level.required) {
                return Err(Error::Invalid("only a required outermost level above chapters can be a manuscript".into()));
            }
            if level.name.trim().is_empty() {
                return Err(Error::Invalid(format!("the level {} needs a name", level.id)));
            }
            if levels.iter().take(ix).any(|other| other.id == level.id) {
                return Err(Error::Invalid(format!("two levels have the id {}", level.id)));
            }
        }
        Ok(Self(levels))
    }
}

impl From<Levels> for Vec<Level> {
    fn from(levels: Levels) -> Self {
        levels.0
    }
}

impl Levels {
    pub fn iter(&self) -> std::slice::Iter<'_, Level> {
        self.0.iter()
    }

    /// How many there are: at least one.
    pub fn count(&self) -> usize {
        self.0.len()
    }

    /// The outer level, only when it supplies separate manuscripts.
    pub fn manuscript(&self) -> Option<&Level> {
        self.upper().first().filter(|l| l.role == Some(Role::Manuscript))
    }

    /// Where an imported part or a printed division can go.
    pub fn divisions(&self) -> &[Level] {
        if self.manuscript().is_some() {
            self.upper().split_first().map_or(&[], |(_, rest)| rest)
        } else {
            self.upper()
        }
    }

    /// The level that holds the scenes.
    pub fn lowest(&self) -> &Level {
        self.0.last().expect("there is at least one level")
    }

    /// The levels above the lowest, from the top down.
    pub fn upper(&self) -> &[Level] {
        self.0.split_last().map_or(&[], |(_, upper)| upper)
    }

    pub fn get(&self, id: &Slug) -> Option<&Level> {
        self.0.iter().find(|l| &l.id == id)
    }

    /// How far down it is: 0 for the top level.
    pub fn index(&self, id: &Slug) -> Option<usize> {
        self.0.iter().position(|l| &l.id == id)
    }

    pub fn is_lowest(&self, id: &Slug) -> bool {
        &self.lowest().id == id
    }

    /// Whether a section of the level `child` may stand directly in one of
    /// the level `parent`, or in none: `parent` must be higher, with no
    /// required level skipped between the two.
    pub fn allows(&self, parent: Option<&Slug>, child: &Slug) -> bool {
        let Some(child) = self.index(child) else { return false };
        let first = match parent {
            None => 0,
            Some(parent) => match self.index(parent) {
                Some(parent) if parent < child => parent + 1,
                _ => return false,
            },
        };
        self.0.iter().take(child).skip(first).all(|between| !between.required)
    }

    /// An id for a new level called `name`.
    pub(crate) fn new_id(&self, name: &str) -> Slug {
        let base = Slug::from_title(name).unwrap_or_else(|| Slug::new("level").expect("a valid id"));
        Slug::unique(base, |id| self.get(id).is_some())
    }

    /// The levels themselves, for a change that keeps them valid.
    pub(crate) fn edit(&self, change: impl FnOnce(&mut Vec<Level>)) -> Result<Self> {
        let mut levels = self.0.clone();
        change(&mut levels);
        if levels.is_empty() {
            return Err(Error::Invalid("a manuscript needs a level".into()));
        }
        // The lowest is always required and in the book, and says neither.
        if let Some(lowest) = levels.last_mut() {
            lowest.required = false;
            lowest.in_book = true;
        }
        Self::try_from(levels)
    }
}

/// `[manuscript]` in `longhand.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ManuscriptSettings {
    #[serde(rename = "field", skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<crate::fields::Field>,
    #[serde(rename = "level", skip_serializing_if = "is_default_levels")]
    pub levels: Levels,
    /// Overrides keyed by manuscript section id.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub books: std::collections::BTreeMap<Slug, BookSettings>,
    /// Keys this version doesn't know.
    #[serde(flatten)]
    pub extra: toml::Table,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn slug(s: &str) -> Slug {
        Slug::new(s).unwrap()
    }

    fn read(text: &str) -> std::result::Result<Levels, toml::de::Error> {
        toml::from_str::<ManuscriptSettings>(text).map(|s| s.levels)
    }

    #[test]
    fn no_table_means_part_and_chapter() {
        let levels = read("").unwrap();
        assert_eq!(levels, Levels::default());
        assert_eq!(levels.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Part", "Chapter"]);
        assert_eq!(read("level = []").unwrap(), Levels::default());
        assert_eq!(toml::to_string(&ManuscriptSettings::default()).unwrap(), "");
    }

    #[test]
    fn bad_schemas_are_refused() {
        let level = |id: &str, name: &str| format!("[[level]]\nid = \"{id}\"\nname = \"{name}\"\n");
        let twice = level("part", "Part") + &level("part", "Chapter");
        assert!(read(&twice).unwrap_err().to_string().contains("two levels have the id part"));
        assert!(read(&level("part", " ")).unwrap_err().to_string().contains("needs a name"));
        let five: String = ["a", "b", "c", "d", "e"].iter().map(|id| level(id, id)).collect();
        assert!(read(&five).unwrap_err().to_string().contains("at most 4 levels"));
    }

    #[test]
    fn a_required_level_cant_be_skipped() {
        let mut levels = Levels(["book", "part", "chapter"].map(|id| Level::new(slug(id), id)).to_vec());
        let allows = |levels: &Levels, parent: Option<&str>, child: &str| {
            levels.allows(parent.map(slug).as_ref(), &slug(child))
        };
        assert!(allows(&levels, None, "chapter"));
        assert!(allows(&levels, Some("book"), "chapter"));
        assert!(!allows(&levels, Some("chapter"), "part"), "not below itself");
        assert!(!allows(&levels, Some("part"), "part"));
        assert!(!allows(&levels, None, "scene"), "an unknown level");
        levels = levels.edit(|l| l[1].required = true).unwrap();
        assert!(!allows(&levels, None, "chapter"));
        assert!(!allows(&levels, Some("book"), "chapter"));
        assert!(allows(&levels, Some("part"), "chapter"));
        assert!(allows(&levels, None, "part"));
    }

    #[test]
    fn plurals() {
        for (one, many) in [("part", "parts"), ("story", "stories"), ("day", "days"), ("branch", "branches"), ("y", "ys")] {
            assert_eq!(plural(one), many);
        }
        let levels = Levels::default();
        assert_eq!(levels.lowest().count(1), "1 chapter");
        assert_eq!(levels.lowest().count(0), "0 chapters");
    }
}
