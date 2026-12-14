//! Agents' writes to story records: events, facts and threads
//! (`docs/design.md` §4, "In the app (milestone 6)").

use std::fs;

use serde_json::Value;

use super::{Agent, Draft, FieldError, RecordInput, WriteOutcome, invalid, rel_string, scalar_string, value_kind};
use crate::entity::Provenance;
use crate::project::Stored;
use crate::project::story::{a_kind, parse_record, same_value, title_key};
use crate::proposal::Target;
use crate::story::records::{
    self, Change, CharacterStates, Event, Fact, KnowledgeState, READER, RecordKind, SourceHashes, StoryRecord,
    THREAD_COLORS, Thread, ThreadKind,
};
use crate::story::time::{TimeRef, TimeSpec};
use crate::{Project, Result, Slug};

impl Project {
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
            return self.agent_create_record::<R>(input);
        };
        let id = current.id().clone();
        if current.provenance() != Provenance::Agent {
            return self.propose_record(agent, &current, input);
        }
        let updated = self.merge_record_input(&current, input)?;
        if same_value(&updated, &current) {
            return Ok(WriteOutcome::Unchanged { id });
        }
        self.check_record_on_disk::<R>(&id)?;
        let path = self.put_record(updated)?;
        Ok(WriteOutcome::Updated { id, path: self.relative(&path) })
    }

    fn agent_create_record<R: AgentRecord>(&mut self, input: &RecordInput) -> Result<WriteOutcome> {
        let (kind, key) = (R::KIND.key(), title_key(R::KIND));
        let title = input.fields.get(key).and_then(scalar_string).unwrap_or_default();
        let title = title.trim();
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
            Err(_) => records::to_toml(current)?,
        };
        let target = target(R::KIND, id.clone());
        let earlier = self.own_proposals(agent, &target);
        // Build on the agent's open proposal, if it was made against the
        // file as it is now and still parses as this record.
        let start = earlier.iter().filter(|p| p.base == base).find_map(|p| parse_record::<R>(&p.proposed, &id).ok());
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
                    self.reject_proposal(&p.id)?;
                }
            }
            if updated.source_hashes() == current.source_hashes() {
                return Ok(unchanged);
            }
            let mut stamped = current.clone();
            *stamped.source_hashes_mut() = updated.source_hashes().clone();
            let path = self.put_record(stamped)?;
            return Ok(WriteOutcome::Updated { id, path: self.relative(&path) });
        }
        if same_value(&updated, &start) {
            return Ok(unchanged);
        }
        let path = rel_string(&self.relative(&abs));
        let draft = Draft { target, path, base, proposed: records::to_toml(&updated)?, note: &input.note };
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
        self.stamp_sources(record.source_hashes_mut(), &input.sources);
        Ok(record)
    }

    // ---- Values ---------------------------------------------------------

    /// Ids of existing things of one kind: a list, deduplicated. `own`: the
    /// event being written, which can't refer to itself.
    fn ref_list(&self, key: &str, value: &Value, to: Ref, own: Option<&Slug>) -> Result<Vec<Slug>, FieldError> {
        let Value::Array(items) = value else {
            return Err(FieldError::Invalid(format!(
                "{key} takes a list of {} ids, e.g. [\"{}\"], not {} ({value})",
                to.name(),
                to.example(),
                value_kind(value)
            )));
        };
        let mut out: Vec<Slug> = Vec::new();
        for item in items {
            let id = self.ref_one(key, item, to, own)?;
            if !out.contains(&id) {
                out.push(id);
            }
        }
        Ok(out)
    }

    /// The id of an existing thing of one kind.
    fn ref_one(&self, key: &str, value: &Value, to: Ref, own: Option<&Slug>) -> Result<Slug, FieldError> {
        let Some(text) = value.as_str().map(str::trim) else {
            return Err(FieldError::Invalid(format!(
                "{key} takes {} ids (strings), not {} ({value})",
                to.name(),
                value_kind(value)
            )));
        };
        let Ok(id) = Slug::new(text) else {
            return Err(FieldError::Invalid(format!(
                "{key}: \"{text}\" isn't {} id; ids look like {} ({})",
                to.a_name(),
                to.example(),
                to.where_listed()
            )));
        };
        if to == Ref::Event && own == Some(&id) {
            return Err(FieldError::Invalid(format!("{key}: an event can't refer to itself")));
        }
        if !self.ref_exists(to, &id) {
            return Err(FieldError::Invalid(format!(
                "{key}: there's no {} {id}; use the id of an existing one ({})",
                to.name(),
                to.where_listed()
            )));
        }
        Ok(id)
    }

    fn ref_exists(&self, to: Ref, id: &Slug) -> bool {
        match to {
            Ref::Entity => self.entity(id).is_some(),
            Ref::Scene => self.scene(id).is_some(),
            Ref::Event => self.record::<Event>(id).is_some(),
            Ref::Thread => self.record::<Thread>(id).is_some(),
        }
    }

    /// A time, checked: its shape, its references and calendar, and that it
    /// resolves now.
    fn check_time(&self, value: &Value, own: &Slug) -> Result<Option<TimeSpec>, FieldError> {
        let wrong = |why: String| FieldError::Invalid(format!("time: {why}. {TIME_HELP}"));
        let spec = match value {
            Value::Null => return Ok(None),
            Value::String(_) | Value::Number(_) => TimeSpec::at(scalar_string(value).unwrap_or_default().trim()),
            Value::Object(map) => {
                for (key, inner) in map {
                    if !TIME_KEYS.contains(&key.as_str()) {
                        return Err(wrong(format!("a time has no \"{key}\"")));
                    }
                    if let ("after" | "before", Value::Object(relative)) = (key.as_str(), inner)
                        && let Some(other) = relative.keys().find(|k| !["event", "scene", "offset"].contains(&k.as_str()))
                    {
                        return Err(wrong(format!("{key} takes event or scene, and offset; not \"{other}\"")));
                    }
                }
                serde_json::from_value::<TimeSpec>(value.clone()).map_err(|e| wrong(e.to_string()))?
            }
            _ => return Err(wrong(format!("not {} ({value})", value_kind(value)))),
        };
        spec.check().map_err(wrong)?;
        if spec.reference() == Some(TimeRef::Event(own.clone())) {
            return Err(FieldError::Invalid("time: an event's time can't be relative to itself".into()));
        }
        if let Some(reference) = spec.reference() {
            let (to, id) = match &reference {
                TimeRef::Event(id) => (Ref::Event, id),
                TimeRef::Scene(id) => (Ref::Scene, id),
            };
            if !self.ref_exists(to, id) {
                return Err(FieldError::Invalid(format!(
                    "time: there's no {} {id} for it to be relative to ({})",
                    to.name(),
                    to.where_listed()
                )));
            }
        }
        self.resolve_time(&spec).map_err(|e| FieldError::Invalid(format!("time: {e}")))?;
        Ok(Some(spec))
    }

    /// A fact's `states`: each `who` given gets the list of changes given
    /// (`null` or an empty list removes them).
    fn merge_states(&self, fact: &mut Fact, value: &Value) -> Result<(), FieldError> {
        let Value::Object(map) = value else {
            return Err(FieldError::Invalid(format!("states: not {} ({value}). {STATES_HELP}", value_kind(value))));
        };
        let mut errors = Vec::new();
        for (who, changes) in map {
            let who = who.trim();
            let known = who == READER || Slug::new(who).is_ok_and(|id| self.entity(&id).is_some());
            if !known {
                errors.push(format!(
                    "states: there's no entity {who}; a fact's states are keyed by entity ids (list_entities shows \
                     them), or \"{READER}\" for the reader"
                ));
                continue;
            }
            let list = match changes {
                Value::Null => Vec::new(),
                Value::Array(items) => items.clone(),
                other => {
                    errors.push(format!(
                        "states.{who}: takes the character's complete list of changes, not {} ({other}). {STATES_HELP}",
                        value_kind(other)
                    ));
                    continue;
                }
            };
            let mut parsed = Vec::new();
            for (n, change) in list.iter().enumerate() {
                match self.check_change(change) {
                    Ok(change) => parsed.push(change),
                    Err(message) => errors.push(format!("states.{who}[{}]: {message}", n + 1)),
                }
            }
            let at = fact.states.iter().position(|s| s.who == who);
            match (at, parsed.is_empty()) {
                (Some(at), true) => {
                    fact.states.remove(at);
                }
                (Some(at), false) => fact.states[at].changes = parsed,
                (None, true) => {}
                (None, false) => {
                    fact.states.push(CharacterStates { who: who.to_owned(), changes: parsed, extra: toml::Table::new() });
                }
            }
        }
        if errors.is_empty() { Ok(()) } else { Err(FieldError::Invalid(errors.join("\n"))) }
    }

    fn check_change(&self, value: &Value) -> std::result::Result<Change, String> {
        let Value::Object(map) = value else {
            return Err(format!("a change is an object, not {} ({value}). {CHANGE_HELP}", value_kind(value)));
        };
        if let Some(other) = map.keys().find(|k| !CHANGE_KEYS.contains(&k.as_str())) {
            return Err(format!("a change has no \"{other}\". {CHANGE_HELP}"));
        }
        let text = |key: &str| -> std::result::Result<Option<String>, String> {
            match map.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(v) => match scalar_string(v) {
                    Some(s) if s.trim().is_empty() => Ok(None),
                    Some(s) => Ok(Some(s.trim().to_owned())),
                    None => Err(format!("{key} takes text, not {} ({v})", value_kind(v))),
                },
            }
        };
        let state = text("state")?.ok_or_else(|| format!("a change needs a state. {CHANGE_HELP}"))?;
        let key = state.to_lowercase().replace([' ', '-'], "_");
        let state = KnowledgeState::ALL.into_iter().find(|s| s.key() == key).ok_or_else(|| {
            format!("there's no state \"{state}\"; the states are {}", state_list())
        })?;
        let anchors: Vec<&str> = ["from", "at_scene", "at_event"].into_iter().filter(|k| text(k).ok().flatten().is_some()).collect();
        let anchor = match anchors.as_slice() {
            [one] => *one,
            [] => return Err(format!("a change needs one of from = \"start\", at_scene or at_event. {CHANGE_HELP}")),
            _ => return Err(format!("a change takes only one of {}", anchors.join(", "))),
        };
        let value = text(anchor)?.expect("checked");
        let anchor = match anchor {
            "from" if value == "start" => records::Anchor::Start,
            "from" => return Err(format!("from takes only \"start\", not \"{value}\"; use at_scene or at_event")),
            "at_scene" => {
                let id = Slug::new(&value).ok().filter(|id| self.scene(id).is_some());
                records::Anchor::Scene(id.ok_or_else(|| {
                    format!("at_scene: there's no scene {value} (list_structure shows the scene ids)")
                })?)
            }
            _ => {
                let id = Slug::new(&value).ok().filter(|id| self.record::<Event>(id).is_some());
                records::Anchor::Event(id.ok_or_else(|| {
                    format!("at_event: there's no event {value} (get_timeline shows the events)")
                })?)
            }
        };
        let mut change = Change::new(state, anchor);
        change.belief = text("belief")?;
        change.source = text("source")?;
        change.note = text("note")?;
        Ok(change)
    }
}

/// What a reference must point to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ref {
    Entity,
    Scene,
    Event,
    Thread,
}

impl Ref {
    fn name(self) -> &'static str {
        match self {
            Self::Entity => "entity",
            Self::Scene => "scene",
            Self::Event => "event",
            Self::Thread => "thread",
        }
    }

    fn a_name(self) -> &'static str {
        match self {
            Self::Entity => "an entity",
            Self::Event => "an event",
            Self::Scene => "a scene",
            Self::Thread => "a thread",
        }
    }

    fn example(self) -> &'static str {
        match self {
            Self::Entity => "mara-voss",
            Self::Scene => "dockside",
            Self::Event => "the-wedding",
            Self::Thread => "the-inheritance",
        }
    }

    fn where_listed(self) -> &'static str {
        match self {
            Self::Entity => "list_entities shows them",
            Self::Scene => "list_structure shows the scene ids",
            Self::Event => "get_timeline shows them",
            Self::Thread => "get_threads shows them",
        }
    }
}

const TIME_KEYS: &[&str] = &["at", "from", "to", "after", "before", "calendar", "label"];

const TIME_HELP: &str = "A time is {\"at\": \"1182-03-14\"} (a year \"1182\", a month \"1182-03\", a day, or \
     \"1182-03-14T18:00\"), or {\"from\": \"1182-03\", \"to\": \"1182-05\"}, or {\"after\": {\"event\": \"<id>\", \
     \"offset\": \"2d\"}} (or before, and scene instead of event; offsets in w, d, h, m, s); add \"calendar\" for a \
     calendar other than the default and \"label\" for words to show instead";

const CHANGE_KEYS: &[&str] = &["state", "from", "at_scene", "at_event", "belief", "source", "note"];

const CHANGE_HELP: &str = "A change is {\"state\": \"knows\", \"at_scene\": \"<scene id>\"}: a state, and one of \
     from = \"start\", at_scene or at_event; optionally belief (what they believe instead, or suspect), source (who \
     or what they learned it from) and note";

const STATES_HELP: &str = "states maps each character's id (or \"@reader\") to their complete list of changes, e.g. \
     {\"mara-voss\": [{\"state\": \"unaware\", \"from\": \"start\"}, {\"state\": \"knows\", \"at_scene\": \
     \"the-letter\"}]}; null removes a character";

fn state_list() -> String {
    KnowledgeState::ALL.map(KnowledgeState::key).join(", ")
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

/// Text for `key`: `None` for `null` or blank; `required` refuses those.
fn text_value(key: &str, value: &Value, required: bool) -> Result<Option<String>, FieldError> {
    let text = match value {
        Value::Null => None,
        other => Some(
            scalar_string(other)
                .ok_or_else(|| FieldError::Invalid(format!("{key} takes text, not {} ({value})", value_kind(value))))?,
        ),
    };
    let text = text.map(|t| t.trim().to_owned()).filter(|t| !t.is_empty());
    if required && text.is_none() {
        return Err(FieldError::Invalid(format!("{key} can't be blank or removed")));
    }
    Ok(text)
}

/// A long text (a summary): kept as given but for blank lines around it.
fn long_text(key: &str, value: &Value) -> Result<String, FieldError> {
    match value {
        Value::Null => Ok(String::new()),
        Value::String(s) => Ok(s.trim_matches(['\n', '\r']).trim_end().to_owned()),
        other => Err(FieldError::Invalid(format!("{key} takes text, not {} ({other})", value_kind(other)))),
    }
}

/// How an agent's fields merge into each kind of record.
trait AgentRecord: Stored {
    /// The keys, with what they take, for messages.
    const KEYS: &'static str;

    /// Merge one key's value into the record; [`FieldError::Unknown`] for
    /// a key the kind doesn't have.
    fn merge(project: &Project, record: &mut Self, key: &str, value: &Value) -> Result<(), FieldError>;
}

impl AgentRecord for Event {
    const KEYS: &'static str = "title (text), time (a time, see below), summary (text), participants (list of \
         entity ids), location (an entity id), threads (list of thread ids), depicted_in (list of scene ids), \
         leads_to (list of event ids)";

    fn merge(project: &Project, event: &mut Self, key: &str, value: &Value) -> Result<(), FieldError> {
        let own = event.id.clone();
        let list = |to: Ref| match value {
            Value::Null => Ok(Vec::new()),
            _ => project.ref_list(key, value, to, Some(&own)),
        };
        match key {
            "title" => event.title = text_value(key, value, true)?.expect("required"),
            "time" => event.time = project.check_time(value, &own)?,
            "summary" => event.summary = long_text(key, value)?,
            "participants" => event.participants = list(Ref::Entity)?,
            "location" => {
                event.location = match value {
                    Value::Null => None,
                    _ => Some(project.ref_one(key, value, Ref::Entity, None)?),
                }
            }
            "threads" => event.threads = list(Ref::Thread)?,
            "depicted_in" => event.depicted_in = list(Ref::Scene)?,
            "leads_to" => event.leads_to = list(Ref::Event)?,
            _ => return Err(FieldError::Unknown),
        }
        Ok(())
    }
}

impl AgentRecord for Fact {
    const KEYS: &'static str = "statement (text), truth (true or false), states (each character's id, or \
         \"@reader\", mapped to their complete list of changes)";

    fn merge(project: &Project, fact: &mut Self, key: &str, value: &Value) -> Result<(), FieldError> {
        match key {
            "statement" => fact.statement = text_value(key, value, true)?.expect("required"),
            "truth" => {
                fact.truth = match value {
                    Value::Null => true,
                    Value::Bool(b) => *b,
                    Value::String(s) if s.trim().eq_ignore_ascii_case("true") => true,
                    Value::String(s) if s.trim().eq_ignore_ascii_case("false") => false,
                    other => {
                        return Err(FieldError::Invalid(format!(
                            "truth takes true or false, not {} ({other})",
                            value_kind(other)
                        )));
                    }
                }
            }
            "states" => project.merge_states(fact, value)?,
            _ => return Err(FieldError::Unknown),
        }
        Ok(())
    }
}

impl AgentRecord for Thread {
    const KEYS: &'static str = "title (text), kind (main, subplot or arc), color (thread-1 … thread-8), summary \
         (text), events (list of event ids, in the thread's order)";

    fn merge(project: &Project, thread: &mut Self, key: &str, value: &Value) -> Result<(), FieldError> {
        match key {
            "title" => thread.title = text_value(key, value, true)?.expect("required"),
            "kind" => {
                thread.kind = match text_value(key, value, false)? {
                    None => ThreadKind::default(),
                    Some(text) => {
                        let lower = text.to_lowercase();
                        ThreadKind::ALL.into_iter().find(|k| k.key() == lower).ok_or_else(|| {
                            FieldError::Invalid(format!("kind can't be \"{text}\"; the kinds are main, subplot and arc"))
                        })?
                    }
                }
            }
            "color" => {
                thread.color = match text_value(key, value, false)? {
                    None => None,
                    Some(text) => {
                        let lower = text.to_lowercase();
                        let color = THREAD_COLORS.iter().find(|c| **c == lower).ok_or_else(|| {
                            FieldError::Invalid(format!(
                                "color can't be \"{text}\"; the colors are {}",
                                THREAD_COLORS.join(", ")
                            ))
                        })?;
                        Some((*color).to_owned())
                    }
                }
            }
            "summary" => thread.summary = long_text(key, value)?,
            "events" => {
                thread.events = match value {
                    Value::Null => Vec::new(),
                    _ => project.ref_list(key, value, Ref::Event, None)?,
                }
            }
            _ => return Err(FieldError::Unknown),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
