//! Checking the values an agent gives for story records: references to
//! entities, documents, events and threads, times, and knowledge states, with
//! the help texts their messages carry.

use serde_json::Value;

use crate::agent::FieldError;
use crate::agent::fields::{scalar_string, value_kind};
use crate::story::records::{self, Change, CharacterStates, Event, Fact, KnowledgeState, READER, Thread};
use crate::story::structured::{FactObject, FactSpan, FactStructure, SpanAnchor};
use crate::story::time::{TimeRef, TimeSpec};
use crate::{Project, Slug};

impl Project {
    /// Ids of existing things of one kind: a list, deduplicated. `own`: the
    /// event being written, which can't refer to itself.
    pub(super) fn ref_list(&self, key: &str, value: &Value, to: Ref, own: Option<&Slug>) -> Result<Vec<Slug>, FieldError> {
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
    pub(super) fn ref_one(&self, key: &str, value: &Value, to: Ref, own: Option<&Slug>) -> Result<Slug, FieldError> {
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

    /// Check a structured fact's `structure` object (or `null` to clear).
    pub(super) fn check_structure(&self, value: &Value) -> Result<Option<FactStructure>, FieldError> {
        if value.is_null() {
            return Ok(None);
        }
        let Value::Object(map) = value else {
            return Err(FieldError::Invalid(format!(
                "structure takes an object with predicate, subject, and object_entity or object_text, not {}",
                value_kind(value)
            )));
        };
        let pred_str = map
            .get("predicate")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| FieldError::Invalid("structure.predicate is required (e.g. \"friends-with\", \"likes\")".into()))?;
        let predicate = Slug::new(pred_str).map_err(|_| {
            FieldError::Invalid(format!("structure.predicate: \"{pred_str}\" isn't a valid slug"))
        })?;
        let subj_val = map
            .get("subject")
            .ok_or_else(|| FieldError::Invalid("structure.subject (an entity id) is required".into()))?;
        let subject = self.ref_one("structure.subject", subj_val, Ref::Entity, None)?;
        let object = match (map.get("object_entity"), map.get("object_text")) {
            (Some(ent), None) => FactObject::Entity(self.ref_one("structure.object_entity", ent, Ref::Entity, None)?),
            (None, Some(txt)) => {
                let s = txt
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| FieldError::Invalid("structure.object_text must be a non-empty string".into()))?;
                FactObject::Text(s.to_owned())
            }
            (Some(_), Some(_)) => {
                return Err(FieldError::Invalid(
                    "structure takes either object_entity or object_text, not both".into(),
                ));
            }
            (None, None) => {
                return Err(FieldError::Invalid("structure needs object_entity (entity id) or object_text".into()));
            }
        };
        let qualifier = map
            .get("qualifier")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let quantity = map
            .get("quantity")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        let custom_statement = map.get("custom_statement").and_then(Value::as_bool).unwrap_or(false);
        Ok(Some(FactStructure { predicate, subject, object, qualifier, quantity, custom_statement }))
    }

    /// Check a fact's optional `valid` temporal span (`from`, `until`), or `null` to clear.
    pub(super) fn check_fact_span(&self, value: &Value) -> Result<Option<FactSpan>, FieldError> {
        if value.is_null() {
            return Ok(None);
        }
        let Value::Object(map) = value else {
            return Err(FieldError::Invalid(format!(
                "valid takes an object with optional from and until anchors, not {}",
                value_kind(value)
            )));
        };
        let parse_anchor = |key: &str, v: &Value| -> Result<Option<SpanAnchor>, FieldError> {
            match v {
                Value::Null => Ok(None),
                Value::String(s) if s.trim().eq_ignore_ascii_case("start") => Ok(Some(SpanAnchor::Start)),
                Value::Object(obj) => {
                    if let Some(sc) = obj.get("scene") {
                        return Ok(Some(SpanAnchor::Scene(self.ref_one(key, sc, Ref::Scene, None)?)));
                    }
                    if let Some(ev) = obj.get("event") {
                        return Ok(Some(SpanAnchor::Event(self.ref_one(key, ev, Ref::Event, None)?)));
                    }
                    if let Some(dt) = obj.get("date").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
                        let cal = obj
                            .get("calendar")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(|s| Slug::new(s).map_err(|_| FieldError::Invalid(format!("{key}.calendar: invalid slug"))))
                            .transpose()?;
                        self.calendars()
                            .span(dt, cal.as_ref())
                            .map_err(|e| FieldError::Invalid(format!("{key}: invalid date: {e}")))?;
                        return Ok(Some(SpanAnchor::Date { at: dt.to_owned(), calendar: cal }));
                    }
                    Err(FieldError::Invalid(format!(
                        "{key} anchor must be \"start\", {{\"scene\": \"<id>\"}}, {{\"event\": \"<id>\"}} or {{\"date\": \"YYYY-MM-DD\"}}"
                    )))
                }
                Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
                    Err(FieldError::Invalid(format!("{key} anchor must be \"start\" or an object")))
                }
            }
        };
        let from = map.get("from").map(|v| parse_anchor("valid.from", v)).transpose()?.flatten();
        let until = map.get("until").map(|v| parse_anchor("valid.until", v)).transpose()?.flatten();
        let span = FactSpan { from, until };
        Ok((!span.is_empty()).then_some(span))
    }

    pub(super) fn check_field_source(
        &self,
        value: &Value,
    ) -> Result<Option<crate::story::field_facts::FieldFactSource>, FieldError> {
        let map = match value {
            Value::Null => return Ok(None),
            Value::Object(map) => map,
            other @ (Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_)) => {
                return Err(FieldError::Invalid(format!(
                    "field takes an object {{entity, key}}, not {}",
                    value_kind(other)
                )));
            }
        };
        let entity = self.ref_one(
            "field.entity",
            map.get("entity").ok_or_else(|| FieldError::Invalid("field needs an entity id".into()))?,
            Ref::Entity,
            None,
        )?;
        let key = map
            .get("key")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| FieldError::Invalid("field needs a field key".into()))?
            .to_owned();
        let change_from = if let Some(cf) = map.get("change_from") {
            let span = self.check_fact_span(&serde_json::json!({ "from": cf }))?;
            span.and_then(|s| s.from)
        } else {
            None
        };
        let custom_statement = map.get("custom_statement").and_then(Value::as_bool).unwrap_or(false);
        Ok(Some(crate::story::field_facts::FieldFactSource { entity, key, change_from, custom_statement }))
    }

    fn ref_exists(&self, to: Ref, id: &Slug) -> bool {
        match to {
            Ref::Entity => self.entity(id).is_some(),
            Ref::Scene => self.document(id).is_some(),
            Ref::Event => self.record::<Event>(id).is_some(),
            Ref::Thread => self.record::<Thread>(id).is_some(),
        }
    }

    /// A time, checked: its shape, its references and calendar, and that it
    /// resolves now.
    pub(in crate::agent) fn check_time(&self, value: &Value, own: &Slug) -> Result<Option<TimeSpec>, FieldError> {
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
            Value::Bool(_) | Value::Array(_) => return Err(wrong(format!("not {} ({value})", value_kind(value)))),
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
    pub(super) fn merge_states(&self, fact: &mut Fact, value: &Value) -> Result<(), FieldError> {
        let Value::Object(map) = value else {
            return Err(FieldError::Invalid(format!("states: not {} ({value}). {STATES_HELP}", value_kind(value))));
        };
        let mut errors = Vec::new();
        for (who, changes) in map {
            let who = who.trim();
            let known = who == READER || Slug::new(who).is_ok_and(|id| self.entity(&id).is_some());
            if !known {
                errors.push(format!(
                    "states: there's no entity {who}; a fact's states are keyed by entity ids (list_entries shows \
                     them), or \"{READER}\" for the reader"
                ));
                continue;
            }
            let list = match changes {
                Value::Null => Vec::new(),
                Value::Array(items) => items.clone(),
                other @ (Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_)) => {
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
                (Some(at), false) => {
                    if let Some(states) = fact.states.get_mut(at) {
                        states.changes = parsed;
                    }
                }
                (None, true) => {}
                (None, false) => {
                    fact.states.push(CharacterStates { who: who.to_owned(), changes: parsed, extra: toml::Table::new() });
                }
            }
        }
        if errors.is_empty() { Ok(()) } else { Err(FieldError::Invalid(errors.join("\n"))) }
    }

    fn check_change(&self, value: &Value) -> Result<Change, String> {
        let Value::Object(map) = value else {
            return Err(format!("a change is an object, not {} ({value}). {CHANGE_HELP}", value_kind(value)));
        };
        if let Some(other) = map.keys().find(|k| !CHANGE_KEYS.contains(&k.as_str())) {
            return Err(format!("a change has no \"{other}\". {CHANGE_HELP}"));
        }
        let text = |key: &str| -> Result<Option<String>, String> {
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
        let anchors: Vec<&str> = ["from", "at_scene", "at_event", "at_date"]
            .into_iter()
            .filter(|k| text(k).ok().flatten().is_some())
            .collect();
        let anchor = match anchors.as_slice() {
            [one] => *one,
            [] => return Err(format!("a change needs one of from = \"start\", at_scene, at_event or at_date. {CHANGE_HELP}")),
            _ => return Err(format!("a change takes only one of {}", anchors.join(", "))),
        };
        let value = text(anchor)?.expect("checked");
        let anchor = match anchor {
            "from" if value == "start" => records::Anchor::Start,
            "from" => return Err(format!("from takes only \"start\", not \"{value}\"; use at_scene, at_event or at_date")),
            "at_scene" => {
                let id = Slug::new(&value).ok().filter(|id| self.document(id).is_some());
                records::Anchor::Scene(id.ok_or_else(|| {
                    format!("at_scene: there's no scene {value} (list_structure shows the scene ids)")
                })?)
            }
            "at_date" => {
                let cal = match text("calendar")? {
                    Some(c) => {
                        let id = Slug::new(&c)
                            .ok()
                            .filter(|id| self.calendars().get(id).is_some())
                            .ok_or_else(|| format!("calendar: there's no calendar {c}"))?;
                        Some(id)
                    }
                    None => None,
                };
                self.calendars()
                    .span(&value, cal.as_ref())
                    .map_err(|e| format!("at_date: {e}"))?;
                records::Anchor::Date { at: value, calendar: cal }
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
pub(super) enum Ref {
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
            Self::Entity => "list_entries shows them",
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

const CHANGE_KEYS: &[&str] = &["state", "from", "at_scene", "at_event", "at_date", "calendar", "belief", "source", "note"];

const CHANGE_HELP: &str = "A change is {\"state\": \"knows\", \"at_scene\": \"<scene id>\"}: a state, and one of \
     from = \"start\", at_scene, at_event or at_date (with optional calendar); optionally belief (what they believe \
     instead, or suspect), source (who or what they learned it from) and note";

const STATES_HELP: &str = "states maps each character's id (or \"@reader\") to their complete list of changes, e.g. \
     {\"mara-voss\": [{\"state\": \"unaware\", \"from\": \"start\"}, {\"state\": \"knows\", \"at_scene\": \
     \"the-letter\"}]}; null removes a character";

fn state_list() -> String {
    KnowledgeState::ALL.map(KnowledgeState::key).join(", ")
}
