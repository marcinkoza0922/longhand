//! `manuscript/structure.toml`: the manuscript's sections (its parts and
//! chapters, or whatever levels the writer's schema has) and the order of
//! the scenes in them.
//!
//! Order lives here and never in filenames, so reordering touches one file.
//! The file is a flat list where each section names the one it is `in`
//! (`docs/design/sections/manuscript-levels.md`). [`Structure`] keeps that
//! list in reading order: a section, then everything in it, then the next.
//!
//! [`moves`] adds, moves and deletes sections as the schema ([`Levels`])
//! allows; [`schema`] changes the schema, and the sections with it.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::levels::Levels;
use crate::{Error, Result, Slug};

mod roles;
pub use roles::SectionRole;
pub mod moves;
pub mod naming;
pub mod schema;

#[cfg(test)]
mod tests;

pub const STRUCTURE_FILE: &str = "manuscript/structure.toml";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "File")]
pub struct Structure {
    /// Every section of every level, in reading order.
    #[serde(rename = "section", skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<Section>,
}

/// The file as written by hand, in any order. An unknown table is an error
/// rather than sections that quietly aren't there.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default, rename = "section")]
    sections: Vec<Section>,
}

impl From<File> for Structure {
    fn from(file: File) -> Self {
        let mut structure = Self { sections: file.sections };
        structure.arrange();
        structure
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Section {
    /// The role is explicit on new items. Older sections inherit it from their level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<SectionRole>,
    /// Field definition target. Also supplies the defaults for legacy sections.
    pub level: Slug,
    pub id: Slug,
    /// The section it is in, as the file says: it may name one that isn't
    /// there. [`Structure::parents`] has what it comes to.
    #[serde(default, rename = "in", skip_serializing_if = "Option::is_none")]
    pub parent: Option<Slug>,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub synopsis: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<Slug>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<Slug>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<Slug>,
    #[serde(default, skip_serializing_if = "crate::fields::Values::is_empty")]
    pub custom: crate::fields::Values,
}

/// Something in `structure.toml` that the schema doesn't allow. The section
/// is shown where the file has it, marked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mistake {
    pub section: Slug,
    pub message: String,
}

impl Structure {
    pub fn section(&self, id: &Slug) -> Option<&Section> {
        self.sections.iter().find(|s| &s.id == id)
    }

    pub fn section_mut(&mut self, id: &Slug) -> Option<&mut Section> {
        self.sections.iter_mut().find(|s| &s.id == id)
    }

    pub fn section_index(&self, id: &Slug) -> Option<usize> {
        self.sections.iter().position(|s| &s.id == id)
    }

    /// The section that holds `scene` itself, if any.
    pub fn section_of(&self, scene: &Slug) -> Option<&Section> {
        self.sections.iter().find(|s| s.scenes.contains(scene))
    }

    /// All placed scenes, in reading order.
    pub fn scenes(&self) -> impl Iterator<Item = &Slug> {
        self.sections.iter().flat_map(|s| s.scenes.iter())
    }

    /// Where `scene` is placed: `(index in sections, index within it)`.
    /// Positions sort in reading order.
    pub fn position(&self, scene: &Slug) -> Option<(usize, usize)> {
        self.sections
            .iter()
            .enumerate()
            .find_map(|(ix, section)| section.scenes.iter().position(|s| s == scene).map(|s| (ix, s)))
    }

    /// Chapter files and folders in reading order. Older items without
    /// roles retain the chapter behavior of their level.
    pub fn chapters<'a>(&'a self, levels: &'a Levels) -> impl Iterator<Item = &'a Section> {
        self.sections.iter().filter(|s| s.is_chapter(levels))
    }

    /// Upgrade a legacy `structure.toml` where a container section (e.g.
    /// `Chapter` under `Part › Chapter › Scene`) holds `scenes` directly into
    /// child leaf sections of its `in_book = false` leaf level.
    pub fn normalize_legacy(&mut self, levels: &Levels) -> bool {
        let mut changed = false;
        let mut ids = self.clone();
        let mut out = Vec::with_capacity(self.sections.len());
        for mut section in std::mem::take(&mut self.sections) {
            let direct_leaf = (section.role.is_none() && !levels.is_leaf(&section.level) && !section.scenes.is_empty())
                .then(|| levels.children(Some(&section.level)).into_iter().find(|c| levels.is_leaf(&c.id) && !c.in_book))
                .flatten();
            if let Some(leaf) = direct_leaf {
                changed = true;
                let moved = std::mem::take(&mut section.scenes);
                let parent_id = section.id.clone();
                out.push(section);
                for scene_id in moved {
                    let id = if ids.section(&scene_id).is_none() {
                        scene_id.clone()
                    } else {
                        ids.new_id(scene_id.as_str(), &leaf.id)
                    };
                    let leaf_sec = Section {
                        role: None,
                        level: leaf.id.clone(),
                        id,
                        parent: Some(parent_id.clone()),
                        title: scene_id.to_string(),
                        synopsis: String::new(),
                        template: None,
                        scenes: vec![scene_id],
                        threads: Vec::new(),
                        custom: Default::default(),
                    };
                    ids.sections.push(leaf_sec.clone());
                    out.push(leaf_sec);
                }
            } else {
                out.push(section);
            }
        }
        self.sections = out;
        if changed {
            self.arrange();
        }
        changed
    }

    /// Indices of sections whose direct parent is `parent` (`None` = top-level).
    pub fn direct_children(&self, parent: Option<&Slug>) -> Vec<usize> {
        let parents = self.parents();
        let target = parent.and_then(|id| self.section_index(id));
        if parent.is_some() && target.is_none() {
            return Vec::new();
        }
        parents.into_iter().enumerate().filter_map(|(ix, p)| (p == target).then_some(ix)).collect()
    }

    /// For each section, the index of the one it is in. A section in one
    /// that isn't there, or that is inside itself, is in none.
    pub fn parents(&self) -> Vec<Option<usize>> {
        // A section comes after the one it's in, so one named later isn't
        // its parent: that is how `arrange` leaves a section in itself.
        let mut seen: HashMap<&Slug, usize> = HashMap::with_capacity(self.sections.len());
        let mut parents = Vec::with_capacity(self.sections.len());
        for (ix, section) in self.sections.iter().enumerate() {
            parents.push(section.parent.as_ref().and_then(|id| seen.get(id).copied()));
            seen.insert(&section.id, ix);
        }
        parents
    }

    /// For each section, how many it is inside.
    pub fn depths(&self) -> Vec<usize> {
        let mut depths: Vec<usize> = Vec::with_capacity(self.sections.len());
        for parent in self.parents() {
            let depth = parent.and_then(|p| depths.get(p)).map_or(0, |d| d + 1);
            depths.push(depth);
        }
        depths
    }

    /// The section `id` and everything in it, as indices.
    pub fn subtree(&self, id: &Slug) -> Option<Range<usize>> {
        let start = self.section_index(id)?;
        let mut stack: [&Slug; 16] = [id; 16];
        let mut depth = 1usize;
        let mut end = start + 1;
        while let Some(sec) = self.sections.get(end) {
            let Some(parent) = sec.parent.as_ref() else {
                break;
            };
            if let Some(pos) = stack.get(..depth).and_then(|s| s.iter().rposition(|&a| a == parent)) {
                depth = pos + 1;
                if let Some(slot) = stack.get_mut(depth) {
                    *slot = &sec.id;
                    depth += 1;
                    end += 1;
                    continue;
                }
                let depths = self.depths();
                let own = *depths.get(start)?;
                let inside = depths.iter().skip(start + 1).take_while(|d| **d > own).count();
                return Some(start..start + 1 + inside);
            }
            break;
        }
        Some(start..end)
    }

    /// The sections that `id` is in, the top one first.
    pub fn ancestors(&self, id: &Slug) -> Vec<&Section> {
        let parents = self.parents();
        let parent_of = |ix: usize| parents.get(ix).copied().flatten();
        let mut path: Vec<&Section> =
            std::iter::successors(self.section_index(id).and_then(parent_of), |ix| parent_of(*ix))
                .filter_map(|ix| self.sections.get(ix))
                .collect();
        path.reverse();
        path
    }

    /// The scenes of section `id` and of everything in it.
    pub fn scenes_in(&self, id: &Slug) -> impl Iterator<Item = &Slug> {
        let range = self.subtree(id).unwrap_or_default();
        self.sections.get(range).unwrap_or_default().iter().flat_map(|s| &s.scenes)
    }

    /// Take `scene` out of its section. Returns whether it was placed.
    pub fn unplace(&mut self, scene: &Slug) -> bool {
        match self.position(scene) {
            Some((ix, s)) => {
                if let Some(section) = self.sections.get_mut(ix) {
                    section.scenes.remove(s);
                }
                true
            }
            None => false,
        }
    }

    /// Take `scene` out of its section, also removing that section if it is a
    /// leaf-level text-file section left with no scenes.
    pub fn unplace_with_levels(&mut self, scene: &Slug, levels: &Levels) -> bool {
        let Some((ix, s)) = self.position(scene) else { return false };
        let drop_section = if let Some(section) = self.sections.get_mut(ix) {
            section.scenes.remove(s);
            section.scenes.is_empty() && (section.role.is_some() || levels.is_leaf(&section.level))
        } else {
            false
        };
        if drop_section {
            self.sections.remove(ix);
        }
        true
    }

    /// Check that section ids are unique and that no scene is placed twice.
    pub fn validate(&self) -> Result<()> {
        let mut sections = HashSet::new();
        let mut scenes = HashSet::new();
        for section in &self.sections {
            if !sections.insert(&section.id) {
                return Err(Error::Invalid(format!("section {} appears more than once", section.id)));
            }
            for scene in &section.scenes {
                if !scenes.insert(scene) {
                    return Err(Error::Invalid(format!("scene {scene} is placed more than once")));
                }
            }
        }
        Ok(())
    }

    /// Broken references and disallowed nesting, in reading order.
    pub fn mistakes(&self, levels: &Levels) -> Vec<Mistake> {
        if self.has_roles() {
            return self.role_mistakes(levels);
        }
        let parents = self.parents();
        (self.sections.iter().zip(parents))
            .filter_map(|(section, parent)| {
                let parent = parent.and_then(|ix| self.sections.get(ix));
                let message = self.mistake(section, parent, levels)?;
                Some(Mistake { section: section.id.clone(), message })
            })
            .collect()
    }

    fn mistake(&self, section: &Section, parent: Option<&Section>, levels: &Levels) -> Option<String> {
        let id = &section.id;
        let Some(level) = levels.get(&section.level) else {
            return Some(format!("section {id} is of the level {}, which longhand.toml doesn't have", section.level));
        };
        let name = level.lower();
        if let (Some(named), None) = (&section.parent, parent) {
            return Some(match self.section(named) {
                Some(_) => format!("the {name} {id} is in {named}, which is inside it"),
                None => format!("the {name} {id} is in {named}, but there is no such section"),
            });
        }
        if let Some(parent) = parent
            && let Some(other) = levels.get(&parent.level)
            && !levels.ancestors(&section.level).iter().any(|a| a.id == other.id)
        {
            return Some(format!("the {name} {id} is in {}, a {}, which isn't a higher level", parent.id, other.lower()));
        }
        // One in an unknown level is marked by that section's own mistake.
        let known = parent.is_none_or(|p| levels.get(&p.level).is_some());
        if known && !levels.allows(parent.map(|p| &p.level), &section.level) {
            let missing = levels.manuscript_ancestor(&section.level)?;
            return Some(format!("the {name} {id} must be in a {}", missing.lower()));
        }
        if !section.scenes.is_empty() && !levels.is_lowest(&section.level) {
            let target = levels.lowest_under(&section.level);
            return Some(format!("the {name} {id} holds scenes itself; they belong in a {}", target.lower()));
        }
        None
    }

    /// Put the list in reading order, keeping the order of the sections in
    /// the same one. If some are inside each other, the first of them stands
    /// on its own with the rest in it.
    fn arrange(&mut self) {
        let mut first: HashMap<&Slug, usize> = HashMap::new();
        for (ix, section) in self.sections.iter().enumerate() {
            first.entry(&section.id).or_insert(ix);
        }
        let mut parents: Vec<Option<usize>> =
            self.sections.iter().map(|s| s.parent.as_ref().and_then(|id| first.get(id).copied())).collect();
        break_loops(&mut parents);

        let mut children: Vec<Vec<usize>> = vec![Vec::new(); self.sections.len()];
        let mut next = Vec::new();
        // Last first, as they are taken from the end.
        for (ix, parent) in parents.iter().enumerate().rev() {
            match parent.and_then(|p| children.get_mut(p)) {
                Some(siblings) => siblings.push(ix),
                None => next.push(ix),
            }
        }
        let mut order = Vec::with_capacity(self.sections.len());
        while let Some(ix) = next.pop() {
            order.push(ix);
            next.extend(children.get_mut(ix).map(std::mem::take).unwrap_or_default());
        }
        if order.iter().enumerate().all(|(at, ix)| at == *ix) {
            return;
        }
        let mut sections: Vec<Option<Section>> = std::mem::take(&mut self.sections).into_iter().map(Some).collect();
        self.sections = order.into_iter().filter_map(|ix| sections.get_mut(ix)?.take()).collect();
    }
}

/// Cut each loop of sections inside each other at the one first in the file.
fn break_loops(parents: &mut [Option<usize>]) {
    // The walk that last passed each section, by the section it began at.
    let mut walks: Vec<Option<usize>> = vec![None; parents.len()];
    for start in 0..parents.len() {
        let mut at = Some(start);
        while let Some(ix) = at {
            match walks.get_mut(ix) {
                Some(walk @ None) => *walk = Some(start),
                Some(Some(walk)) if *walk == start => {
                    let parent_of = |ix: usize| parents.get(ix).copied().flatten();
                    let others = std::iter::successors(parent_of(ix), |at| parent_of(*at)).take_while(|at| *at != ix);
                    let cut = others.chain([ix]).min();
                    if let Some(parent) = cut.and_then(|cut| parents.get_mut(cut)) {
                        *parent = None;
                    }
                    break;
                }
                // An earlier walk went on from here, and came to an end.
                _ => break,
            }
            at = parents.get(ix).copied().flatten();
        }
    }
}
