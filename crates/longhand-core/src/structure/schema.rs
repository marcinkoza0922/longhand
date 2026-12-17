//! Changing the schema, and what that does to the novel's sections
//! (`docs/design/sections/manuscript-levels.md`, "Changing the schema").
//! Nothing here changes the reading order of the scenes, and none is lost.

use std::collections::{BTreeMap, HashMap};

use super::{Section, Structure};
use crate::levels::{Level, Levels, Role};
use crate::{Error, Result, Slug};

/// A change the writer makes to the levels.
#[derive(Debug, Clone, PartialEq)]
pub enum LevelChange {
    /// Wrap the existing structure in a single book without replacing custom levels.
    Series { title: String },
    /// Give the outer level the role, or keep it as an ordinary division.
    Manuscripts(bool),
    Rename { level: Slug, name: String },
    /// Replace a level with a new name and fresh ID derived from it,
    /// migrating its sections to the new level ID. Works even on the sole
    /// remaining level so every default level can be replaced.
    Replace { level: Slug, name: String },
    /// Add a level so that it is the one at `at` from the top. At the very
    /// bottom it holds the scenes, and is required whatever `required` says.
    Add { at: usize, name: String, required: bool },
    Remove(Slug),
    Require { level: Slug, required: bool },
    InBook { level: Slug, in_book: bool },
    /// The levels with these names, from the top: what there is is matched
    /// from the bottom and renamed, and the rest is added or removed.
    Preset(Vec<String>),
}

/// What a [`LevelChange`] comes to.
#[derive(Debug, Clone, PartialEq)]
pub struct Reshaped {
    pub levels: Levels,
    pub structure: Structure,
    /// What happens to the sections, a sentence each, to ask the writer
    /// about first. Empty if nothing happens to them.
    pub effects: Vec<String>,
    /// When a level was replaced with a new ID: `(old_id, new_id)`.
    pub replaced: Option<(Slug, Slug)>,
}

impl Structure {
    /// The novel after `change`.
    pub fn reshaped(&self, levels: &Levels, change: &LevelChange) -> Result<Reshaped> {
        let mut result = Reshaped {
            levels: levels.clone(),
            structure: self.clone(),
            effects: Vec::new(),
            replaced: None,
        };
        match change {
            LevelChange::Series { title } => result.series(title)?,
            LevelChange::Manuscripts(on) => result.manuscripts(*on)?,
            LevelChange::Rename { level, name } => {
                let name = new_name(levels, name, Some(level))?;
                result.edit(level, |l| l.name = name)?;
            }
            LevelChange::Replace { level, name } => result.replace(level, name)?,
            LevelChange::Add { at, name, required } => {
                result.add(*at, new_name(levels, name, None)?, *required)?;
            }
            LevelChange::Remove(level) => result.remove(level)?,
            LevelChange::Require { level, required } => {
                result.edit(level, |l| l.required = *required)?;
                if *required && !levels.is_lowest(level) {
                    result.wrap(level);
                }
            }
            LevelChange::InBook { level, in_book } => result.edit(level, |l| l.in_book = *in_book)?,
            LevelChange::Preset(names) => result.preset(names)?,
        }
        result.structure.arrange();
        Ok(result)
    }
}

/// `name` for a level, if no other level has it.
fn new_name(levels: &Levels, name: &str, own: Option<&Slug>) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::Invalid("a level needs a name".into()));
    }
    if levels.iter().any(|l| Some(&l.id) != own && l.name.to_lowercase() == name.to_lowercase()) {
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

    fn replace(&mut self, level: &Slug, name: &str) -> Result<()> {
        let name = new_name(&self.levels, name, Some(level))?;
        let index = self.levels.index(level).ok_or_else(|| no_level(level))?;
        let old = self.levels.get(level).ok_or_else(|| no_level(level))?.clone();
        let base = Slug::from_title(&name).unwrap_or_else(|| Slug::new("level").expect("a valid id"));
        let new_id = Slug::unique(base, |id| id != level && self.levels.get(id).is_some());
        self.levels = self.levels.edit(|levels| {
            if let Some(slot) = levels.get_mut(index) {
                slot.id = new_id.clone();
                slot.name = name.clone();
            }
        })?;
        if new_id != *level {
            let mut moved = 0;
            for section in &mut self.structure.sections {
                if section.level == *level {
                    section.level = new_id.clone();
                    moved += 1;
                }
            }
            if moved > 0 {
                let target = if moved == 1 {
                    format!("a {}", name.to_lowercase())
                } else {
                    crate::levels::plural(&name.to_lowercase())
                };
                self.effects.push(format!(
                    "{} {} {target} (ID “{}” → “{new_id}”).",
                    old.count(moved),
                    verb(moved, "becomes", "become"),
                    old.id,
                ));
            }
            self.replaced = Some((level.clone(), new_id));
        }
        Ok(())
    }

    fn series(&mut self, title: &str) -> Result<()> {
        if self.levels.manuscript().is_some() {
            return Err(Error::Invalid("this project already has a manuscript level".into()));
        }
        // A pre-existing division called Manuscript keeps its name and meaning.
        let name = ["Manuscript", "Book", "Volume", "Work"]
            .into_iter().find_map(|name| new_name(&self.levels, name, None).ok())
            .ok_or_else(|| Error::Invalid("reuse the outer level as a manuscript or remove a level first".into()))?;
        let level = self.levels.new_id(&name);
        let mut outer = Level::new(level.clone(), name);
        outer.required = true;
        outer.role = Some(Role::Manuscript);
        self.levels = self.levels.edit(|levels| levels.insert(0, outer))?;
        let id = self.structure.new_id(title, &level);
        let parents = self.structure.parents();
        for (section, parent) in self.structure.sections.iter_mut().zip(parents) {
            if parent.is_none() {
                section.parent = Some(id.clone());
            }
        }
        self.structure.sections.insert(0, Section {
            template: None, custom: Default::default(),
            level, id, title: title.to_owned(), parent: None, scenes: Vec::new(),
        });
        self.effects.push(format!("Everything in the current structure goes into one manuscript, “{title}”."));
        Ok(())
    }

    fn manuscripts(&mut self, on: bool) -> Result<()> {
        let top = self.levels.upper().first().ok_or_else(|| Error::Invalid("add a level above chapters first".into()))?;
        let id = top.id.clone();
        self.edit(&id, |level| {
            level.role = on.then_some(Role::Manuscript);
            level.required |= on;
        })?;
        if on {
            self.wrap(&id);
            let count = self.structure.sections.iter().filter(|s| s.level == id).count();
            self.effects.push(format!("Each of the {count} outer sections supplies its own title and exports separately."));
        }
        Ok(())
    }

    fn preset(&mut self, names: &[String]) -> Result<()> {
        if self.levels.manuscript().is_some() {
            self.manuscripts(false)?;
        }
        while self.levels.count() > names.len().max(1) {
            let top = self.levels.iter().next().map(|l| l.id.clone());
            self.remove(&top.ok_or_else(|| Error::Invalid("a manuscript needs a level".into()))?)?;
        }
        let matched = names.len().saturating_sub(self.levels.count());
        let (new, old) = names.split_at_checked(matched).unwrap_or_default();
        self.levels = self.levels.edit(|levels| {
            for (level, name) in levels.iter_mut().zip(old) {
                level.name = name.clone();
            }
        })?;
        for name in new.iter().rev() {
            self.add(0, name.clone(), false)?;
        }
        Ok(())
    }

    fn add(&mut self, at: usize, name: String, required: bool) -> Result<()> {
        let at = at.min(self.levels.count());
        let id = self.levels.new_id(&name);
        let lowest = at == self.levels.count();
        let mut level = Level::new(id.clone(), name);
        level.required = required;
        self.levels = self.levels.edit(|levels| levels.insert(at, level))?;
        if lowest {
            self.wrap_scenes(&id);
        } else if required {
            self.wrap(&id);
        }
        Ok(())
    }

    fn remove(&mut self, level: &Slug) -> Result<()> {
        let removed = self.levels.get(level).ok_or_else(|| no_level(level))?.clone();
        if self.levels.count() == 1 {
            return Err(Error::Invalid(format!("{} is the only level, and the scenes need one", removed.name)));
        }
        let lowest = self.levels.is_lowest(level);
        self.levels = self.levels.edit(|levels| levels.retain(|l| &l.id != level))?;
        if lowest { self.merge_lowest(&removed) } else { self.unwrap(&removed) }
        Ok(())
    }

    /// Take the sections of the removed upper level `level` away, leaving
    /// what they held in their place.
    fn unwrap(&mut self, level: &Level) {
        let lowest = self.levels.lowest().clone();
        let lost = self.structure.sections.iter().filter(|s| s.level == level.id).count();
        self.drop_sections(|section, _| {
            if section.level != level.id {
                return Fate::Stays;
            }
            // Scenes that were in it by mistake still need a section.
            if section.scenes.is_empty() { Fate::Goes } else { Fate::Becomes(lowest.id.clone()) }
        });
        if lost > 0 {
            let kept = self.structure.sections.iter().filter(|s| s.level == lowest.id).count();
            self.effects.push(format!(
                "The {} of {} {} lost; {} {} in order.",
                verb(lost, "title", "titles"),
                level.count(lost),
                verb(lost, "is", "are"),
                lowest.count(kept),
                verb(kept, "stays", "stay"),
            ));
        }
    }

    /// Give the scenes of the removed lowest level `level` to the sections
    /// above. One that is in none becomes one, keeping its title.
    fn merge_lowest(&mut self, level: &Level) {
        let above = self.levels.lowest().clone();
        let (mut lost, mut scenes, mut turned) = (0, 0, 0);
        let mut gained: BTreeMap<Slug, Vec<Slug>> = BTreeMap::new();
        self.drop_sections(|section, parent| {
            if section.level != level.id {
                return Fate::Stays;
            }
            match parent.filter(|p| p.level == above.id) {
                Some(parent) => {
                    lost += 1;
                    scenes += section.scenes.len();
                    gained.entry(parent.id.clone()).or_default().extend(section.scenes.iter().cloned());
                    Fate::Goes
                }
                None => {
                    turned += 1;
                    Fate::Becomes(above.id.clone())
                }
            }
        });
        for (id, scenes) in gained {
            if let Some(section) = self.structure.section_mut(&id) {
                section.scenes.extend(scenes);
            }
        }
        if lost > 0 {
            self.effects.push(format!(
                "The {} of {} {} lost; {scenes} {} to the {} {}, in order.",
                verb(lost, "title", "titles"),
                level.count(lost),
                verb(lost, "is", "are"),
                verb(scenes, "scene goes", "scenes go"),
                above.lower(),
                verb(lost, "it was in", "they were in"),
            ));
        }
        if turned > 0 {
            self.effects.push(format!(
                "{} outside any {} {}.",
                level.count(turned),
                above.lower(),
                verb(turned, &format!("becomes a {}", above.lower()), &format!("become {}", crate::levels::plural(&above.lower()))),
            ));
        }
    }

    /// Put each run of neighbours that the now required level `level`
    /// leaves without one in a new section of it.
    fn wrap(&mut self, level: &Slug) {
        let (Some(index), Some(wanted)) = (self.levels.index(level), self.levels.get(level).cloned()) else { return };
        let old = std::mem::take(&mut self.structure);
        let parents = old.parents();
        let level_of = |ix: usize| old.sections.get(ix).and_then(|s| self.levels.index(&s.level));
        let mut ids = old.clone();
        let mut sections: Vec<Section> = Vec::with_capacity(old.sections.len());
        // The new section that the last neighbour with this parent went in.
        let mut runs: HashMap<Option<usize>, Slug> = HashMap::new();
        let (mut number, mut made, mut moved) = (0, 0, 0);
        for (ix, section) in old.sections.iter().enumerate() {
            let parent = parents.get(ix).copied().flatten();
            let outside = parent.is_none_or(|p| level_of(p).is_some_and(|l| l < index));
            let mut section = section.clone();
            if outside && level_of(ix).is_some_and(|l| l > index) {
                moved += 1;
                let id = runs.entry(parent).or_insert_with(|| {
                    number += 1;
                    made += 1;
                    let title = format!("{} {number}", wanted.name);
                    let id = ids.new_id(&title, level);
                    let parent = parent.and_then(|p| old.sections.get(p)).map(|p| p.id.clone());
                    let new = Section { template: None, custom: Default::default(), level: level.clone(), id: id.clone(), parent, title, scenes: Vec::new() };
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
                if made == 1 { format!("a new {name}") } else { format!("{made} new {}", crate::levels::plural(&name)) }
            ));
        }
    }

    /// Put the scenes of each section in a new one of the new lowest level.
    fn wrap_scenes(&mut self, level: &Slug) {
        let name = self.levels.lowest().name.clone();
        let mut ids = self.structure.clone();
        let mut sections = Vec::new();
        let mut made = 0;
        for mut section in std::mem::take(&mut self.structure.sections) {
            let scenes = std::mem::take(&mut section.scenes);
            let parent = Some(section.id.clone());
            sections.push(section);
            if !scenes.is_empty() {
                made += 1;
                let title = format!("{name} {made}");
                let id = ids.new_id(&title, level);
                let new = Section { template: None, custom: Default::default(), level: level.clone(), id, parent, title, scenes };
                ids.sections.push(new.clone());
                sections.push(new);
            }
        }
        self.structure.sections = sections;
        if made > 0 {
            self.effects.push(format!(
                "The scenes of {made} {} put in {}.",
                verb(made, "section are", "sections are"),
                if made == 1 { format!("a new {}", name.to_lowercase()) } else { format!("{made} new {}", crate::levels::plural(&name.to_lowercase())) }
            ));
        }
    }

    /// Decide what becomes of each section, given the one it is in. What a
    /// section that goes held takes its place.
    fn drop_sections(&mut self, mut decide: impl FnMut(&Section, Option<&Section>) -> Fate) {
        let old = std::mem::take(&mut self.structure);
        let parents = old.parents();
        let fates: Vec<Fate> = (old.sections.iter().zip(&parents))
            .map(|(section, parent)| decide(section, parent.and_then(|ix| old.sections.get(ix))))
            .collect();
        // The nearest section around that stays as it is.
        let around = |mut parent: Option<usize>| {
            while let Some(ix) = parent.filter(|ix| !matches!(fates.get(*ix), Some(Fate::Stays))) {
                parent = parents.get(ix).copied().flatten();
            }
            parent.and_then(|ix| old.sections.get(ix)).map(|s| s.id.clone())
        };
        let sections = (old.sections.iter().zip(&fates).zip(&parents)).filter_map(|((section, fate), parent)| {
            let mut section = section.clone();
            if parent.is_some() {
                section.parent = around(*parent);
            }
            match fate {
                Fate::Stays => {}
                Fate::Goes => return None,
                Fate::Becomes(level) => section.level = level.clone(),
            }
            Some(section)
        });
        self.structure = Structure { sections: sections.collect() };
        self.structure.arrange();
    }
}

/// What becomes of a section when its level is removed.
enum Fate {
    Stays,
    Goes,
    /// A section of this level, with its title and its scenes. What was in
    /// it follows it.
    Becomes(Slug),
}
