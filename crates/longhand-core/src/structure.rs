//! `manuscript/structure.toml` stores the binder tree as a flat list of
//! sections. Folders group items. Each document names one prose file by
//! its document ID. Older sections can name several files directly.
//!
//! Order lives here and never in filenames, so reordering touches one file.
//! The file is a flat list where each section names the one it is `in`
//! (`docs/design/sections/manuscript-levels.md`). [`Structure`] keeps that
//! list in reading order, visiting each item before its descendants.
//!
//! [`moves`] edits the tree. [`schema`] handles changes to legacy [`Levels`].

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::levels::Levels;
use crate::{Error, Result, Slug};

mod hints;
mod numbering;
mod roles;
pub use hints::{CollationHint, HintCategory};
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
    /// All binder items in reading order, including excluded subtrees.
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
    /// Format 10 item role. New manuscripts still use the Manuscript role
    /// to mark a separate work. Ordinary folders and documents use hints.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<SectionRole>,
    /// Excluded from the active draft (inherited by descendants).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub excluded: bool,
    /// Optional non-enforcing collation hint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<CollationHint>,
    #[serde(default, skip_serializing_if = "Opening::is_default")]
    pub opening: Opening,
    #[serde(default = "visible", skip_serializing_if = "is_visible")]
    pub show_in_contents: bool,
    /// Field definition target (`folder` or `document` on new items). Also supplies defaults for legacy sections.
    pub level: Slug,
    /// Stable ID of the binder item, independent of any prose file ID.
    pub id: Slug,
    /// Parent section ID as written, even when the parent is missing.
    /// [`Structure::parents`] resolves these references for traversal.
    #[serde(default, rename = "in", skip_serializing_if = "Option::is_none")]
    pub parent: Option<Slug>,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub synopsis: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<Slug>,
    /// Prose file IDs placed directly here, in reading order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<Slug>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<Slug>,
    /// Optional author override for this item and its descendants.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
}

const fn visible() -> bool { true }
const fn is_visible(value: &bool) -> bool { *value }

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Opening {
    #[default]
    Edition,
    Continue,
    NewPage,
    Recto,
    RevealAfterPageTurn,
}

impl Opening {
    pub const ALL: [Self; 5] = [Self::Edition, Self::Continue, Self::NewPage, Self::Recto, Self::RevealAfterPageTurn];

    pub const fn is_default(&self) -> bool { matches!(self, Self::Edition) }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Edition => "Use edition default",
            Self::Continue => "Continue",
            Self::NewPage => "New page",
            Self::Recto => "Recto",
            Self::RevealAfterPageTurn => "Reveal after page turn",
        }
    }
}

/// A structural problem reported against an item that remains in the tree.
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

    /// Look up a prose file's placement by document ID. Normally this returns
    /// the document itself. Legacy files can share a containing section.
    pub fn section_of(&self, document_id: &Slug) -> Option<&Section> {
        self.sections.iter().find(|s| s.scenes.contains(document_id))
    }

    /// All placed prose file IDs in reading order, including excluded items.
    pub fn documents(&self) -> impl Iterator<Item = &Slug> {
        self.sections.iter().flat_map(|s| s.scenes.iter())
    }

    /// The pair of indices into `sections` and the section's `scenes` list.
    /// Positions sort in reading order even for legacy multi-file sections.
    pub fn position(&self, document_id: &Slug) -> Option<(usize, usize)> {
        self.sections
            .iter()
            .enumerate()
            .find_map(|(ix, section)| section.scenes.iter().position(|s| s == document_id).map(|at| (ix, at)))
    }

    /// Documents and folders treated as chapters, in reading order.
    pub fn chapters<'a>(&'a self, levels: &'a Levels) -> impl Iterator<Item = &'a Section> {
        self.sections.iter().filter(|s| s.is_chapter(levels))
    }

    /// Give each directly placed file its own document when a legacy
    /// container has a nonprinting leaf level directly below it. This keeps
    /// the original headings (docs/spec/project.md#project-012).
    pub fn normalize_legacy(&mut self, levels: &Levels) -> bool {
        let mut changed = false;
        let mut reserved_sections = self.clone();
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
                for document_id in moved {
                    let section_id = if reserved_sections.section(&document_id).is_none() {
                        document_id.clone()
                    } else {
                        reserved_sections.new_id(document_id.as_str(), &leaf.id)
                    };
                    let document = Section {
                        role: None,
                        excluded: false,
                        hint: None,
                        opening: Default::default(),
                        show_in_contents: true,
                        level: leaf.id.clone(),
                        id: section_id,
                        parent: Some(parent_id.clone()),
                        title: document_id.to_string(),
                        synopsis: String::new(),
                        template: None,
                        scenes: vec![document_id],
                        threads: Vec::new(),
                        author: None,
                    };
                    reserved_sections.sections.push(document.clone());
                    out.push(document);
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

    /// IDs of the prose files in this subtree, including excluded items.
    pub fn documents_in(&self, id: &Slug) -> impl Iterator<Item = &Slug> {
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

    /// Remove a file's placement and drop the document if it is now empty.
    /// A legacy section with other files keeps its place.
    pub fn unplace_with_levels(&mut self, scene: &Slug, levels: &Levels) -> bool {
        let Some((ix, s)) = self.position(scene) else { return false };
        let drop_section = if let Some(section) = self.sections.get_mut(ix) {
            section.scenes.remove(s);
            section.scenes.is_empty()
                && (section.level.as_str() == "document" || section.role.is_some() || levels.is_leaf(&section.level))
        } else {
            false
        };
        if drop_section {
            self.sections.remove(ix);
        }
        true
    }

    /// Each section ID and each placed document ID must be unique within its
    /// own namespace (docs/spec/project.md#project-008).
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

    /// Broken tree references (missing/cyclic parents, items inside a document,
    /// or a document holding more than one prose file). Hints and nesting depth
    /// are never errors.
    pub fn mistakes(&self, levels: &Levels) -> Vec<Mistake> {
        self.tree_mistakes(levels)
    }

    /// Restore preorder while preserving sibling order. For traversal,
    /// treat the first item in each parent cycle as a root. Keep the
    /// original parent IDs so the writer can repair them.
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
