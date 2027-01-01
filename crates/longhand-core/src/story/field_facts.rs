//! Field-backed facts link a [`super::Fact`] to a canonical Codex field value (or
//! time-spanned change) so any canonical Codex attribute can be tracked in the
//! knowledge base without duplicating data.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::structured::SpanAnchor;
use crate::entity::{ChangeAnchor, EntityMeta, EntityType, FieldDef, FieldKind, NAME_KEY};
use crate::{Project, Slug};

/// Links a [`super::records::Fact`] directly to a canonical field value (or
/// time-spanned change) on a Codex entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldFactSource {
    /// Codex entry ID owning the field.
    pub entity: Slug,
    /// Field key (`"name"`, `"aliases"`, `"born"`, or any canonical type field).
    pub key: String,
    /// `from` anchor of a specific time-spanned [`crate::entity::FieldChange`];
    /// `None` refers to the entry's base value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_from: Option<SpanAnchor>,
    /// When `false` (default), `Fact::statement` stays synced with the field's
    /// live display value.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub custom_statement: bool,
}

impl FieldFactSource {
    pub fn base(entity: Slug, key: impl Into<String>) -> Self {
        Self { entity, key: key.into(), change_from: None, custom_statement: false }
    }

    pub fn change(entity: Slug, key: impl Into<String>, from: SpanAnchor) -> Self {
        Self { entity, key: key.into(), change_from: Some(from), custom_statement: false }
    }

    pub fn matches(&self, entity: &Slug, key: &str, change_from: Option<&SpanAnchor>) -> bool {
        &self.entity == entity && self.key == key && self.change_from.as_ref() == change_from
    }
}

/// A populated canonical field value (or timed change) on a Codex entry that
/// can be lazily promoted into a tracked [`super::records::Fact`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldFactCandidate {
    pub entity: Slug,
    pub entity_name: String,
    pub key: String,
    pub label: String,
    pub change_from: Option<SpanAnchor>,
    pub value_display: String,
    pub statement: String,
    /// Existing tracked [`super::records::Fact`] ID if already tracked.
    pub fact_id: Option<Slug>,
}

/// Convert an entity field [`ChangeAnchor`] into a fact [`SpanAnchor`].
pub fn change_anchor_to_span(anchor: &ChangeAnchor) -> SpanAnchor {
    match anchor {
        ChangeAnchor::Date { at, calendar } => SpanAnchor::Date { at: at.clone(), calendar: calendar.clone() },
        ChangeAnchor::Event { event } => SpanAnchor::Event(event.clone()),
        ChangeAnchor::Scene { scene } => SpanAnchor::Scene(scene.clone()),
    }
}

/// Whether `def` represents canonical in-world information that can be tracked
/// as a fact (as opposed to authorial metadata or projection fields).
pub fn is_canonical_field(def: &FieldDef) -> bool {
    !def.metadata
        && !matches!(
            def.kind,
            FieldKind::Facts | FieldKind::Knowledge | FieldKind::AppearanceTable | FieldKind::Lexicon | FieldKind::Travel
        )
}

/// Format a field value as readable text for a fact statement, resolving
/// entity/scene/section/date references against `project`.
pub fn display_field_value(project: &Project, def: Option<&FieldDef>, key: &str, value: &Value) -> Option<String> {
    match value {
        Value::Null => return None,
        Value::String(s) if s.trim().is_empty() => return None,
        Value::Array(items) if items.is_empty() => return None,
        Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => {}
    }
    if let Some(def) = def {
        let field = def.field("codex");
        let text = field.display(project, value);
        let trimmed = text.trim();
        return (!trimmed.is_empty()).then(|| trimmed.to_owned());
    }
    if key == "aliases"
        && let Some(items) = value.as_array()
    {
        let joined: Vec<&str> = items.iter().filter_map(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).collect();
        return (!joined.is_empty()).then(|| joined.join(", "));
    }
    match value {
        Value::String(s) => Some(s.trim().to_owned()),
        Value::Bool(b) => Some(if *b { "yes" } else { "no" }.to_owned()),
        Value::Number(n) => Some(n.to_string()),
        Value::Array(items) => {
            let parts: Vec<String> = items
                .iter()
                .filter_map(|v| display_field_value(project, None, key, v))
                .collect();
            (!parts.is_empty()).then(|| parts.join(", "))
        }
        Value::Object(map) => {
            if let Some(at) = map.get("at").and_then(Value::as_str) {
                let cal = map.get("calendar").and_then(Value::as_str).and_then(|s| Slug::new(s).ok());
                let formatted = project
                    .calendars()
                    .span(at, cal.as_ref())
                    .map_or_else(|_| at.to_owned(), |span| project.calendars().format(&span, cal.as_ref()));
                Some(formatted)
            } else if let Some(raw) = map.get("raw").and_then(Value::as_str) {
                Some(raw.trim().to_owned())
            } else {
                Some(value.to_string())
            }
        }
        Value::Null => None,
    }
}

/// Render a natural third-person canonical statement for a Codex field value.
pub fn render_field_statement(
    entity_name: &str,
    key: &str,
    label: &str,
    value_display: Option<&str>,
) -> String {
    render_entity_field_statement(false, entity_name, key, label, value_display)
}

/// Render a natural third-person canonical statement for a Codex field value,
/// formatting Event entries as occurrences when `is_event` is true.
pub fn render_entity_field_statement(
    is_event: bool,
    entity_name: &str,
    key: &str,
    label: &str,
    value_display: Option<&str>,
) -> String {
    if is_event && key == NAME_KEY {
        let val = value_display.map(str::trim).filter(|v| !v.is_empty()).unwrap_or(entity_name);
        let mut sentence = format!("{val} occurred");
        if !sentence.ends_with(['.', '!', '?']) {
            sentence.push('.');
        }
        return sentence;
    }
    let label_lower = label.to_lowercase();
    let Some(val) = value_display.map(str::trim).filter(|v| !v.is_empty()) else {
        return format!("{entity_name} has no {label_lower}.");
    };
    let mut sentence = match key {
        NAME_KEY => format!("{entity_name}'s name is {val}"),
        "aliases" => format!("{entity_name} is also known as {val}"),
        "within" => format!("{entity_name} is located in {val}"),
        "born" => {
            if val.chars().all(|c| c.is_ascii_digit() || c == '-') {
                format!("{entity_name} was born in {val}")
            } else {
                format!("{entity_name} was born on {val}")
            }
        }
        _ => format!("{entity_name}'s {label_lower} is {val}"),
    };
    if !sentence.ends_with(['.', '!', '?']) {
        sentence.push('.');
    }
    sentence
}

/// Extract referenced Codex entity IDs from a `FieldKind::Ref` value so
/// multi-entity field facts surface on referenced targets too.
pub fn referenced_entities(def: Option<&FieldDef>, value: &Value) -> Vec<Slug> {
    let Some(def) = def else { return Vec::new() };
    if def.kind != FieldKind::Ref {
        return Vec::new();
    }
    let mut out = Vec::new();
    match value {
        Value::String(s) => {
            if let Ok(id) = Slug::new(s) {
                out.push(id);
            }
        }
        Value::Array(items) => {
            for item in items {
                if let Some(s) = item.as_str()
                    && let Ok(id) = Slug::new(s)
                    && !out.contains(&id)
                {
                    out.push(id);
                }
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Object(_) => {}
    }
    out
}

/// Look up the live value and optional end anchor for `(meta, ty, key, change_from)`.
pub fn field_value_for(
    meta: &EntityMeta,
    _ty: Option<&EntityType>,
    key: &str,
    change_from: Option<&SpanAnchor>,
) -> Option<(Value, Option<SpanAnchor>)> {
    if let Some(from) = change_from {
        let change = meta
            .changes
            .iter()
            .find(|c| c.field == key && &change_anchor_to_span(&c.from) == from)?;
        let until = change.until.as_ref().map(change_anchor_to_span);
        return Some((change.value.clone(), until));
    }
    let val = match key {
        NAME_KEY => Value::String(meta.name.clone()),
        "aliases" => Value::Array(meta.aliases.iter().cloned().map(Value::String).collect()),
        other => meta.extra.get(other)?.clone(),
    };
    Some((val, None))
}
