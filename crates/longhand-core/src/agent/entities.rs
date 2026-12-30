//! Agent writes to entities and entity types: creating them as `agent`,
//! updating the agent's own in place, and proposing changes to the
//! writer's. Separate from the field checks (`fields.rs`), which say
//! whether a value fits the type.

use std::fs;

use super::fields::field_list;
use super::{Agent, Draft, EntityInput, FieldError, WriteOutcome, invalid, rel_string};
use crate::entity::{EntityFile, EntityMeta, EntityType, Provenance};
use crate::record_suggestion::Target;
use crate::{Error, Project, Result, Slug};

impl Project {
    /// Explicit review is independent of provenance and automatic upsert composition.
    pub fn agent_suggest_entry_change(&mut self, agent: &Agent, input: EntityInput, issue: Option<Slug>) -> Result<(String, std::path::PathBuf)> {
        let id = input.id.as_ref().ok_or_else(|| invalid("Choose an entry."))?;
        if input.note.trim().is_empty() || input.changes.is_some() || !input.sources.is_empty() {
            return Err(invalid("Give a reason and change only fields, name or prose."));
        }
        let current = self.entity(id).ok_or_else(|| invalid("Missing entry."))?;
        let ty = self.resolved_entity_type(&current.meta().kind).ok_or_else(|| invalid("Missing entry type."))?;
        for key in input.fields.keys() {
            self.field_kind(current.meta(), key)?;
        }
        let updated = self.merge_entity_input(&ty, current, &input)?;
        if same_entity(&updated, current) {
            return Err(invalid("Give at least one changed field, name or prose."));
        }
        let id = self.save_entry_suggestion(&updated, &agent.author(), &input.note, issue, Some(agent))?;
        let path = crate::record_suggestion::RecordSuggestion::file_path(&id);
        Ok((id, path))
    }

    /// Create or change an entity as `agent`. A new entity, or one whose
    /// provenance is `agent`, is written with provenance `agent`; a `human`
    /// or `confirmed` one gets a proposal (replacing the agent's earlier
    /// open proposal for it). Fails, writing nothing, if the input doesn't
    /// fit the type; the message lists what's allowed.
    ///
    /// A proposal builds on the agent's earlier open proposal for the same
    /// record, if that was made against the file as it is now, so several
    /// writes in a row add up to one proposal.
    pub fn agent_upsert_entity(&mut self, agent: &Agent, input: EntityInput) -> Result<WriteOutcome> {
        let ty = self.resolved_entity_type(&input.kind).ok_or_else(|| self.no_type_error(&input.kind))?;
        let Some(current) = input.id.as_ref().and_then(|id| self.entity(id)).cloned() else {
            return self.agent_create_entity(agent, &ty, &input);
        };
        let id = current.meta().id.clone();
        if current.meta().kind != input.kind {
            return Err(invalid(format!(
                "{id} is a {}, not a {}; an entity's type can't be changed (to make a new {}, leave out the id or \
                 pick an unused one)",
                current.meta().kind,
                input.kind,
                input.kind
            )));
        }
        // Provenance gates content changes. A source-only refresh can still
        // pass through propose_entity directly (`docs/spec/agents.md#agent-017`).
        if current.meta().provenance != Provenance::Agent {
            return self.propose_entity(agent, &ty, &current, &input);
        }
        let mut updated = self.merge_entity_input(&ty, &current, &input)?;
        if same_entity(&updated, &current) {
            return Ok(WriteOutcome::Unchanged { id });
        }
        if !input.sources.is_empty() {
            let mut meta = updated.meta().clone();
            meta.extra.insert("source_agent".into(), agent.author().into());
            updated.set_meta(meta)?;
        }
        let path = self.put_entity(updated)?;
        Ok(WriteOutcome::Updated { id, path: self.relative(&path) })
    }

    /// Create an entity type, or propose a change to an existing one.
    pub fn agent_upsert_entity_type(
        &mut self,
        agent: &Agent,
        id: &Slug,
        mut ty: EntityType,
        note: &str,
    ) -> Result<WriteOutcome> {
        ty.name = ty.name.trim().to_owned();
        ty.id = Some(id.clone());
        for field in &ty.fields {
            if let Some(to) = &field.to
                && field.kind == crate::fields::FieldKind::Ref
                && to != id
                && self.entity_type(to).is_none()
            {
                return Err(invalid(format!(
                    "the field \"{}\" refers to the type {to}, which doesn't exist; the types are {}",
                    field.key,
                    self.type_list()
                )));
            }
        }
        self.check_entity_type(id, &ty)?;
        let is_builtin = crate::entity::builtins::is_builtin_top_level(id);
        let disk_ty = if is_builtin {
            crate::entity::builtins::overlay_for_disk(id, &ty)
        } else {
            ty.clone()
        };
        let proposed = toml::to_string_pretty(&disk_ty).map_err(|e| Error::serialize("entity type", e))?;
        let Some(current) = self.entity_type(id) else {
            let path = self.add_entity_type(id, ty)?;
            return Ok(WriteOutcome::Created { id: id.clone(), path: self.relative(&path) });
        };
        let unchanged = WriteOutcome::Unchanged { id: id.clone() };
        let current_disk = if is_builtin {
            crate::entity::builtins::overlay_for_disk(id, current)
        } else {
            current.clone()
        };
        if toml::to_string_pretty(&current_disk).ok().as_deref() == Some(proposed.as_str()) {
            return Ok(unchanged);
        }
        let abs = self.entity_type_path(id);
        let base = if is_builtin && !abs.is_file() {
            toml::to_string_pretty(&current_disk).map_err(|e| Error::serialize("entity type", e))?
        } else {
            fs::read_to_string(&abs).map_err(|e| Error::io(&abs, e))?
        };
        if base == proposed {
            return Ok(unchanged);
        }
        let target = Target::EntityType(id.clone());
        let earlier = self.own_proposals(agent, &target);
        if earlier.iter().any(|p| p.base == base && p.proposed == proposed) {
            return Ok(unchanged);
        }
        let draft = Draft { target, path: rel_string(&self.relative(&abs)), base, proposed, note };
        let (proposal, path) = self.write_proposal(agent, draft, &earlier)?;
        Ok(WriteOutcome::Proposed { id: id.clone(), proposal, path })
    }

    fn agent_create_entity(&mut self, agent: &Agent, ty: &EntityType, input: &EntityInput) -> Result<WriteOutcome> {
        let type_name = ty.name.to_lowercase();
        let name = input.name.as_deref().map(str::trim).unwrap_or_default();
        if name.is_empty() {
            return Err(invalid(match &input.id {
                Some(id) => format!("there's no entity {id}; to create a {type_name} with that id, give its name too"),
                None => format!("a new {type_name} needs a name"),
            }));
        }
        let id = match &input.id {
            Some(id) if !self.entity_id_free(id) => {
                return Err(invalid(format!(
                    "the id {id} is taken by a sheet that didn't load (see the project's problems); pick another \
                     id, or leave it out to make one from the name"
                )));
            }
            Some(id) => id.clone(),
            None => {
                let lower = name.to_lowercase();
                let entities = self.entities_of(&input.kind);
                if let Some(same) = entities.into_iter().find(|e| e.meta().name.trim().to_lowercase() == lower) {
                    let same = &same.meta().id;
                    return Err(invalid(format!(
                        "a {type_name} named {name} already exists ({same}); pass id \"{same}\" to change it, or \
                         give the new one a different name"
                    )));
                }
                let base = Slug::from_title(name).unwrap_or_else(|| Slug::new("entity").expect("valid"));
                let related = crate::related::Relations::read(self.root())?;
                Slug::unique(base, |s| {
                    !self.entity_id_free(s) || related.reserved(crate::related::Kind::Entry, s)
                })
            }
        };
        let mut meta = EntityMeta::new(id.clone(), input.kind.clone(), name);
        crate::entity::populate_name_parts(&mut meta, ty);
        meta.provenance = Provenance::Agent;
        if !input.sources.is_empty() {
            meta.extra.insert("source_agent".into(), agent.author().into());
        }
        let blank = EntityFile::new(meta, "")?;
        let entity = self.merge_entity_input(ty, &blank, input)?;
        let path = self.put_entity(entity)?;
        Ok(WriteOutcome::Created { id, path: self.relative(&path) })
    }

    /// Propose `input` as a change to `current`, a `human` or `confirmed`
    /// entity.
    fn propose_entity(
        &mut self,
        agent: &Agent,
        ty: &EntityType,
        current: &EntityFile,
        input: &EntityInput,
    ) -> Result<WriteOutcome> {
        let id = current.meta().id.clone();
        self.check_entity_on_disk(&id)?;
        let abs = self.entity_path(&id).ok_or_else(|| invalid(format!("no entity {id}")))?;
        let base = current.to_text();
        let target = Target::Entity(id.clone());
        let earlier = self.own_proposals(agent, &target);
        // Build on the agent's open proposal, if it was made against the
        // file as it is now and still parses as this entity.
        let start = earlier.iter().filter(|p| p.base == base).find_map(|p| {
            let doc = EntityFile::parse(&abs, &p.proposed, || current.meta().clone()).ok()?;
            (doc.meta().id == id && doc.meta().kind == current.meta().kind).then_some(doc)
        });
        let builds_on_earlier = start.is_some();
        let start = start.unwrap_or_else(|| current.clone());
        let mut updated = self.merge_entity_input(ty, &start, input)?;
        if updated.meta().provenance != current.meta().provenance {
            let mut meta = updated.meta().clone();
            meta.provenance = current.meta().provenance;
            updated.set_meta(meta)?;
        }
        let unchanged = WriteOutcome::Unchanged { id: id.clone() };
        if same_entity_but_hashes(&updated, current) {
            // Nothing the writer wrote changes. Back to the file as it is:
            // the earlier proposal is withdrawn.
            if builds_on_earlier {
                for p in &earlier {
                    self.finish_decision(p, crate::record_suggestion::Decision::Rejected)?;
                }
            }
            // New hashes alone are written in place
            // (`docs/design/file-formats/story-records.md`, "Staleness").
            if updated.meta().source_hashes == current.meta().source_hashes {
                return Ok(unchanged);
            }
            let mut stamped = current.clone();
            let mut meta = current.meta().clone();
            meta.source_hashes = updated.meta().source_hashes.clone();
            meta.extra.insert("source_agent".into(), agent.author().into());
            stamped.set_meta(meta)?;
            let path = self.put_entity(stamped)?;
            return Ok(WriteOutcome::Updated { id, path: self.relative(&path) });
        }
        if same_entity(&updated, &start) {
            return Ok(unchanged);
        }
        let path = rel_string(&self.relative(&abs));
        let draft = Draft { target, path, base, proposed: updated.to_text(), note: &input.note };
        let (proposal, path) = self.write_proposal(agent, draft, &earlier)?;
        Ok(WriteOutcome::Proposed { id, proposal, path })
    }

    /// `base` with `input`'s name, fields and prose merged in, checked
    /// against the type, and its sources stamped. Every problem is reported
    /// at once.
    fn merge_entity_input(&self, ty: &EntityType, base: &EntityFile, input: &EntityInput) -> Result<EntityFile> {
        let mut meta = base.meta().clone();
        let mut errors = Vec::new();
        let mut unknown = false;
        if let Some(name) = &input.name {
            match name.trim() {
                "" => errors.push("the name can't be blank".to_owned()),
                name => meta.name = name.to_owned(),
            }
        }
        for (key, value) in &input.fields {
            match self.check_field(ty, &meta, key, value) {
                Ok(value) => meta.set_field(key, value),
                Err(FieldError::Unknown) => {
                    unknown = true;
                    errors.push(format!("{} has no field \"{key}\"", ty.name));
                }
                Err(FieldError::Invalid(message)) => errors.push(message),
            }
        }
        if let Some(changes) = &input.changes {
            match self.check_entity_changes(ty, &meta, changes) {
                Ok(validated) => meta.changes = validated,
                Err(mut change_errors) => errors.append(&mut change_errors),
            }
        }
        if unknown {
            errors.push(format!(
                "The fields of {} are: {}. (To add a field, change the type with upsert_entity_type.)",
                ty.name,
                field_list(ty)
            ));
        }
        if !errors.is_empty() {
            return Err(invalid(errors.join("\n")));
        }
        self.stamp_sources(&mut meta.source_hashes, &input.sources);
        let mut doc = base.clone();
        if &meta != base.meta() {
            doc.set_meta(meta)?;
        }
        if let Some(prose) = &input.prose {
            let prose = normalize_prose(prose);
            if base.prose().trim_end() != prose.trim_end() {
                doc.set_prose(prose);
            }
        }
        Ok(doc)
    }
}

fn same_entity(a: &EntityFile, b: &EntityFile) -> bool {
    a.meta() == b.meta() && a.prose() == b.prose()
}

/// The same but for `source_hashes`: the same as far as the writer is
/// concerned.
fn same_entity_but_hashes(a: &EntityFile, b: &EntityFile) -> bool {
    let (mut x, mut y) = (a.meta().clone(), b.meta().clone());
    x.source_hashes.clear();
    y.source_hashes.clear();
    x == y && a.prose() == b.prose()
}

/// Prose for a sheet's body: no blank lines before it, one newline after.
fn normalize_prose(prose: &str) -> String {
    let prose = prose.trim_start_matches(['\n', '\r']).trim_end();
    if prose.is_empty() { String::new() } else { format!("{prose}\n") }
}
