//! Fact groups (`codex/facts/groups/<id>.toml`): loading, creating, saving,
//! renaming, deleting, and moving facts between groups.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{StoryTarget, parse_group, same_value};
use crate::fsutil::{read_to_string, write_atomic};
use crate::project::{files_with_extension, read_if_exists, remove_file_if_exists};
use crate::story::fact_groups::{FACT_GROUPS_DIR, FactGroup};
use crate::story::records::Fact;
use crate::{Error, Problem, Project, Result, Slug};

impl Project {
    pub(super) fn load_fact_groups(&mut self, problems: &mut Vec<Problem>) {
        let dir = self.root.join(FACT_GROUPS_DIR);
        for (id, path) in files_with_extension(&dir, "toml", problems) {
            let parsed = read_to_string(&path).map_err(|e| e.to_string()).and_then(|text| parse_group(&text, &id));
            match parsed {
                Ok(group) => {
                    self.story.fact_groups.insert(id, group);
                }
                Err(message) => problems.push(Problem { path, message }),
            }
        }
    }

    pub fn fact_groups(&self) -> &BTreeMap<Slug, FactGroup> {
        &self.story.fact_groups
    }

    pub fn fact_group(&self, id: &Slug) -> Option<&FactGroup> {
        self.story.fact_groups.get(id)
    }

    pub fn fact_group_path(&self, id: &Slug) -> PathBuf {
        self.root.join(FACT_GROUPS_DIR).join(format!("{id}.toml"))
    }

    /// Facts belonging to `group` (or ungrouped facts when `None`), in ID order.
    pub fn facts_in_group(&self, group: Option<&Slug>) -> Vec<&Fact> {
        self.story.facts.values().filter(|f| f.group.as_ref() == group).collect()
    }

    /// Facts whose `subjects` list or structured participants include `entity`.
    pub fn facts_about_entity(&self, entity: &Slug) -> Vec<&Fact> {
        self.story
            .facts
            .values()
            .filter(|f| f.subjects.contains(entity) || f.structure.as_ref().is_some_and(|s| s.involves(entity)))
            .collect()
    }

    /// Facts that have a knowledge history (`[[state]]`) for `who`.
    pub fn facts_known_by(&self, who: &str) -> Vec<&Fact> {
        self.story.facts.values().filter(|f| f.states.iter().any(|s| s.who == who)).collect()
    }

    /// The primary live Codex entry `fact` belongs to in the Facts binder:
    /// its structured subject when present and live, otherwise the first live
    /// entry in `fact.subjects`.
    pub fn fact_primary_entity<'a>(&self, fact: &'a Fact) -> Option<&'a Slug> {
        fact.structure
            .as_ref()
            .map(|s| &s.subject)
            .filter(|id| self.entity(id).is_some())
            .or_else(|| fact.subjects.iter().find(|id| self.entity(id).is_some()))
    }

    /// The primary live Codex entry `group_id` belongs to in the Facts binder:
    /// its explicit `subject` when set and live, otherwise the common primary
    /// entity shared by all of its member facts (if non-empty and unanimous).
    pub fn fact_group_primary_entity(&self, group_id: &Slug) -> Option<Slug> {
        let group = self.fact_group(group_id)?;
        if let Some(subject) = &group.subject
            && self.entity(subject).is_some()
        {
            return Some(subject.clone());
        }
        let members = self.facts_in_group(Some(group_id));
        let first = self.fact_primary_entity(members.first()?)?;
        members.iter().skip(1).all(|f| self.fact_primary_entity(f) == Some(first)).then(|| first.clone())
    }

    pub fn create_fact_group(&mut self, name: &str, description: &str) -> Result<Slug> {
        self.create_fact_group_for(name, description, None)
    }

    pub fn create_fact_group_for(&mut self, name: &str, description: &str, subject: Option<Slug>) -> Result<Slug> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Invalid("a fact group needs a name".into()));
        }
        let base = Slug::from_title(name).unwrap_or_else(|| Slug::new("fact-group").expect("valid"));
        let id = Slug::unique(base, |s| self.fact_group(s).is_some() || self.fact_group_path(s).exists());
        let mut group = FactGroup::new(id.clone(), name);
        group.description = description.trim().to_owned();
        group.subject = subject;
        self.put_fact_group(group)?;
        Ok(id)
    }

    pub fn save_fact_group(&mut self, group: FactGroup) -> Result<()> {
        let id = group.id.clone();
        let current = self.fact_group(&id).ok_or_else(|| Error::Invalid(format!("no fact group {id}")))?;
        if same_value(current, &group) {
            return Ok(());
        }
        if group.name.trim().is_empty() {
            return Err(Error::Invalid("a fact group needs a name".into()));
        }
        self.check_fact_group_on_disk(&id)?;
        self.put_fact_group(group)
    }

    pub fn overwrite_fact_group(&mut self, group: FactGroup) -> Result<()> {
        self.put_fact_group(group)
    }

    /// Delete a fact group. Member facts keep living as ungrouped facts (their
    /// `group` is cleared cleanly).
    pub fn delete_fact_group(&mut self, id: &Slug) -> Result<()> {
        if self.fact_group(id).is_none() {
            return Err(Error::Invalid(format!("no fact group {id}")));
        }
        let members: Vec<Fact> = self
            .story
            .facts
            .values()
            .filter(|f| f.group.as_ref() == Some(id))
            .cloned()
            .collect();
        for member in &members {
            self.check_record_on_disk::<Fact>(&member.id)?;
        }
        let path = self.fact_group_path(id);
        remove_file_if_exists(&path)?;
        self.story.fact_groups.remove(id);
        self.problems.retain(|p| p.path != path);
        for mut member in members {
            member.group = None;
            self.overwrite_record(member)?;
        }
        Ok(())
    }

    /// Rename a fact group's ID and update every fact pointing to it.
    pub fn change_fact_group_id(&mut self, id: &Slug, new_id: &Slug) -> Result<usize> {
        let mut current = self.fact_group(id).cloned().ok_or_else(|| Error::Invalid(format!("no fact group {id}")))?;
        if id == new_id {
            return Ok(0);
        }
        if self.fact_group(new_id).is_some() || self.fact_group_path(new_id).exists() {
            return Err(Error::Invalid(format!("a fact group with the id {new_id} already exists")));
        }
        let plan = self.plan_retarget(&StoryTarget::FactGroup(id.clone()), new_id);
        self.check_fact_group_on_disk(id)?;
        self.check_retarget(&plan)?;
        current.id = new_id.clone();
        let old_path = self.fact_group_path(id);
        self.put_fact_group(current)?;
        self.story.fact_groups.remove(id);
        remove_file_if_exists(&old_path)?;
        self.problems.retain(|p| p.path != old_path);
        self.apply_retarget(plan)
    }

    /// Move a fact into `group` (or ungroup it when `None`).
    pub fn move_fact_to_group(&mut self, fact_id: &Slug, group: Option<Slug>) -> Result<()> {
        if let Some(ref gid) = group
            && self.fact_group(gid).is_none()
        {
            return Err(Error::Invalid(format!("no fact group {gid}")));
        }
        let mut fact = self.record::<Fact>(fact_id).cloned().ok_or_else(|| Error::Invalid(format!("no fact {fact_id}")))?;
        if fact.group == group {
            return Ok(());
        }
        fact.group = group;
        self.save_record(fact)
    }

    pub(super) fn check_fact_group_on_disk(&self, id: &Slug) -> Result<()> {
        let Some(current) = self.fact_group(id) else { return Ok(()) };
        let path = self.fact_group_path(id);
        let Some(text) = read_if_exists(&path)? else {
            return Err(Error::ChangedOnDisk(path));
        };
        match parse_group(&text, id) {
            Ok(disk) if same_value(current, &disk) => Ok(()),
            _ => Err(Error::ChangedOnDisk(path)),
        }
    }

    pub(super) fn put_fact_group(&mut self, group: FactGroup) -> Result<()> {
        let path = self.fact_group_path(&group.id);
        let text = group.to_toml()?;
        write_atomic(&path, text.as_bytes())?;
        self.story.fact_groups.insert(group.id.clone(), group);
        self.problems.retain(|p| p.path != path);
        Ok(())
    }
}
