//! Agents' writes to story records: events, facts and threads
//! (`docs/design/agents/milestone-6.md`).

use std::fs;

use serde_json::Value;

use super::fields::scalar_string;
use super::{Agent, Draft, FieldError, RecordInput, WriteOutcome, invalid, rel_string};
use crate::entity::Provenance;
use crate::project::Stored;
use crate::project::story::{a_kind, parse_record, same_value, title_key};
use crate::record_suggestion::Target;
use crate::story::records::{self, Event, Fact, RecordKind, SourceHashes, StoryRecord, Thread};
use crate::{Project, Result, Slug};

impl Project {
    /// Recheck references and values in saved suggestions using the same
    /// validators as submission. A supporting record may have disappeared.
    pub(crate) fn validate_story_suggestion<R: AgentRecord>(&self, record: &R) -> Result<()> {
        let mut checked = record.clone();
        let value = serde_json::to_value(record).map_err(|e| invalid(e.to_string()))?;
        let map = value.as_object().ok_or_else(|| invalid("Invalid record."))?;
        for (key, value) in map {
            match R::merge(self, &mut checked, key, value) {
                Err(FieldError::Invalid(message)) => return Err(invalid(message)),
                Ok(()) | Err(FieldError::Unknown) => {}
            }
        }
        for (scene, hash) in record.source_hashes() {
            self.check_review_target(scene)?;
            if self.scene_hash(scene).as_ref() != Some(hash) {
                return Err(invalid("A supporting scene changed."));
            }
        }
        Ok(())
    }

    /// Create or change an event, fact or thread as `agent`, as
    /// [`Project::agent_upsert_entity`] does for entities: a new record, or
    /// an `agent` one, is written (as `agent`); a `human` or `confirmed`
    /// one gets a proposal, unless the write changes only its source
    /// hashes, which are written in place. Fails, writing nothing, if the
    /// input doesn't fit (unknown keys, missing references, a time that
    /// doesn't parse or resolve, an unknown state or kind); the message
    /// lists what's allowed.
    pub fn agent_upsert_record(&mut self, agent: &Agent, input: RecordInput) -> Result<WriteOutcome> {
        match input.kind {
            RecordKind::Event => self.agent_upsert::<Event>(agent, &input),
            RecordKind::Fact => self.agent_upsert::<Fact>(agent, &input),
            RecordKind::Thread => self.agent_upsert::<Thread>(agent, &input),
        }
    }

    /// Stamp each of `sources` with its scene's current hash; a scene that
    /// doesn't exist is removed. Other sources stay.
    pub(crate) fn stamp_sources(&self, hashes: &mut SourceHashes, sources: &[Slug]) {
        for scene in sources {
            match self.scene_hash(scene) {
                Some(hash) => {
                    hashes.insert(scene.clone(), hash);
                }
                None => {
                    hashes.remove(scene);
                }
            }
        }
    }

    fn agent_upsert<R: AgentRecord>(&mut self, agent: &Agent, input: &RecordInput) -> Result<WriteOutcome> {
        let Some(current) = input.id.as_ref().and_then(|id| self.record::<R>(id)).cloned() else {
            return self.agent_create_record::<R>(agent, input);
        };
        let id = current.id().clone();
        if current.provenance() != Provenance::Agent {
            return self.propose_record(agent, &current, input);
        }
        let mut updated = self.merge_record_input(&current, input)?;
        if same_value(&updated, &current) {
            return Ok(WriteOutcome::Unchanged { id });
        }
        if !input.sources.is_empty() {
            updated.extra_mut().insert("source_agent".into(), agent.author().into());
        }
        self.check_record_on_disk::<R>(&id)?;
        let path = self.put_record(updated)?;
        Ok(WriteOutcome::Updated { id, path: self.relative(&path) })
    }

    fn agent_create_record<R: AgentRecord>(&mut self, agent: &Agent, input: &RecordInput) -> Result<WriteOutcome> {
        let (kind, key) = (R::KIND.key(), title_key(R::KIND));
        let explicit_title = input.fields.get(key).and_then(scalar_string).unwrap_or_default();
        let derived_title = if explicit_title.trim().is_empty() && R::KIND == RecordKind::Fact {
            input
                .fields
                .get("structure")
                .and_then(|v| self.check_structure(v).ok().flatten())
                .map(|s| self.render_structured_statement(&s))
                .unwrap_or_default()
        } else {
            String::new()
        };
        let title_owned = if !explicit_title.trim().is_empty() { explicit_title } else { derived_title };
        let title = title_owned.trim();
        if title.is_empty() {
            return Err(invalid(match &input.id {
                Some(id) => format!("there's no {kind} {id}; to create {} with that id, give its {key} too", a_kind(R::KIND)),
                None => format!("a new {kind} needs a {key}"),
            }));
        }
        let id = match &input.id {
            Some(id) if !self.record_id_free::<R>(id) => {
                return Err(invalid(format!(
                    "the id {id} is taken by a {kind} file that didn't load (see the project's problems); pick \
                     another id, or leave it out to make one from the {key}"
                )));
            }
            Some(id) => id.clone(),
            None => {
                let lower = title.to_lowercase();
                if let Some(same) = self.records::<R>().values().find(|r| r.title().trim().to_lowercase() == lower) {
                    let same = same.id();
                    return Err(invalid(format!(
                        "{} with the {key} \"{title}\" already exists ({same}); pass id \"{same}\" to change it, or \
                         give the new one a different {key}",
                        a_kind(R::KIND)
                    )));
                }
                let base = Slug::from_title(title).unwrap_or_else(|| Slug::new(kind).expect("valid"));
                Slug::unique(base, |s| !self.record_id_free::<R>(s))
            }
        };
        let mut blank = R::new(id.clone(), title);
        blank.set_provenance(Provenance::Agent);
        let mut record = self.merge_record_input(&blank, input)?;
        self.fill_in_new_record(&mut record);
        if !input.sources.is_empty() {
            record.extra_mut().insert("source_agent".into(), agent.author().into());
        }
        let path = self.put_record(record)?;
        Ok(WriteOutcome::Created { id, path: self.relative(&path) })
    }

    /// Propose `input` as a change to `current`, a `human` or `confirmed`
    /// record; or, if it changes only the source hashes, write those.
    fn propose_record<R: AgentRecord>(
        &mut self,
        agent: &Agent,
        current: &R,
        input: &RecordInput,
    ) -> Result<WriteOutcome> {
        let id = current.id().clone();
        self.check_record_on_disk::<R>(&id)?;
        let abs = self.record_path::<R>(&id);
        let base = match fs::read_to_string(&abs) {
            Ok(text) => text,
            Err(_) => {
                if R::KIND == RecordKind::Event
                    && let Some(entity) = self.entity(&id)
                {
                    entity.to_text()
                } else {
                    records::to_toml(current)?
                }
            }
        };
        let target = target(R::KIND, id.clone());
        let earlier = self.own_proposals(agent, &target);
        // Build on the agent's open proposal, if it was made against the
        // file as it is now and still parses as this record.
        let start = earlier.iter().filter(|p| p.base == base).find_map(|p| {
            if R::KIND == RecordKind::Event && p.proposed.trim_start().starts_with("---") {
                let kind = self.entity(&id).map(|e| e.meta().kind.clone()).unwrap_or_else(|| self.event_type_id());
                let doc = crate::entity::EntityFile::parse(&abs, &p.proposed, || {
                    crate::entity::EntityMeta::new(id.clone(), kind.clone(), id.to_string())
                })
                .ok()?;
                let ev = crate::project::story::events::event_from_entity(&doc);
                serde_json::to_value(ev).ok().and_then(|v| serde_json::from_value::<R>(v).ok())
            } else {
                parse_record::<R>(&p.proposed, &id).ok()
            }
        });
        let builds_on_earlier = start.is_some();
        let start = start.unwrap_or_else(|| current.clone());
        let mut updated = self.merge_record_input(&start, input)?;
        updated.set_provenance(current.provenance());

        let unchanged = WriteOutcome::Unchanged { id: id.clone() };
        if same_but_hashes(&updated, current) {
            // Nothing the writer wrote changes: no proposal (an earlier one
            // is withdrawn), and new hashes are written in place.
            if builds_on_earlier {
                for p in &earlier {
                    self.finish_decision(p, crate::record_suggestion::Decision::Rejected)?;
                }
            }
            if updated.source_hashes() == current.source_hashes() {
                return Ok(unchanged);
            }
            let mut stamped = current.clone();
            *stamped.source_hashes_mut() = updated.source_hashes().clone();
            stamped.extra_mut().insert("source_agent".into(), agent.author().into());
            let path = self.put_record(stamped)?;
            return Ok(WriteOutcome::Updated { id, path: self.relative(&path) });
        }
        if same_value(&updated, &start) {
            return Ok(unchanged);
        }
        let path = rel_string(&self.relative(&abs));
        let proposed = if R::KIND == RecordKind::Event
            && let Some(existing) = self.entity(&id)
        {
            let value = serde_json::to_value(&updated).map_err(|e| crate::Error::serialize("event", e))?;
            let event: Event = serde_json::from_value(value).map_err(|e| crate::Error::serialize("event", e))?;
            let mut doc = existing.clone();
            let mut meta = doc.meta().clone();
            crate::project::story::events::apply_event_to_meta(&event, &mut meta);
            doc.set_meta(meta)?;
            doc.to_text()
        } else {
            records::to_toml(&updated)?
        };
        let draft = Draft { target, path, base, proposed, note: &input.note };
        let (proposal, path) = self.write_proposal(agent, draft, &earlier)?;
        Ok(WriteOutcome::Proposed { id, proposal, path })
    }

    /// `base` with `input`'s fields merged in and its sources stamped.
    /// Every problem is reported at once.
    fn merge_record_input<R: AgentRecord>(&self, base: &R, input: &RecordInput) -> Result<R> {
        let mut record = base.clone();
        let mut errors = Vec::new();
        let mut unknown = false;
        for (key, value) in &input.fields {
            let result = match key.as_str() {
                "id" => Err(FieldError::Invalid(
                    "give the id as id, not in the fields (an id is changed only by the writer)".into(),
                )),
                "provenance" => Err(FieldError::Invalid("provenance is set by Longhand, not by agents".into())),
                "source_hashes" => Err(FieldError::Invalid(
                    "source_hashes is set by Longhand: pass the scenes you based the write on as sources".into(),
                )),
                _ => R::merge(self, &mut record, key, value),
            };
            match result {
                Ok(()) => {}
                Err(FieldError::Unknown) => {
                    unknown = true;
                    errors.push(format!("{} has no \"{key}\"", a_kind(R::KIND)));
                }
                Err(FieldError::Invalid(message)) => errors.push(message),
            }
        }
        if unknown {
            errors.push(format!("The keys of {} are: {}.", a_kind(R::KIND), R::KEYS));
        }
        if !errors.is_empty() {
            return Err(invalid(errors.join("\n")));
        }
        R::finish(self, &mut record, input);
        self.stamp_sources(record.source_hashes_mut(), &input.sources);
        Ok(record)
    }
}

fn target(kind: RecordKind, id: Slug) -> Target {
    match kind {
        RecordKind::Event => Target::Event(id),
        RecordKind::Fact => Target::Fact(id),
        RecordKind::Thread => Target::Thread(id),
    }
}

/// The same but for `source_hashes`: the same as far as the writer is
/// concerned.
fn same_but_hashes<R: StoryRecord>(a: &R, b: &R) -> bool {
    let (mut a, mut b) = (a.clone(), b.clone());
    a.source_hashes_mut().clear();
    b.source_hashes_mut().clear();
    same_value(&a, &b)
}

/// How an agent's fields merge into each kind of record.
pub(crate) trait AgentRecord: Stored {
    /// The keys, with what they take, for messages.
    const KEYS: &'static str;

    /// Merge one key's value into the record; [`FieldError::Unknown`] for
    /// a key the kind doesn't have.
    fn merge(project: &Project, record: &mut Self, key: &str, value: &Value) -> Result<(), FieldError>;

    /// Post-merge hook once all fields are applied.
    fn finish(_project: &Project, _record: &mut Self, _input: &RecordInput) {}
}

mod merge;
mod values;

#[cfg(test)]
mod tests;
