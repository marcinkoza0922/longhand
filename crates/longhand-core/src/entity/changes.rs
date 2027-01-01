//! Time-spanned field values (`FieldChange`) and structured character name
//! helpers (`first_name`, `last_name`) for Codex entries and typed notes.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{EntityMeta, EntityType, FieldKind};
use crate::story::Calendars;
use crate::story::time::Span;
use crate::{Project, Slug};

/// Standard field key for a character's given name.
pub const FIRST_NAME_KEY: &str = "first_name";
/// Standard field key for a character's family name.
pub const LAST_NAME_KEY: &str = "last_name";
/// Virtual field key representing the entry's top-level `name`.
pub const NAME_KEY: &str = "name";
/// Reserved frontmatter key storing time-spanned changes.
pub const CHANGES_KEY: &str = "changes";

/// When a timed field value starts or stops applying.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChangeAnchor {
    /// A calendar date (`Y`, `Y-MM`, `Y-MM-DD`, etc.) with optional calendar ID.
    Date {
        at: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        calendar: Option<Slug>,
    },
    /// A story event ID.
    Event { event: Slug },
    /// The prose file ID, stored as `scene` even when the section ID differs.
    Scene { scene: Slug },
}

impl ChangeAnchor {
    pub fn date(at: impl Into<String>, calendar: Option<Slug>) -> Self {
        Self::Date { at: at.into(), calendar }
    }

    pub fn event(event: Slug) -> Self {
        Self::Event { event }
    }

    pub fn document(document_id: Slug) -> Self {
        Self::Scene { scene: document_id }
    }

    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::Date { .. } => "Date",
            Self::Event { .. } => "Event",
            Self::Scene { .. } => "Scene",
        }
    }

    /// Resolve a `Date` anchor to its tick span, or `None` for non-date anchors.
    pub fn date_span(&self, calendars: &Calendars) -> Option<Result<Span, String>> {
        match self {
            Self::Date { at, calendar } => Some(calendars.span(at, calendar.as_ref())),
            Self::Event { .. } | Self::Scene { .. } => None,
        }
    }

    /// Human-readable label for this anchor using the project's calendars,
    /// events and documents.
    pub fn display(&self, project: &Project) -> String {
        match self {
            Self::Date { at, calendar } => match project.calendars().span(at, calendar.as_ref()) {
                Ok(span) => project.calendars().format(&span, calendar.as_ref()),
                Err(_) => match calendar {
                    Some(cal) => format!("{at} ({cal})"),
                    None => at.clone(),
                },
            },
            Self::Event { event } => project
                .record::<crate::story::Event>(event)
                .map_or_else(|| format!("{event} (missing event)"), |e| e.title.clone()),
            Self::Scene { scene } => project
                .document(scene)
                .map_or_else(|| format!("{scene} (missing scene)"), |s| s.meta().title.clone()),
        }
    }

    /// Compact label when a full `Project` isn't available.
    pub fn display_short(&self) -> String {
        match self {
            Self::Date { at, calendar: Some(cal) } => format!("{at} ({cal})"),
            Self::Date { at, calendar: None } => at.clone(),
            Self::Event { event } => format!("event: {event}"),
            Self::Scene { scene } => format!("scene: {scene}"),
        }
    }
}

/// A timed override for one field (or `name`) on a Codex entry or typed note.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldChange {
    /// Field key (any type field, `aliases`, or `name`).
    pub field: String,
    /// When this value takes effect (inclusive).
    pub from: ChangeAnchor,
    /// Optional exclusive end anchor; after it, the override no longer applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<ChangeAnchor>,
    /// Value during this span (`Value::Null` clears the field).
    #[serde(default)]
    pub value: Value,
    /// Optional explanation (e.g. "Married Tobin Kader").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

impl FieldChange {
    pub fn is_clear(&self) -> bool {
        self.value.is_null()
    }
}

/// Compose a full display name from optional first and last names.
pub fn compose_name(first: Option<&str>, last: Option<&str>) -> Option<String> {
    let first = first.map(str::trim).filter(|s| !s.is_empty());
    let last = last.map(str::trim).filter(|s| !s.is_empty());
    match (first, last) {
        (Some(f), Some(l)) => Some(format!("{f} {l}")),
        (Some(f), None) => Some(f.to_owned()),
        (None, Some(l)) => Some(l.to_owned()),
        (None, None) => None,
    }
}

/// Split a full person name into `(first_name, last_name)`.
///
/// Multi-word names split on the last whitespace so `"Mary Jane Watson"`
/// becomes `("Mary Jane", "Watson")` and `"Mara Voss"` becomes `("Mara", "Voss")`.
/// A single word becomes `(Some(word), None)`.
pub fn split_person_name(full: &str) -> (Option<String>, Option<String>) {
    let trimmed = full.trim();
    if trimmed.is_empty() {
        return (None, None);
    }
    match trimmed.rsplit_once(char::is_whitespace) {
        Some((first, last)) => {
            let first = first.trim();
            let last = last.trim();
            if first.is_empty() {
                (Some(last.to_owned()), None)
            } else {
                (Some(first.to_owned()), Some(last.to_owned()))
            }
        }
        None => (Some(trimmed.to_owned()), None),
    }
}

/// True if `ty` defines `first_name` or `last_name`.
pub fn type_has_name_parts(ty: &EntityType) -> bool {
    ty.fields.iter().any(|f| f.key == FIRST_NAME_KEY || f.key == LAST_NAME_KEY)
}

pub fn entity_first_name(meta: &EntityMeta) -> Option<&str> {
    meta.extra.get(FIRST_NAME_KEY).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

pub fn entity_last_name(meta: &EntityMeta) -> Option<&str> {
    meta.extra.get(LAST_NAME_KEY).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

pub fn entity_composed_name(meta: &EntityMeta) -> Option<String> {
    compose_name(entity_first_name(meta), entity_last_name(meta))
}

/// Populate `first_name` and `last_name` from `meta.name` when the type
/// defines those fields and neither has been filled in yet.
pub fn populate_name_parts(meta: &mut EntityMeta, ty: &EntityType) {
    let has_first = ty.fields.iter().any(|f| f.key == FIRST_NAME_KEY);
    let has_last = ty.fields.iter().any(|f| f.key == LAST_NAME_KEY);
    if !has_first && !has_last {
        return;
    }
    if entity_first_name(meta).is_some() || entity_last_name(meta).is_some() {
        return;
    }
    let (first, last) = split_person_name(&meta.name);
    if has_first && let Some(first) = first {
        meta.set_field(FIRST_NAME_KEY, Some(Value::String(first)));
    }
    if has_last && let Some(last) = last {
        meta.set_field(LAST_NAME_KEY, Some(Value::String(last)));
    }
}

/// Keep `meta.name` synced with `first_name` + `last_name` unless the writer
/// has manually customized `meta.name` to something different from
/// `previous_composed`.
pub fn sync_name_from_parts(meta: &mut EntityMeta, previous_composed: Option<&str>) {
    let current_name = meta.name.trim();
    let should_sync = current_name.is_empty() || previous_composed.is_some_and(|prev| current_name == prev);
    if should_sync && let Some(composed) = entity_composed_name(meta) {
        meta.name = composed;
    }
}

/// Keep `first_name` and `last_name` synced when the writer edits `meta.name`
/// directly, provided the previous `name` matched the composed parts.
pub fn sync_parts_from_name(meta: &mut EntityMeta, ty: Option<&EntityType>, previous_name: &str) {
    let has_first = ty.is_some_and(|t| t.fields.iter().any(|f| f.key == FIRST_NAME_KEY))
        || entity_first_name(meta).is_some();
    let has_last = ty.is_some_and(|t| t.fields.iter().any(|f| f.key == LAST_NAME_KEY))
        || entity_last_name(meta).is_some();
    if !has_first && !has_last {
        return;
    }
    let prev_composed = entity_composed_name(meta);
    let was_synced = prev_composed.as_deref().is_some_and(|c| c == previous_name.trim());
    if !was_synced {
        return;
    }
    let (first, last) = split_person_name(&meta.name);
    if has_first {
        meta.set_field(FIRST_NAME_KEY, first.map(Value::String));
    }
    if has_last {
        meta.set_field(LAST_NAME_KEY, last.map(Value::String));
    }
}

/// Structured name parts collected across base fields and timed `changes`,
/// used to build field-attributed entity links.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkNameParts {
    pub first_names: Vec<String>,
    pub last_names: Vec<String>,
    pub aliases: Vec<String>,
    pub extra_names: Vec<String>,
}

/// Collect structured name parts (first names, last names, aliases, and extra
/// full names from timed `changes`) for building field-level entity links.
pub fn link_name_parts(meta: &EntityMeta) -> LinkNameParts {
    let mut out = LinkNameParts::default();
    let push_unique = |list: &mut Vec<String>, raw: &str| {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && !list.iter().any(|s| s == trimmed) {
            list.push(trimmed.to_owned());
        }
    };
    if let Some(first) = entity_first_name(meta) {
        push_unique(&mut out.first_names, first);
    }
    if let Some(last) = entity_last_name(meta) {
        push_unique(&mut out.last_names, last);
    }
    for alias in &meta.aliases {
        push_unique(&mut out.aliases, alias);
    }
    for change in &meta.changes {
        match change.field.as_str() {
            NAME_KEY => {
                if let Some(s) = change.value.as_str() {
                    push_unique(&mut out.extra_names, s);
                }
            }
            super::ALIASES_KEY => match &change.value {
                Value::Array(items) => {
                    for item in items {
                        if let Some(s) = item.as_str() {
                            push_unique(&mut out.aliases, s);
                        }
                    }
                }
                Value::String(s) => push_unique(&mut out.aliases, s),
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => {}
            },
            FIRST_NAME_KEY => {
                if let Some(s) = change.value.as_str() {
                    push_unique(&mut out.first_names, s);
                }
            }
            LAST_NAME_KEY => {
                if let Some(s) = change.value.as_str() {
                    push_unique(&mut out.last_names, s);
                }
            }
            _ => {}
        }
    }
    out
}

/// Every name and alias this entity can be linked by across all story times:
/// its base `name` and `aliases`, timed `name` and `aliases` values, and all
/// full names composed from base and timed `first_name` / `last_name` pairs.
pub fn link_names(meta: &EntityMeta) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    let mut push = |raw: &str| {
        let trimmed = raw.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_owned()) {
            out.push(trimmed.to_owned());
        }
    };

    push(&meta.name);
    for alias in &meta.aliases {
        push(alias);
    }

    let mut firsts: Vec<Option<String>> = vec![entity_first_name(meta).map(str::to_owned)];
    let mut lasts: Vec<Option<String>> = vec![entity_last_name(meta).map(str::to_owned)];

    for change in &meta.changes {
        match change.field.as_str() {
            NAME_KEY => {
                if let Some(s) = change.value.as_str() {
                    push(s);
                }
            }
            super::ALIASES_KEY => match &change.value {
                Value::Array(items) => {
                    for item in items {
                        if let Some(s) = item.as_str() {
                            push(s);
                        }
                    }
                }
                Value::String(s) => push(s),
                Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => {}
            },
            FIRST_NAME_KEY => {
                let next = change.value.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
                if !firsts.contains(&next) {
                    firsts.push(next);
                }
            }
            LAST_NAME_KEY => {
                let next = change.value.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
                if !lasts.contains(&next) {
                    lasts.push(next);
                }
            }
            _ => {}
        }
    }

    if firsts.len() > 1 || lasts.len() > 1 {
        for first in &firsts {
            for last in &lasts {
                if let Some(composed) = compose_name(first.as_deref(), last.as_deref()) {
                    push(&composed);
                }
            }
        }
    }

    out
}

/// Entity IDs referenced inside timed `changes` on `ref` fields.
pub fn change_refs<'a>(meta: &'a EntityMeta, ty: &'a EntityType) -> Vec<(&'a str, Slug)> {
    let mut out = Vec::new();
    for change in &meta.changes {
        let Some(field) = ty.fields.iter().find(|f| f.key == change.field && f.kind == FieldKind::Ref) else {
            continue;
        };
        let ids: Vec<&Value> = match &change.value {
            Value::Array(items) => items.iter().collect(),
            other @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_)) => {
                vec![other]
            }
        };
        for id in ids {
            if let Some(slug) = id.as_str().and_then(|s| Slug::new(s).ok()) {
                out.push((field.key.as_str(), slug));
            }
        }
    }
    out
}

/// True if `change` is on a field that affects the entity's names (`name`,
/// `first_name`, `last_name`, or `aliases`).
pub fn is_name_field(field: &str) -> bool {
    matches!(field, NAME_KEY | FIRST_NAME_KEY | LAST_NAME_KEY | super::ALIASES_KEY)
}

/// Retarget a single `ChangeAnchor` when a calendar, event or document ID changes.
pub fn retarget_anchor(
    anchor: &mut ChangeAnchor,
    old_calendar: Option<&Slug>,
    old_event: Option<&Slug>,
    old_scene: Option<&Slug>,
    new_id: &Slug,
) -> bool {
    match anchor {
        ChangeAnchor::Date { calendar: Some(cal), .. } if old_calendar == Some(cal) => {
            *cal = new_id.clone();
            true
        }
        ChangeAnchor::Event { event } if old_event == Some(event) => {
            *event = new_id.clone();
            true
        }
        ChangeAnchor::Scene { scene } if old_scene == Some(scene) => {
            *scene = new_id.clone();
            true
        }
        ChangeAnchor::Date { .. } | ChangeAnchor::Event { .. } | ChangeAnchor::Scene { .. } => false,
    }
}

/// Retarget all `FieldChange` anchors and field values when an ID changes.
/// Returns the field keys touched (or `"changes"` for anchor updates).
pub fn retarget_changes(
    changes: &mut [FieldChange],
    ty: Option<&EntityType>,
    old_calendar: Option<&Slug>,
    old_event: Option<&Slug>,
    old_scene: Option<&Slug>,
    value_kind: Option<(FieldKind, &Slug)>,
    new_id: &Slug,
) -> Vec<String> {
    let mut touched = Vec::new();
    for change in changes {
        let mut hit_anchor = retarget_anchor(&mut change.from, old_calendar, old_event, old_scene, new_id);
        if let Some(until) = &mut change.until {
            hit_anchor |= retarget_anchor(until, old_calendar, old_event, old_scene, new_id);
        }
        if hit_anchor && !touched.iter().any(|k| k == CHANGES_KEY) {
            touched.push(CHANGES_KEY.to_owned());
        }
        let Some(field) = ty.and_then(|t| t.fields.iter().find(|f| f.key == change.field)) else {
            continue;
        };
        if let Some(old_cal) = old_calendar
            && field.kind == FieldKind::Date
            && let Value::Object(map) = &mut change.value
            && let Some(cal) = map.get_mut("calendar")
            && cal.as_str() == Some(old_cal.as_str())
        {
            *cal = Value::String(new_id.to_string());
            if !touched.contains(&change.field) {
                touched.push(change.field.clone());
            }
        }
        if let Some((kind, old_id)) = value_kind
            && field.kind == kind
            && value_mentions_id(&change.value, old_id)
        {
            change.value = retarget_json_id(change.value.take(), old_id, new_id);
            if !touched.contains(&change.field) {
                touched.push(change.field.clone());
            }
        }
    }
    touched
}

/// True if a scalar string or array of strings contains `id`.
pub fn value_mentions_id(value: &Value, id: &Slug) -> bool {
    value.as_str() == Some(id.as_str())
        || value.as_array().is_some_and(|items| items.iter().any(|v| v.as_str() == Some(id.as_str())))
}

/// Replace `old` with `new` in a scalar string or array of strings.
pub fn retarget_json_id(value: Value, old: &Slug, new: &Slug) -> Value {
    match value {
        Value::String(s) if s == old.as_str() => Value::String(new.to_string()),
        Value::Array(items) => Value::Array(items.into_iter().map(|v| retarget_json_id(v, old, new)).collect()),
        other @ (Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_)) => other,
    }
}
