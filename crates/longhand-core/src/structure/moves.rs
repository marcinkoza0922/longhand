//! Adding, moving and deleting sections and scenes, as the schema allows.
//!
//! Everything here goes through the *places* a section can be put: before
//! and after each section, and at the start and end of what is in it, in
//! reading order. Moving a section down takes it to the next place its level
//! is allowed in, so it passes over its neighbours, goes into the next part,
//! and stops between two parts only when the schema lets it stand there.

use super::{Section, Structure};
use crate::levels::Levels;
use crate::{Error, Result, Slug};

/// A place for a section: inside `parent` (an index, or none), where it
/// would be at `at` in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    parent: Option<usize>,
    at: usize,
}

impl Structure {
    /// Every place in the list, in reading order.
    fn places(&self) -> Vec<Place> {
        let parents = self.parents();
        let parent_of = |ix: usize| parents.get(ix).copied().flatten();
        let mut places = vec![Place { parent: None, at: 0 }];
        for ix in 0..self.sections.len() {
            places.push(Place { parent: Some(ix), at: ix + 1 });
            // The sections that end here: this one, and those it is last in.
            let next = if ix + 1 < self.sections.len() { parent_of(ix + 1) } else { None };
            let mut open = Some(ix);
            while open != next {
                let Some(ended) = open else { break };
                open = parent_of(ended);
                places.push(Place { parent: open, at: ix + 1 });
            }
        }
        places
    }

    fn level_at(&self, parent: Option<usize>) -> Option<&Slug> {
        parent.and_then(|ix| self.sections.get(ix)).map(|s| &s.level)
    }

    fn insert(&mut self, place: Place, mut sections: Vec<Section>) {
        let parent = place.parent.and_then(|ix| self.sections.get(ix)).map(|s| s.id.clone());
        if let Some(first) = sections.first_mut() {
            first.parent = parent;
        }
        let at = place.at.min(self.sections.len());
        self.sections.splice(at..at, sections);
        self.arrange();
    }

    /// Take the section `id` out of the list with everything in it, and say
    /// where it was.
    fn take(&mut self, id: &Slug) -> Option<(Place, Vec<Section>)> {
        let range = self.subtree(id)?;
        let place = Place { parent: self.parents().get(range.start).copied().flatten(), at: range.start };
        Some((place, self.sections.drain(range).collect()))
    }

    /// Where a new section of `level` goes when the writer is at `near` (the
    /// end of the manuscript if `None`): in the lowest section around it
    /// that can hold one, after the part of it the writer is in; failing
    /// that, at the end of what `near` holds. `None` if the schema wants it
    /// in a section that isn't there.
    fn place_near(&self, level: &Slug, near: Option<&Slug>, levels: &Levels) -> Option<Place> {
        let near = near.and_then(|id| self.section_index(id)).or(self.sections.len().checked_sub(1));
        let Some(near) = near else {
            return levels.allows(None, level).then_some(Place { parent: None, at: 0 });
        };
        let parents = self.parents();
        // From the section itself upwards: is it one the new section can be
        // in? If so, after `inside`, the child of it that the writer is in.
        let mut inside: Option<usize> = None;
        let mut around = Some(near);
        loop {
            if levels.allows(self.level_at(around), level) {
                let after = inside.or(around).and_then(|ix| self.sections.get(ix));
                return Some(Place { parent: around, at: self.subtree(&after?.id)?.end });
            }
            let Some(ix) = around else { break };
            inside = Some(ix);
            around = parents.get(ix).copied().flatten();
        }
        // Nothing around it will do: the last place there is in it.
        let inside = self.subtree(&self.sections.get(near)?.id)?;
        (self.places().into_iter().rev())
            .filter(|p| p.parent.is_some_and(|ix| inside.contains(&ix)))
            .find(|p| levels.allows(self.level_at(p.parent), level))
    }

    /// Add an empty section of `level` near the section `near`, or at the
    /// end. If the schema wants it inside a level there is no section of
    /// yet, that is made too, titled after its level. Returns its id.
    pub fn add_section(&mut self, level: &Slug, title: &str, near: Option<&Slug>, levels: &Levels) -> Result<Slug> {
        let _ = levels.get(level).ok_or_else(|| Error::Invalid(format!("no level {level}")))?;
        let place = match self.place_near(level, near, levels) {
            Some(place) => place,
            None => {
                let above = levels.manuscript_ancestor(level);
                let above = above.ok_or_else(|| Error::Invalid(format!("no place for {title}")))?;
                let number = self.sections.iter().filter(|s| s.level == above.id).count() + 1;
                let made = self.add_section(&above.id, &format!("{} {number}", above.name), near, levels)?;
                self.place_near(level, Some(&made), levels)
                    .ok_or_else(|| Error::Invalid(format!("no place for {title}")))?
            }
        };
        let id = self.new_id(title, level);
        let section = Section {
            role: None,
            template: None,
            custom: Default::default(),
            level: level.clone(),
            id: id.clone(),
            parent: None,
            title: title.to_owned(),
            synopsis: String::new(),
            scenes: Vec::new(),
            threads: Vec::new(),
        };
        self.insert(place, vec![section]);
        Ok(id)
    }

    /// Add an empty section of `level` at the end of section `into`, or on
    /// its own after everything else.
    pub(crate) fn append_section(&mut self, level: &Slug, title: &str, into: Option<&Slug>) -> Slug {
        let id = self.new_id(title, level);
        let (level, parent) = (level.clone(), into.cloned());
        self.sections.push(Section {
            role: None,
            template: None,
            custom: Default::default(),
            level,
            id: id.clone(),
            parent,
            title: title.to_owned(),
            synopsis: String::new(),
            scenes: Vec::new(),
            threads: Vec::new(),
        });
        self.arrange();
        id
    }

    /// Insert a new leaf-level section holding `scene_id` inside `parent`
    /// (`None` = top-level) at child position `at` (clamped to end).
    pub(crate) fn insert_leaf_section(
        &mut self,
        level: &Slug,
        title: &str,
        parent: Option<&Slug>,
        at: Option<usize>,
        scene_id: Slug,
    ) -> Slug {
        let id = if self.section(&scene_id).is_none() {
            scene_id.clone()
        } else {
            self.new_id(title, level)
        };
        let children = self.direct_children(parent);
        let insert_at = match at {
            Some(pos) if pos < children.len() => children.get(pos).copied().unwrap_or(self.sections.len()),
            _ => match parent {
                Some(pid) => self.subtree(pid).map_or(self.sections.len(), |r| r.end),
                None => self.sections.len(),
            },
        };
        let section = Section {
            role: None,
            template: None,
            custom: Default::default(),
            level: level.clone(),
            id: id.clone(),
            parent: parent.cloned(),
            title: title.to_owned(),
            synopsis: String::new(),
            scenes: vec![scene_id],
            threads: Vec::new(),
        };
        self.sections.insert(insert_at.min(self.sections.len()), section);
        self.arrange();
        id
    }

    /// Move a leaf section holding `scene` into `parent` at child index `at`,
    /// updating its level if moving into a branch with a different leaf level.
    pub(crate) fn move_leaf_section(
        &mut self,
        section_id: &Slug,
        parent: Option<&Slug>,
        at: usize,
        new_level: Option<&Slug>,
    ) -> Result<()> {
        let mut rest = self.clone();
        let (_, mut taken) = rest.take(section_id).ok_or_else(|| no_section(section_id))?;
        if let (Some(first), Some(level)) = (taken.first_mut(), new_level) {
            first.level = level.clone();
        }
        let children = rest.direct_children(parent);
        let insert_at = if at < children.len() {
            children.get(at).copied().unwrap_or(rest.sections.len())
        } else {
            match parent {
                Some(pid) => rest.subtree(pid).map_or(rest.sections.len(), |r| r.end),
                None => rest.sections.len(),
            }
        };
        let parent_ix = parent.and_then(|pid| rest.section_index(pid));
        rest.insert(Place { parent: parent_ix, at: insert_at }, taken);
        *self = rest;
        Ok(())
    }

    /// An unused id for a section titled `title`.
    pub(super) fn new_id(&self, title: &str, level: &Slug) -> Slug {
        let base = Slug::from_title(title).unwrap_or_else(|| level.clone());
        Slug::unique(base, |id| self.section(id).is_some())
    }

    /// Move a section, with everything in it, one place up or down. Returns
    /// whether it moved.
    pub fn step_section(&mut self, id: &Slug, up: bool, levels: &Levels) -> bool {
        let Some(level) = self.section(id).map(|s| s.level.clone()) else { return false };
        let mut rest = self.clone();
        let Some((from, taken)) = rest.take(id) else { return false };
        let known = levels.get(&level).is_some() || taken.first().is_some_and(|s| s.role.is_some());
        let fits = |place: &Place| match known {
            true => rest.fits(&taken, place.parent.and_then(|i| rest.sections.get(i)).map(|s| &s.id), levels),
            // Where the schema has no say, it stays among its neighbours.
            false => place.parent == from.parent,
        };
        let places = rest.places();
        let Some(now) = places.iter().position(|p| *p == from) else { return false };
        let to = if up {
            places.iter().take(now).rev().find(|p| fits(p)).copied()
        } else {
            places.iter().skip(now + 1).find(|p| fits(p)).copied()
        };
        let Some(to) = to else { return false };
        rest.insert(to, taken);
        *self = rest;
        true
    }

    /// The sections that section `id` can be moved into, and `None` if it
    /// can stand on its own; where it is now is among them.
    pub fn section_places(&self, id: &Slug, levels: &Levels) -> Vec<Option<Slug>> {
        std::iter::once(None).chain(self.sections.iter().filter(|s| !s.is_file(levels)).map(|s| Some(s.id.clone())))
            .filter(|into| self.can_move_into(id, into.as_ref(), levels))
            .collect()
    }

    /// Move a section, with everything in it, to the end of section `into`;
    /// with `None`, out of those it is in, to right after them.
    pub fn move_section(&mut self, id: &Slug, into: Option<&Slug>, levels: &Levels) -> Result<()> {
        let section = self.section(id).ok_or_else(|| no_section(id))?;
        let target = into.map(|into| self.section(into).ok_or_else(|| no_section(into))).transpose()?;
        check_allowed(self, section, target, levels)?;
        let top = self.ancestors(id).first().map(|s| s.id.clone());
        if into.is_none() && top.is_none() {
            return Ok(());
        }
        let mut rest = self.clone();
        let (_, taken) = rest.take(id).ok_or_else(|| no_section(id))?;
        let after = into.or(top.as_ref()).and_then(|id| rest.subtree(id));
        // Only a section inside itself isn't there any more.
        let after = after.ok_or_else(|| Error::Invalid(format!("{id} can't be moved into itself")))?;
        rest.insert(Place { parent: into.map(|_| after.start), at: after.end }, taken);
        *self = rest;
        Ok(())
    }

    /// Whether section `id` can be moved next to section `beside`, into the
    /// one that is in: its level is allowed there, and `beside` isn't in it.
    pub fn can_be_beside(&self, id: &Slug, beside: &Slug, levels: &Levels) -> bool {
        let around = self.ancestors(beside);
        self.section(beside).is_some()
            && beside != id
            && around.iter().all(|s| &s.id != id)
            && self.can_move_into(id, around.last().map(|s| &s.id), levels)
    }

    /// Move a section, with everything in it, to right before section
    /// `beside`, or to right after it and what is in it.
    pub fn move_section_beside(&mut self, id: &Slug, beside: &Slug, after: bool, levels: &Levels) -> Result<()> {
        let section = self.section(id).ok_or_else(|| no_section(id))?;
        self.section(beside).ok_or_else(|| no_section(beside))?;
        check_allowed(self, section, self.ancestors(beside).last().copied(), levels)?;
        let mut rest = self.clone();
        let (_, taken) = rest.take(id).ok_or_else(|| no_section(id))?;
        // Only a section inside itself isn't there any more.
        let range = rest.subtree(beside).ok_or_else(|| Error::Invalid(format!("{id} can't be moved into itself")))?;
        let parent = rest.parents().get(range.start).copied().flatten();
        rest.insert(Place { parent, at: if after { range.end } else { range.start } }, taken);
        *self = rest;
        Ok(())
    }

    /// Delete a section. The scenes it holds itself are taken out of the
    /// manuscript and returned. Sections in it stay, in their place in the
    /// order: on their own if its level is optional, otherwise in the one
    /// before it, or after. The last section of a required level can't be
    /// deleted while it holds any.
    pub fn delete_section(&mut self, id: &Slug, levels: &Levels) -> Result<Vec<Slug>> {
        let index = self.section_index(id).ok_or_else(|| no_section(id))?;
        let parents = self.parents();
        let section = self.sections.get(index).ok_or_else(|| no_section(id))?;
        let holds = parents.contains(&Some(index));
        let free = self.has_roles();
        let level = levels.get(&section.level).filter(|_| !free).filter(|l| l.role == Some(crate::levels::Role::Manuscript));
        let parent = parents.get(index).copied().flatten().and_then(|ix| self.sections.get(ix));
        let (mut into, mut before) = (parent.map(|s| s.id.clone()), false);
        let inside = self.subtree(id).unwrap_or_default();
        if let Some(level) = level.filter(|_| holds) {
            let same = |s: &&Section| s.level == level.id;
            let previous = self.sections.iter().take(index).rev().find(same);
            let next = self.sections.iter().skip(inside.end).find(same);
            before = previous.is_none();
            let other = previous.or(next).ok_or_else(|| {
                Error::Invalid(format!("“{}” is the only {}, and everything must be in one", section.title, level.lower()))
            })?;
            into = Some(other.id.clone());
        }
        let mut held: Vec<Section> = Vec::new();
        let mut rest: Vec<Section> = Vec::new();
        let mut scenes = Vec::new();
        for (ix, (mut section, parent)) in std::mem::take(&mut self.sections).into_iter().zip(parents).enumerate() {
            if ix == index {
                scenes = section.scenes;
                continue;
            }
            if parent == Some(index) {
                if !free && levels.is_leaf(&section.level) && levels.get(&section.level).is_some_and(|l| !l.in_book) {
                    scenes.extend(section.scenes);
                    continue;
                }
                section.parent = into.clone();
            }
            if inside.contains(&ix) { held.push(section) } else { rest.push(section) }
        }
        // Joining the next one, they come first in it; anywhere else they
        // are already in order where they were.
        let at = match (&into, before) {
            (Some(next), true) => rest.iter().position(|s| &s.id == next).map_or(rest.len(), |ix| ix + 1),
            _ => index.min(rest.len()),
        };
        rest.splice(at..at, held);
        self.sections = rest;
        self.arrange();
        Ok(scenes)
    }

    /// Move `scene` one step earlier or later in reading order. For a leaf
    /// text-file section (the standard case), steps that leaf section among
    /// valid placements. For legacy multi-scene sections, swaps within or
    /// across sections. An unplaced scene goes to the end of the last leaf
    /// parent (or top-level leaf) going up. Returns whether anything moved.
    pub fn step_scene(&mut self, scene: &Slug, up: bool, levels: &Levels) -> bool {
        if self.has_roles() {
            if let Some(section) = self.section_of(scene) {
                let id = section.id.clone();
                return self.step_section(&id, up, levels);
            }
            if up {
                let role = super::SectionRole::Scene;
                let id = self.insert_leaf_section(&role.field_id(true), scene.as_str(), None, None, scene.clone());
                self.section_mut(&id).expect("inserted").role = Some(role);
            }
            return up;
        }
        let Some((ix, at)) = self.position(scene) else {
            if !up {
                return false;
            }
            if let Some(parent_id) = self
                .sections
                .iter()
                .rev()
                .find(|s| levels.children(Some(&s.level)).into_iter().any(|c| levels.is_leaf(&c.id) && !c.in_book))
                .map(|s| s.id.clone())
                && let Some(parent_level) = self.section(&parent_id).map(|s| s.level.clone())
                && let Some(leaf) =
                    levels.children(Some(&parent_level)).into_iter().find(|c| levels.is_leaf(&c.id) && !c.in_book)
            {
                self.insert_leaf_section(&leaf.id, scene.as_str(), Some(&parent_id), None, scene.clone());
                return true;
            }
            if let Some(last) = self.sections.iter_mut().rfind(|s| levels.is_leaf(&s.level)) {
                last.scenes.push(scene.clone());
                return true;
            }
            if let Some(leaf) = levels.leaf_child(None) {
                self.insert_leaf_section(&leaf.id, scene.as_str(), None, None, scene.clone());
                return true;
            }
            return false;
        };
        if let Some(section) = self.sections.get(ix)
            && levels.is_leaf(&section.level)
            && section.scenes.len() == 1
            && levels.get(&section.level).is_some_and(|l| !l.in_book)
        {
            let sec_id = section.id.clone();
            let sec_level = section.level.clone();
            let parent_id = section.parent.clone();
            let siblings = self.direct_children(parent_id.as_ref());
            if let Some(pos) = siblings.iter().position(|c| *c == ix) {
                let target_pos = if up { pos.checked_sub(1) } else { Some(pos + 1) };
                if let Some(other_ix) = target_pos.and_then(|p| siblings.get(p).copied())
                    && let Some(other_id) = self.sections.get(other_ix).map(|s| s.id.clone())
                {
                    return self.move_section_beside(&sec_id, &other_id, !up, levels).is_ok();
                }
            }
            // At the edge of its parent: move into the neighbouring container that holds this leaf level.
            let container_matches = |s: &Section| {
                levels.children(Some(&s.level)).into_iter().any(|c| c.id == sec_level)
            };
            let parent_ix = parent_id.as_ref().and_then(|pid| self.section_index(pid)).unwrap_or(ix);
            let next_container = if up {
                self.sections.iter().take(parent_ix).rposition(container_matches)
            } else {
                let after = parent_id
                    .as_ref()
                    .and_then(|pid| self.subtree(pid))
                    .map_or(ix + 1, |r| r.end);
                self.sections.iter().skip(after).position(container_matches).map(|n| after + n)
            };
            let Some(next_ix) = next_container else { return false };
            let Some(next_id) = self.sections.get(next_ix).map(|s| s.id.clone()) else { return false };
            let at = if up { self.direct_children(Some(&next_id)).len() } else { 0 };
            return self.move_leaf_section(&sec_id, Some(&next_id), at, None).is_ok();
        }
        let lowest = |s: &Section| levels.is_lowest(&s.level);
        let other = if up { at.checked_sub(1) } else { Some(at + 1) };
        if let Some(section) = self.sections.get_mut(ix)
            && let Some(other) = other.filter(|o| *o < section.scenes.len())
        {
            section.scenes.swap(at, other);
            return true;
        }
        let next = if up {
            self.sections.iter().take(ix).rposition(lowest)
        } else {
            self.sections.iter().skip(ix + 1).position(lowest).map(|n| ix + 1 + n)
        };
        let Some(next) = next else { return false };
        self.unplace(scene);
        if let Some(section) = self.sections.get_mut(next) {
            let at = if up { section.scenes.len() } else { 0 };
            section.scenes.insert(at, scene.clone());
        }
        true
    }
}

pub(crate) fn no_section(id: &Slug) -> Error {
    Error::Invalid(format!("no section {id}"))
}

/// An error if the levels don't let `section` be directly in `parent`, or
/// with `None`, in no other.
fn check_allowed(order: &Structure, section: &Section, parent: Option<&Section>, levels: &Levels) -> Result<()> {
    if order.can_move_into(&section.id, parent.map(|p| &p.id), levels) {
        return Ok(());
    }
    let name = levels.get(&section.level).map_or_else(|| section.level.to_string(), |l| l.lower());
    Err(Error::Invalid(match parent {
        Some(parent) => format!("a {name} can't be in {}", parent.title),
        None => format!("a {name} can't stand on its own"),
    }))
}
