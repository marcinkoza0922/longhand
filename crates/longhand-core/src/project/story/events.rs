//! Events as first-class Codex entries: projecting `event` Codex sheets
//! (`codex/events/<id>.md` and event subtypes) into [`super::StoryStore::events`] and
//! writing [`Event`] edits back into entity frontmatter.

use serde_json::Value;

use crate::entity::{EntityFile, EntityMeta, FieldKind};
use crate::story::records::Event;
use crate::story::time::TimeSpec;
use crate::{Project, Slug};

/// The built-in Codex type ID for events.
pub const EVENT_TYPE: &str = "event";

/// Extract a typed [`Event`] projection from a Codex entity sheet.
pub fn event_from_entity(entity: &EntityFile) -> Event {
    let meta = entity.meta();
    let time = meta.extra.get("time").and_then(|v| serde_json::from_value::<TimeSpec>(v.clone()).ok());
    let summary = meta.extra.get("summary").and_then(Value::as_str).unwrap_or_default().to_owned();
    let participants = slugs_from_value(meta.extra.get("participants"));
    let location = meta.extra.get("location").and_then(Value::as_str).and_then(|s| Slug::new(s).ok());
    let threads = slugs_from_value(meta.extra.get("threads"));
    let depicted_in = slugs_from_value(meta.extra.get("depicted_in"));
    let leads_to = slugs_from_value(meta.extra.get("leads_to"));
    let mut extra = toml::Table::new();
    for (k, v) in &meta.extra {
        if matches!(k.as_str(), "time" | "summary" | "participants" | "location" | "threads" | "depicted_in" | "leads_to")
        {
            continue;
        }
        if let Ok(tv) = toml::Value::try_from(v.clone()) {
            extra.insert(k.clone(), tv);
        }
    }
    Event {
        id: meta.id.clone(),
        title: meta.name.clone(),
        time,
        summary,
        participants,
        location,
        threads,
        depicted_in,
        leads_to,
        provenance: meta.provenance,
        source_hashes: meta.source_hashes.clone(),
        extra,
    }
}

/// Write an [`Event`]'s structured fields onto an [`EntityMeta`] (preserving
/// aliases, changes, and any custom fields the writer added).
pub fn apply_event_to_meta(event: &Event, meta: &mut EntityMeta) {
    meta.id = event.id.clone();
    meta.name = event.title.clone();
    meta.provenance = event.provenance;
    meta.source_hashes = event.source_hashes.clone();

    set_or_remove(meta, "time", event.time.as_ref().and_then(|t| serde_json::to_value(t).ok()));
    set_or_remove(meta, "summary", (!event.summary.is_empty()).then(|| Value::String(event.summary.clone())));
    set_or_remove(meta, "participants", slugs_to_value(&event.participants));
    set_or_remove(meta, "location", event.location.as_ref().map(|id| Value::String(id.to_string())));
    set_or_remove(meta, "threads", slugs_to_value(&event.threads));
    set_or_remove(meta, "depicted_in", slugs_to_value(&event.depicted_in));
    set_or_remove(meta, "leads_to", slugs_to_value(&event.leads_to));

    for (k, v) in &event.extra {
        if let Ok(json) = serde_json::to_value(v) {
            meta.extra.insert(k.clone(), json);
        }
    }
}

fn set_or_remove(meta: &mut EntityMeta, key: &str, value: Option<Value>) {
    match value {
        Some(v) => {
            meta.extra.insert(key.to_owned(), v);
        }
        None => {
            meta.extra.remove(key);
        }
    }
}

fn slugs_from_value(value: Option<&Value>) -> Vec<Slug> {
    match value {
        Some(Value::Array(items)) => {
            items.iter().filter_map(Value::as_str).filter_map(|s| Slug::new(s).ok()).collect()
        }
        Some(Value::String(s)) => Slug::new(s).into_iter().collect(),
        _ => Vec::new(),
    }
}

fn slugs_to_value(slugs: &[Slug]) -> Option<Value> {
    (!slugs.is_empty()).then(|| Value::Array(slugs.iter().map(|s| Value::String(s.to_string())).collect()))
}

impl Project {
    /// Whether `kind` is the `event` Codex type, a subtype of `event`, or a
    /// Codex type with a `FieldKind::Time` field named `"time"`.
    pub fn is_event_type(&self, kind: &Slug) -> bool {
        if kind.as_str() == EVENT_TYPE {
            return true;
        }
        if let Ok(event_slug) = Slug::new(EVENT_TYPE)
            && self.entity_type_is_or_subtype_of(kind, &event_slug)
        {
            return true;
        }
        self.resolved_entity_type(kind)
            .is_some_and(|ty| ty.fields.iter().any(|f| f.key == "time" && f.kind == FieldKind::Time))
    }

    /// Whether `entity` is an Event Codex entry (projected into the timeline).
    pub fn is_event_entity(&self, entity: &EntityFile) -> bool {
        self.is_event_type(&entity.meta().kind)
    }

    /// Rebuild `self.story.events` from all Event Codex entities in `self.entities`.
    pub(crate) fn rebuild_events(&mut self) {
        self.story.events.clear();
        let event_types: std::collections::HashSet<&Slug> = self
            .entity_types
            .iter()
            .filter(|(id, _)| self.is_event_type(id))
            .map(|(id, _)| id)
            .collect();
        for (id, entity) in &self.entities {
            if event_types.contains(&entity.meta().kind) {
                self.story.events.insert(id.clone(), event_from_entity(entity));
            }
        }
    }

    /// The Codex type ID to use when creating a new event via `create_record::<Event>`.
    pub(crate) fn event_type_id(&self) -> Slug {
        let default = Slug::new(EVENT_TYPE).expect("valid slug");
        if self.entity_type(&default).is_some() {
            return default;
        }
        self.entity_types
            .iter()
            .find(|(id, _)| self.is_event_type(id))
            .map(|(id, _)| id.clone())
            .unwrap_or(default)
    }
}
