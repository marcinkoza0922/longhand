//! The project's structural levels above the scene, the writer's own schema
//! (`[[manuscript.level]]` in `longhand.toml`): a branching tree of levels
//! (`Part › Chapter` by default) where any leaf level can hold scenes and any
//! branch can designate a Manuscript level (`docs/design/sections/manuscript-levels.md`).

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::{Error, Result, Slug};

/// More levels inside a single manuscript would leave headings inside text
/// files no room under the divisions'. Up to four container levels plus the
/// leaf text level fit cleanly.
pub const MAX_LEVELS: usize = 5;

mod presets;
mod settings;
pub use presets::{ProjectPreset, SpecialLeaf};
pub use settings::{BookSettings, ManuscriptSettings, NumberingScope, Stage};

#[cfg(test)]
mod tests;

/// Only an explicit role makes sections independent works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Manuscript,
}

/// One structural level, such as Part or Chapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Level {
    /// What sections name it by in `structure.toml`.
    pub id: Slug,
    pub name: String,
    /// Parent level id (`None` for a top-level item under Project).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Slug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<Role>,
    /// Whether its titles are printed in manuscript exports ("Include in manuscript").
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
        Self { id, name: name.into(), parent: None, role: None, in_book: true, extra: toml::Table::new() }
    }

    pub fn under(id: Slug, name: impl Into<String>, parent: Slug) -> Self {
        Self { parent: Some(parent), ..Self::new(id, name) }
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

/// The schema of structural levels as a forest of trees. Any leaf level can
/// hold scenes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<Level>", into = "Vec<Level>")]
pub struct Levels(Vec<Level>);

impl Default for Levels {
    fn default() -> Self {
        Self::from_chain_scene(&["Part", "Chapter", "Scene"], None)
    }
}

impl TryFrom<Vec<Level>> for Levels {
    type Error = Error;

    /// No levels at all mean the default ones.
    fn try_from(mut levels: Vec<Level>) -> Result<Self> {
        if levels.is_empty() {
            return Ok(Self::default());
        }
        for level in &mut levels {
            // Strip legacy `required` key from older manifests.
            level.extra.remove("required");
        }
        for (ix, level) in levels.iter().enumerate() {
            if level.name.trim().is_empty() {
                return Err(Error::Invalid(format!("the level {} needs a name", level.id)));
            }
            if levels.iter().take(ix).any(|other| other.id == level.id) {
                return Err(Error::Invalid(format!("two levels have the id {}", level.id)));
            }
            if levels.iter().take(ix).any(|other| {
                other.parent == level.parent && other.name.trim().eq_ignore_ascii_case(level.name.trim())
            }) {
                return Err(Error::Invalid(format!("there is already a level called {}", level.name.trim())));
            }
        }
        // Validate parent references, cycles, manuscript nesting and branch depth.
        for level in &levels {
            let mut seen = HashSet::new();
            seen.insert(&level.id);
            let mut ancestors: Vec<&Level> = Vec::new();
            let mut cur = level.parent.as_ref();
            while let Some(pid) = cur {
                let Some(parent) = levels.iter().find(|l| &l.id == pid) else {
                    return Err(Error::Invalid(format!("level {} names unknown parent {pid}", level.id)));
                };
                if !seen.insert(&parent.id) {
                    return Err(Error::Invalid(format!("level {} cannot be inside itself", level.id)));
                }
                ancestors.push(parent);
                cur = parent.parent.as_ref();
            }
            let ms_pos = ancestors.iter().position(|a| a.role == Some(Role::Manuscript));
            if level.role == Some(Role::Manuscript) && ms_pos.is_some() {
                return Err(Error::Invalid("a manuscript level cannot be nested inside another manuscript level".into()));
            }
            let depth_in_book = match ms_pos {
                // `ancestors` is parent-first; distance from the manuscript is `ms_pos + 1`.
                Some(pos) => pos + 1,
                None if level.role == Some(Role::Manuscript) => 0,
                None => ancestors.len() + 1,
            };
            if depth_in_book > MAX_LEVELS {
                return Err(Error::Invalid(format!(
                    "a manuscript has at most {MAX_LEVELS} levels, not {depth_in_book}"
                )));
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
    /// Build a linear chain of levels from top to bottom, optionally marking
    /// one index as `Role::Manuscript`.
    pub fn from_chain(names: &[&str], manuscript_index: Option<usize>) -> Self {
        Self::from_chain_with_leaf(names, manuscript_index, true)
    }

    /// Build a linear chain whose leaf level does not print its own titles as
    /// chapter headings in exports (e.g. `Part › Chapter › Scene`).
    pub fn from_chain_scene(names: &[&str], manuscript_index: Option<usize>) -> Self {
        Self::from_chain_with_leaf(names, manuscript_index, false)
    }

    fn from_chain_with_leaf(names: &[&str], manuscript_index: Option<usize>, leaf_in_book: bool) -> Self {
        let mut out: Vec<Level> = Vec::with_capacity(names.len());
        let mut parent: Option<Slug> = None;
        let last = names.len().saturating_sub(1);
        for (ix, name) in names.iter().enumerate() {
            let base = Slug::from_title(name).unwrap_or_else(|| Slug::new("level").expect("a valid id"));
            let id = Slug::unique(base, |s| out.iter().any(|l| &l.id == s));
            let mut level = match parent.clone() {
                Some(p) => Level::under(id.clone(), *name, p),
                None => Level::new(id.clone(), *name),
            };
            if manuscript_index == Some(ix) {
                level.role = Some(Role::Manuscript);
            } else if ix == last && !leaf_in_book {
                level.in_book = false;
            }
            parent = Some(id);
            out.push(level);
        }
        Self::try_from(out).expect("preset chain is valid")
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Level> {
        self.0.iter()
    }

    /// How many levels exist across all branches: at least one.
    pub fn count(&self) -> usize {
        self.0.len()
    }

    pub fn get(&self, id: &Slug) -> Option<&Level> {
        self.0.iter().find(|l| &l.id == id)
    }

    /// Position in the stored list.
    pub fn index(&self, id: &Slug) -> Option<usize> {
        self.0.iter().position(|l| &l.id == id)
    }

    /// Direct child levels of `parent` (`None` = top-level roots), in order.
    pub fn children(&self, parent: Option<&Slug>) -> Vec<&Level> {
        self.0.iter().filter(|l| l.parent.as_ref() == parent).collect()
    }

    pub fn has_children(&self, id: &Slug) -> bool {
        self.0.iter().any(|l| l.parent.as_ref() == Some(id))
    }

    /// Ancestors of `id` from top-level root down to its direct parent.
    pub fn ancestors(&self, id: &Slug) -> Vec<&Level> {
        let mut chain = Vec::new();
        let mut seen = HashSet::new();
        seen.insert(id);
        let mut cur = self.get(id).and_then(|l| l.parent.as_ref());
        while let Some(pid) = cur {
            if !seen.insert(pid) {
                break;
            }
            let Some(parent) = self.get(pid) else { break };
            chain.push(parent);
            cur = parent.parent.as_ref();
        }
        chain.reverse();
        chain
    }

    /// All descendant levels of `id` in depth-first pre-order.
    pub fn descendants(&self, id: &Slug) -> Vec<&Level> {
        let mut out = Vec::new();
        let mut stack: Vec<&Level> = self.children(Some(id)).into_iter().rev().collect();
        while let Some(level) = stack.pop() {
            out.push(level);
            for child in self.children(Some(&level.id)).into_iter().rev() {
                stack.push(child);
            }
        }
        out
    }

    /// Every level in depth-first pre-order across all top-level branches.
    pub fn tree_order(&self) -> Vec<&Level> {
        let mut out = Vec::new();
        let mut stack: Vec<&Level> = self.children(None).into_iter().rev().collect();
        while let Some(level) = stack.pop() {
            out.push(level);
            for child in self.children(Some(&level.id)).into_iter().rev() {
                stack.push(child);
            }
        }
        out
    }

    /// Whether `id` has no child levels (a base level: its items are text files).
    pub fn is_leaf(&self, id: &Slug) -> bool {
        self.get(id).is_some() && !self.has_children(id)
    }

    /// Whether `id` has child levels (a container/folder level).
    pub fn is_container(&self, id: &Slug) -> bool {
        self.get(id).is_some() && self.has_children(id)
    }

    /// Alias for [`Self::is_leaf`].
    pub fn is_lowest(&self, id: &Slug) -> bool {
        self.is_leaf(id)
    }

    /// Whether `id` is a container whose direct child levels include a leaf
    /// (text-file) level, such as `Chapter` in `Part › Chapter › Scene`.
    pub fn has_leaf_child(&self, id: &Slug) -> bool {
        self.children(Some(id)).into_iter().any(|c| self.is_leaf(&c.id))
    }

    /// The first direct leaf child level of `parent` (`None` = top-level root),
    /// if any.
    pub fn leaf_child(&self, parent: Option<&Slug>) -> Option<&Level> {
        self.children(parent).into_iter().find(|c| self.is_leaf(&c.id))
    }

    /// Whether `id` acts as a chapter level for numbering, templates and exports:
    /// either a leaf level whose titles print in the book (`in_book`), or a
    /// non-manuscript container holding a leaf level whose titles don't print
    /// (e.g. `Chapter` above `Scene`).
    pub fn is_chapter_level(&self, id: &Slug) -> bool {
        let Some(level) = self.get(id) else { return false };
        if self.is_leaf(id) {
            return level.in_book || level.role.is_some() || level.parent.is_none();
        }
        level.role.is_none()
            && self.children(Some(id)).into_iter().any(|c| self.is_leaf(&c.id) && !c.in_book && c.role.is_none())
    }

    /// The primary chapter level (first level in tree order that acts as a
    /// chapter, falling back to the primary leaf level).
    pub fn chapter_level(&self) -> &Level {
        self.tree_order()
            .into_iter()
            .find(|l| self.is_chapter_level(&l.id))
            .unwrap_or_else(|| self.lowest())
    }

    /// The primary leaf level (first leaf in tree order), used as default when
    /// no branch is selected.
    pub fn lowest(&self) -> &Level {
        self.tree_order()
            .into_iter()
            .find(|l| self.is_leaf(&l.id))
            .unwrap_or_else(|| self.0.last().expect("there is at least one level"))
    }

    /// The first leaf level in the subtree rooted at `id` (or `id` itself if
    /// it is a leaf).
    pub fn lowest_under(&self, id: &Slug) -> &Level {
        if let Some(level) = self.get(id) {
            if self.is_leaf(id) {
                return level;
            }
            if let Some(leaf) = self.descendants(id).into_iter().find(|l| self.is_leaf(&l.id)) {
                return leaf;
            }
        }
        self.lowest()
    }

    /// Whether `id` itself has `Role::Manuscript`.
    pub fn is_manuscript(&self, id: &Slug) -> bool {
        self.get(id).is_some_and(|l| l.role == Some(Role::Manuscript))
    }

    /// Whether any level in the project is a manuscript level.
    pub fn has_manuscripts(&self) -> bool {
        self.0.iter().any(|l| l.role == Some(Role::Manuscript))
    }

    /// The first manuscript level, if any.
    pub fn manuscript(&self) -> Option<&Level> {
        self.tree_order().into_iter().find(|l| l.role == Some(Role::Manuscript))
    }

    /// Every level marked as a manuscript.
    pub fn manuscript_levels(&self) -> impl Iterator<Item = &Level> {
        self.0.iter().filter(|l| l.role == Some(Role::Manuscript))
    }

    /// The nearest manuscript ancestor of `id`, if any.
    pub fn manuscript_ancestor(&self, id: &Slug) -> Option<&Level> {
        self.ancestors(id).into_iter().find(|l| l.role == Some(Role::Manuscript))
    }

    pub fn has_manuscript_ancestor(&self, id: &Slug) -> bool {
        self.manuscript_ancestor(id).is_some()
    }

    pub fn has_manuscript_descendant(&self, id: &Slug) -> bool {
        self.descendants(id).iter().any(|l| l.role == Some(Role::Manuscript))
    }

    /// Whether a new child level can be added under `parent` without exceeding
    /// [`MAX_LEVELS`] inside a manuscript.
    pub fn can_add_child(&self, parent: Option<&Slug>) -> bool {
        let Some(pid) = parent else { return true };
        let Some(parent_level) = self.get(pid) else { return false };
        if parent_level.role == Some(Role::Manuscript) {
            return true;
        }
        let ancestors = self.ancestors(pid);
        let depth_in_book = match ancestors.iter().position(|a| a.role == Some(Role::Manuscript)) {
            Some(pos) => (ancestors.len() - pos) + 1,
            None => ancestors.len() + 2,
        };
        depth_in_book <= MAX_LEVELS
    }

    /// Where an imported part or a printed division can go along the primary
    /// branch: non-manuscript ancestors of [`Self::chapter_level`] below any
    /// manuscript ancestor.
    pub fn divisions(&self) -> Vec<&Level> {
        let chain = self.ancestors(&self.chapter_level().id);
        match chain.iter().position(|l| l.role == Some(Role::Manuscript)) {
            Some(pos) => chain.get(pos + 1..).unwrap_or_default().to_vec(),
            None => chain,
        }
    }

    /// Whether a section of level `child` may stand directly in one of level
    /// `parent`, or at the top of Project (`None`).
    ///
    /// A `child` must sit under one of its schema ancestors (or at root),
    /// without skipping a `Manuscript` ancestor. All non-manuscript levels are
    /// optional.
    pub fn allows(&self, parent: Option<&Slug>, child: &Slug) -> bool {
        if self.get(child).is_none() {
            return false;
        }
        let ancestors = self.ancestors(child);
        match parent {
            None => ancestors.iter().all(|l| l.role != Some(Role::Manuscript)),
            Some(pid) => {
                let Some(pos) = ancestors.iter().position(|l| &l.id == pid) else { return false };
                ancestors.get(pos + 1..).unwrap_or_default().iter().all(|l| l.role != Some(Role::Manuscript))
            }
        }
    }

    /// Whether `longhand.toml` needs `level_tree = true` so multiple root
    /// siblings are not mistaken for a legacy parentless linear chain on load.
    pub fn needs_tree_flag(&self) -> bool {
        self.0.len() > 1 && self.0.iter().all(|l| l.parent.is_none())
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
            return Err(Error::Invalid("a project needs at least one level".into()));
        }
        Self::try_from(levels)
    }
}
