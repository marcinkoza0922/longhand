//! Changing the schema, and what that does to the project's sections
//! (`docs/design/sections/manuscript-levels.md`, "Changing the schema").
//! Nothing here changes the reading order of the scenes, and none is lost.

use std::collections::{HashMap, HashSet};

use super::{Section, Structure};
use crate::levels::{Level, Levels, Role};
use crate::{Error, Result, Slug};

/// A change the writer makes to the project's structural levels.
#[derive(Debug, Clone, PartialEq)]
pub enum LevelChange {
    /// Give `level` the manuscript role, or keep it as an ordinary level.
    Manuscript { level: Slug, on: bool },
    /// Rename `level` and re-derive its ID, migrating its sections, child
    /// levels, custom fields, section references and saved views.
    Rename { level: Slug, name: String },
    /// Add a new level under `parent` (`None` = top-level item under Project).
    Add { parent: Option<Slug>, name: String },
    /// Delete a level. Refused if it is the sole level, has child sublevels,
    /// or has existing sections in the project.
    Delete(Slug),
    /// Move `level` (and its subtree) under `parent` (`None` = top-level),
    /// optionally at sibling position `at` among `parent`'s children.
    Move { level: Slug, parent: Option<Slug>, at: Option<usize> },
    /// Toggle whether `level`'s titles are printed in manuscript exports.
    InBook { level: Slug, in_book: bool },
}

/// What a [`LevelChange`] comes to.
#[derive(Debug, Clone, PartialEq)]
pub struct Reshaped {
    pub levels: Levels,
    pub structure: Structure,
    /// What happens to the sections, a sentence each, to ask the writer
    /// about first. Empty if nothing happens to them.
    pub effects: Vec<String>,
    /// When a level's ID changed on rename: `(old_id, new_id)`.
    pub replaced: Option<(Slug, Slug)>,
}

impl Structure {
    /// The project structure after `change`.
    pub fn reshaped(&self, levels: &Levels, change: &LevelChange) -> Result<Reshaped> {
        let mut result = Reshaped {
            levels: levels.clone(),
            structure: self.clone(),
            effects: Vec::new(),
            replaced: None,
        };
        match change {
            LevelChange::Manuscript { level, on } => result.set_manuscript(level, *on)?,
            LevelChange::Rename { level, name } => result.rename(level, name)?,
            LevelChange::Add { parent, name } => result.add(parent.as_ref(), name)?,
            LevelChange::Delete(level) => result.delete(level)?,
            LevelChange::Move { level, parent, at } => result.move_level(level, parent.as_ref(), *at)?,
            LevelChange::InBook { level, in_book } => result.set_in_book(level, *in_book)?,
        }
        result.structure.arrange();
        // Free nesting can leave a legacy section with children even after
        // its last sublevel moves away. It would now count as a document
        // (docs/spec/project.md#project-011). Check the finished preview,
        // since reconciliation can also move those children to safety.
        let problems = result.structure.mistakes(&result.levels);
        if !problems.is_empty() {
            let existing = self.mistakes(levels);
            if let Some(problem) = problems.iter().find(|p| !existing.contains(p)) {
                return Err(Error::Invalid(format!("{}: {}", problem.section, problem.message)));
            }
        }
        Ok(result)
    }
}

/// `name` for a level under `parent`, if no sibling has it.
fn new_name(levels: &Levels, parent: Option<&Slug>, name: &str, own: Option<&Slug>) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("a level needs a name".into()));
    }
    if levels.iter().any(|l| {
        Some(&l.id) != own && l.parent.as_ref() == parent && l.name.to_lowercase() == name.to_lowercase()
    }) {
        return Err(Error::Invalid(format!("there is already a level called {name}")));
    }
    Ok(name.to_owned())
}

fn no_level(id: &Slug) -> Error {
    Error::Invalid(format!("no level {id}"))
}

/// "stays" for one, "stay" for more.
fn verb<'a>(n: usize, one: &'a str, many: &'a str) -> &'a str {
    if n == 1 { one } else { many }
}

impl Reshaped {
    fn edit(&mut self, level: &Slug, change: impl FnOnce(&mut Level)) -> Result<()> {
        let index = self.levels.index(level).ok_or_else(|| no_level(level))?;
        self.levels = self.levels.edit(|levels| {
            if let Some(level) = levels.get_mut(index) {
                change(level);
            }
        })?;
        Ok(())
    }

    fn rename(&mut self, level: &Slug, name: &str) -> Result<()> {
        let old = self.levels.get(level).ok_or_else(|| no_level(level))?.clone();
        let name = new_name(&self.levels, old.parent.as_ref(), name, Some(level))?;
        let base = Slug::from_title(&name).unwrap_or_else(|| Slug::new("level").expect("a valid id"));
        let new_id = if base == *level {
            level.clone()
        } else {
            Slug::unique(base, |id| id != level && self.levels.get(id).is_some())
        };
        let index = self.levels.index(level).ok_or_else(|| no_level(level))?;
        self.levels = self.levels.edit(|levels| {
            if let Some(slot) = levels.get_mut(index) {
                slot.id = new_id.clone();
                slot.name = name.clone();
            }
            if new_id != *level {
                for other in levels.iter_mut() {
                    if other.parent.as_ref() == Some(level) {
                        other.parent = Some(new_id.clone());
                    }
                }
            }
        })?;
        if new_id != *level {
            for section in &mut self.structure.sections {
                if section.level == *level {
                    section.level = new_id.clone();
                }
            }
            self.replaced = Some((level.clone(), new_id));
        }
        Ok(())
    }

    fn set_in_book(&mut self, level: &Slug, in_book: bool) -> Result<()> {
        if self.levels.get(level).is_none() {
            return Err(no_level(level));
        }
        if self.levels.is_manuscript(level) {
            return Err(Error::Invalid("a manuscript level cannot set Include in manuscript".into()));
        }
        if self.levels.has_manuscript_descendant(level) {
            return Err(Error::Invalid("a level above a manuscript cannot set Include in manuscript".into()));
        }
        if self.levels.has_manuscripts() && !self.levels.has_manuscript_ancestor(level) {
            return Err(Error::Invalid("only levels inside a manuscript can set Include in manuscript".into()));
        }
        self.edit(level, |l| l.in_book = in_book)
    }

    fn set_manuscript(&mut self, level: &Slug, on: bool) -> Result<()> {
        let target = self.levels.get(level).ok_or_else(|| no_level(level))?.clone();
        if on && self.levels.has_manuscript_ancestor(level) {
            return Err(Error::Invalid("a sublevel of a manuscript cannot also be a manuscript".into()));
        }
        if on && self.levels.has_manuscript_descendant(level) {
            return Err(Error::Invalid("a sublevel is already a manuscript".into()));
        }
        let descendants: HashSet<Slug> = if on {
            HashSet::new()
        } else {
            self.levels
                .descendants(level)
                .into_iter()
                .filter(|l| !self.levels.is_leaf(&l.id))
                .map(|l| l.id.clone())
                .collect()
        };
        self.levels = self.levels.edit(|levels| {
            for item in levels.iter_mut() {
                if &item.id == level {
                    item.role = on.then_some(Role::Manuscript);
                    item.in_book = true;
                } else if !on && descendants.contains(&item.id) {
                    item.in_book = true;
                }
            }
        })?;
        if on {
            self.wrap(level);
            let count = self.structure.sections.iter().filter(|s| s.level == *level).count();
            if count > 0 {
                self.effects.push(format!(
                    "Each of the {} supplies its own title and exports separately.",
                    target.count(count),
                ));
            }
        }
        Ok(())
    }

    fn add(&mut self, parent: Option<&Slug>, name: &str) -> Result<()> {
        if let Some(pid) = parent
            && self.levels.get(pid).is_none()
        {
            return Err(no_level(pid));
        }
        let name = new_name(&self.levels, parent, name, None)?;
        let parent_was_leaf = parent.is_some_and(|p| self.levels.is_leaf(p));
        let id = self.levels.new_id(&name);
        let level = match parent {
            Some(pid) => Level::under(id.clone(), name, pid.clone()),
            None => Level::new(id.clone(), name),
        };
        self.levels = self.levels.edit(|levels| levels.push(level))?;
        if let Some(pid) = parent.filter(|_| parent_was_leaf) {
            self.wrap_documents_of(pid, &id);
        }
        Ok(())
    }

    fn delete(&mut self, level: &Slug) -> Result<()> {
        let removed = self.levels.get(level).ok_or_else(|| no_level(level))?.clone();
        if self.levels.count() == 1 {
            return Err(Error::Invalid(format!("{} is the only level; a project needs at least one level", removed.name)));
        }
        if self.levels.has_children(level) {
            return Err(Error::Invalid(format!(
                "“{}” has child sublevels; delete or move them first",
                removed.name
            )));
        }
        let count = self.structure.sections.iter().filter(|s| s.level == *level).count();
        if count > 0 {
            return Err(Error::Invalid(format!(
                "“{}” still has {}; delete or move them first",
                removed.name,
                removed.count(count)
            )));
        }
        self.levels = self.levels.edit(|levels| levels.retain(|l| &l.id != level))?;
        Ok(())
    }

    fn move_level(&mut self, level: &Slug, new_parent: Option<&Slug>, at: Option<usize>) -> Result<()> {
        let current = self.levels.get(level).ok_or_else(|| no_level(level))?.clone();
        if let Some(pid) = new_parent {
            if pid == level {
                return Err(Error::Invalid("a level cannot be moved inside itself".into()));
            }
            if self.levels.get(pid).is_none() {
                return Err(no_level(pid));
            }
            if self.levels.descendants(level).iter().any(|d| &d.id == pid) {
                return Err(Error::Invalid("a level cannot be moved inside one of its own sublevels".into()));
            }
        }
        let parent_changed = current.parent.as_ref() != new_parent;
        let parent_was_leaf = new_parent.is_some_and(|p| self.levels.is_leaf(p));
        let mut was_under_ms: HashSet<Slug> = self
            .levels
            .descendants(level)
            .into_iter()
            .filter(|d| self.levels.has_manuscript_ancestor(&d.id))
            .map(|d| d.id.clone())
            .collect();
        if self.levels.has_manuscript_ancestor(level) {
            was_under_ms.insert(level.clone());
        }
        let sibling_count_before = self.levels.children(new_parent).into_iter().filter(|l| &l.id != level).count();
        let target_slot = at.unwrap_or(sibling_count_before).min(sibling_count_before);

        self.levels = self.levels.edit(|levels| {
            let Some(pos) = levels.iter().position(|l| &l.id == level) else { return };
            let mut moved = levels.remove(pos);
            moved.parent = new_parent.cloned();
            let mut seen = 0usize;
            let mut insert_at = levels.len();
            for (ix, item) in levels.iter().enumerate() {
                if item.parent.as_ref() == new_parent {
                    if seen == target_slot {
                        insert_at = ix;
                        break;
                    }
                    seen += 1;
                }
            }
            levels.insert(insert_at, moved);
        })?;

        if !parent_changed {
            return Ok(());
        }

        let left_ms: HashSet<Slug> =
            was_under_ms.into_iter().filter(|id| !self.levels.has_manuscript_ancestor(id)).collect();
        if !left_ms.is_empty() {
            self.levels = self.levels.edit(|levels| {
                for item in levels.iter_mut() {
                    if left_ms.contains(&item.id) {
                        item.in_book = true;
                    }
                }
            })?;
        }

        if let Some(pid) = new_parent.filter(|_| parent_was_leaf) {
            let leaf = self.levels.lowest_under(level).id.clone();
            self.wrap_documents_of(pid, &leaf);
        }
        self.reconcile_moved_subtree(level);
        if let Some(ms) = self.levels.manuscript_ancestor(level).map(|m| m.id.clone()) {
            self.wrap(&ms);
        }
        Ok(())
    }

    /// After reparenting `level`, ensure sections in `level`'s subtree only
    /// sit inside sections whose levels are still valid ancestors.
    fn reconcile_moved_subtree(&mut self, level: &Slug) {
        let mut subtree: HashSet<Slug> = self.levels.descendants(level).into_iter().map(|l| l.id.clone()).collect();
        subtree.insert(level.clone());
        let old = self.structure.clone();
        let mut detached = 0usize;
        for section in &mut self.structure.sections {
            if !subtree.contains(&section.level) {
                continue;
            }
            let Some(cur_parent) = section.parent.clone() else { continue };
            let valid = old
                .section(&cur_parent)
                .is_some_and(|p| self.levels.ancestors(&section.level).iter().any(|a| a.id == p.level));
            if valid {
                continue;
            }
            // Walk up to the nearest ancestor section whose level is still a valid schema ancestor.
            let next_parent = old
                .ancestors(&section.id)
                .into_iter()
                .rev()
                .find(|anc| self.levels.ancestors(&section.level).iter().any(|a| a.id == anc.level))
                .map(|anc| anc.id.clone());
            section.parent = next_parent;
            detached += 1;
        }
        if detached > 0 {
            self.structure.arrange();
            let what = if detached == 1 { "section moves" } else { "sections move" };
            self.effects.push(format!("{detached} {what} to match the new level hierarchy."));
        }
    }

    /// Put each run of neighbours belonging to descendants of `level` that
    /// stand outside any section of `level` into a new section of `level`.
    fn wrap(&mut self, level: &Slug) {
        let Some(wanted) = self.levels.get(level).cloned() else { return };
        let descendants: HashSet<Slug> = self.levels.descendants(level).into_iter().map(|l| l.id.clone()).collect();
        if descendants.is_empty() {
            return;
        }
        let wanted_ancestors: HashSet<Slug> = self.levels.ancestors(level).into_iter().map(|l| l.id.clone()).collect();
        let old = std::mem::take(&mut self.structure);
        let parents = old.parents();
        let mut ids = old.clone();
        let mut sections: Vec<Section> = Vec::with_capacity(old.sections.len());
        let mut runs: HashMap<Option<usize>, Slug> = HashMap::new();
        let (mut number, mut made, mut moved) = (0, 0, 0);
        for (ix, section) in old.sections.iter().enumerate() {
            let parent = parents.get(ix).copied().flatten();
            let parent_level = parent.and_then(|p| old.sections.get(p)).map(|p| &p.level);
            let inside_branch = parent_level.is_some_and(|pl| pl == level || descendants.contains(pl));
            let mut section = section.clone();
            if descendants.contains(&section.level) && !inside_branch {
                moved += 1;
                let id = runs.entry(parent).or_insert_with(|| {
                    number += 1;
                    made += 1;
                    let title = format!("{} {number}", wanted.name);
                    let id = ids.new_id(&title, level);
                    let valid_parent = parent
                        .and_then(|p| old.sections.get(p))
                        .filter(|p| wanted_ancestors.contains(&p.level))
                        .map(|p| p.id.clone());
                    let new = Section {
                        role: None,
                        excluded: false,
                        hint: None,
                        opening: Default::default(),
                        show_in_contents: true,
                        template: None,
                        author: None,
                        level: level.clone(),
                        id: id.clone(),
                        parent: valid_parent,
                        title,
                        synopsis: String::new(),
                        scenes: Vec::new(),
                        threads: Vec::new(),
                    };
                    ids.sections.push(new.clone());
                    sections.push(new);
                    id
                });
                section.parent = Some(id.clone());
            } else {
                runs.remove(&parent);
                number += usize::from(&section.level == level);
            }
            sections.push(section);
        }
        self.structure = Structure { sections };
        self.structure.arrange();
        if made > 0 {
            let what = if moved == 1 { "section" } else { "sections" };
            let name = wanted.lower();
            self.effects.push(format!(
                "{moved} {what} outside any {name} {} put in {}.",
                verb(moved, "is", "are"),
                if made == 1 {
                    format!("a new {name}")
                } else {
                    format!("{made} new {}", crate::levels::plural(&name))
                }
            ));
        }
    }

    /// Put the scenes of each section of `parent_level` into a new child
    /// section of `child_level`.
    fn wrap_documents_of(&mut self, parent_level: &Slug, child_level: &Slug) {
        let Some(name) = self.levels.get(child_level).map(|l| l.name.clone()) else { return };
        let mut ids = self.structure.clone();
        let mut sections = Vec::new();
        let mut made = 0;
        for mut section in std::mem::take(&mut self.structure.sections) {
            let take = section.level == *parent_level && !section.scenes.is_empty();
            let scenes = if take { std::mem::take(&mut section.scenes) } else { Vec::new() };
            let parent = Some(section.id.clone());
            sections.push(section);
            if !scenes.is_empty() {
                made += 1;
                let title = format!("{name} {made}");
                let id = ids.new_id(&title, child_level);
                let new = Section {
                    role: None,
                    excluded: false,
                    hint: None,
                    opening: Default::default(),
                    show_in_contents: true,
                    template: None,
                    author: None,
                    level: child_level.clone(),
                    id,
                    parent,
                    title,
                    synopsis: String::new(),
                    scenes,
                    threads: Vec::new(),
                };
                ids.sections.push(new.clone());
                sections.push(new);
            }
        }
        self.structure.sections = sections;
        if made > 0 {
            self.effects.push(format!(
                "The scenes of {made} {} put in {}.",
                verb(made, "section are", "sections are"),
                if made == 1 {
                    format!("a new {}", name.to_lowercase())
                } else {
                    format!("{made} new {}", crate::levels::plural(&name.to_lowercase()))
                }
            ));
        }
    }
}
