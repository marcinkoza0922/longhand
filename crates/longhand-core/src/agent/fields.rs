//! Checking an agent's field values against an entity type's template:
//! what each field kind accepts, refs to other entities, dates, and the
//! field list a message shows. The record writes (`story.rs`) share the
//! value helpers.

use serde_json::Value;

use super::FieldError;
use crate::entity::{EntityMeta, EntityType, FieldDef, FieldKind, RESERVED_KEYS};
use crate::{Project, Slug};

impl Project {
    /// The value to store for `key` (`None` removes the field), or why
    /// `value` doesn't fit the type.
    pub(crate) fn check_field(
        &self,
        ty: &EntityType,
        meta: &EntityMeta,
        key: &str,
        value: &Value,
    ) -> Result<Option<Value>, FieldError> {
        if RESERVED_KEYS.contains(&key) {
            return Err(FieldError::Invalid(match key {
                "name" => "set the name with name, not in fields".to_owned(),
                _ => format!("\"{key}\" is built in and can't be set in fields"),
            }));
        }
        let def = ty.fields.iter().find(|f| f.key == key).cloned().or_else(|| {
            (key == ALIASES).then(|| FieldDef::new(ALIASES, FieldKind::List))
        });
        if value.is_null() {
            // Removing a field the type doesn't define (left over on the
            // sheet) is fine too.
            return match def.is_some() || meta.extra.contains_key(key) {
                true => Ok(None),
                false => Err(FieldError::Unknown),
            };
        }
        let def = def.ok_or(FieldError::Unknown)?;
        let wrong = |expected: &str| {
            FieldError::Invalid(format!("{key} takes {expected}, not {} ({value})", value_kind(value)))
        };
        let value = match def.kind {
            FieldKind::Text | FieldKind::Longtext => Value::String(scalar_string(value).ok_or_else(|| wrong("text"))?),
            FieldKind::Number => match value {
                Value::Number(_) => value.clone(),
                Value::String(s) => parse_number(s).ok_or_else(|| wrong("a number"))?,
                Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => return Err(wrong("a number")),
            },
            FieldKind::Quantity => {
                let qty = crate::world::Quantity::from_json(value).map_err(|e| FieldError::Invalid(e.to_string()))?;
                self.units()
                    .to_base(&qty, def.dimension.as_deref(), self.default_hours_per_day())
                    .map_err(|e| FieldError::Invalid(e.to_string()))?;
                qty.to_json()
            }
            FieldKind::Bool | FieldKind::Scene | FieldKind::Section | FieldKind::Thread => value.clone(),
            FieldKind::Enum if def.multiple => value.clone(),
            FieldKind::Enum => {
                let text = scalar_string(value).ok_or_else(|| wrong("one of its options"))?;
                let text = text.trim();
                let option = def.options.iter().find(|o| o.as_str() == text).or_else(|| {
                    def.options.iter().find(|o| o.to_lowercase() == text.to_lowercase())
                });
                match option {
                    Some(option) => Value::String(option.clone()),
                    None if text.is_empty() => return Ok(None),
                    None if def.allow_custom => Value::String(text.to_owned()),
                    None => {
                        return Err(FieldError::Invalid(format!(
                            "{key} can't be \"{text}\"; its options are {}",
                            def.options.join(", ")
                        )));
                    }
                }
            }
            FieldKind::List => {
                let Value::Array(items) = value else {
                    return Err(wrong("a list of strings, e.g. [\"Mara\", \"Miss Voss\"]"));
                };
                let mut out = Vec::new();
                for item in items {
                    let text = scalar_string(item).ok_or_else(|| wrong("a list of strings"))?;
                    let text = text.trim();
                    if !text.is_empty() && !out.iter().any(|v: &Value| v.as_str() == Some(text)) {
                        out.push(Value::String(text.to_owned()));
                    }
                }
                Value::Array(out)
            }
            FieldKind::Ref if def.multiple => {
                let Value::Array(items) = value else {
                    return Err(wrong("a list of entity ids, e.g. [\"mara-voss\"]"));
                };
                let mut out: Vec<Value> = Vec::new();
                for item in items {
                    let id = self.check_ref(&def, meta, item)?;
                    if !out.iter().any(|v| v.as_str() == Some(id.as_str())) {
                        out.push(Value::String(id));
                    }
                }
                Value::Array(out)
            }
            FieldKind::Ref => {
                if value.is_array() {
                    return Err(wrong("one entity id"));
                }
                Value::String(self.check_ref(&def, meta, value)?)
            }
            FieldKind::Date => check_date(key, value, meta.extra.get(key))?,
            FieldKind::Time => {
                let spec = self.check_time(value, &meta.id)?;
                match spec {
                    Some(spec) => serde_json::to_value(spec).map_err(|e| FieldError::Invalid(e.to_string()))?,
                    None => return Ok(None),
                }
            }
            FieldKind::Appearance => {
                let parsed = crate::entity::AppearanceValue::from_json(value).map_err(FieldError::Invalid)?;
                match parsed.to_json() {
                    Some(v) => v,
                    None => return Ok(None),
                }
            }
            FieldKind::AppearanceTable => {
                let parsed = crate::entity::parse_appearance_table(value).map_err(FieldError::Invalid)?;
                match crate::entity::appearance_table_to_json(&parsed) {
                    Some(v) => v,
                    None => return Ok(None),
                }
            }
            FieldKind::Lexicon => {
                let parsed = crate::entity::parse_lexicon(value).map_err(FieldError::Invalid)?;
                match crate::entity::lexicon_to_json(&parsed) {
                    Some(v) => v,
                    None => return Ok(None),
                }
            }
            FieldKind::Facts | FieldKind::Knowledge | FieldKind::Travel => {
                return Err(FieldError::Invalid(format!(
                    "{key} is a built-in projection field and cannot be set directly"
                )));
            }
        };
        if matches!(
            def.kind,
            FieldKind::Number | FieldKind::Bool | FieldKind::Scene | FieldKind::Section | FieldKind::Thread
        ) || (def.kind == FieldKind::Enum && def.multiple)
        {
            def.field("").validate(self, &value).map_err(|e| FieldError::Invalid(e.to_string()))?;
        }
        Ok(Some(value))
    }

    /// The id in `value`, if it names an entity `def` may refer to.
    fn check_ref(&self, def: &FieldDef, own: &EntityMeta, value: &Value) -> Result<String, FieldError> {
        let key = &def.key;
        let Some(text) = value.as_str().map(str::trim) else {
            return Err(FieldError::Invalid(format!(
                "{key} takes entity ids (strings), not {} ({value})",
                value_kind(value)
            )));
        };
        let Ok(id) = Slug::new(text) else {
            return Err(FieldError::Invalid(format!(
                "{key}: \"{text}\" isn't an entity id; ids look like mara-voss (list_entities shows them)"
            )));
        };
        let kind = if id == own.id { Some(own.kind.clone()) } else { self.entity(&id).map(|e| e.meta().kind.clone()) };
        let Some(kind) = kind else {
            return Err(FieldError::Invalid(format!(
                "{key}: there's no entity {id}; use the id of an existing one (list_entities shows them), or \
                 create it first"
            )));
        };
        if let Some(to) = &def.to
            && !self.entity_type_is_or_subtype_of(&kind, to)
        {
            return Err(FieldError::Invalid(format!("{key} takes {to} ids, but {id} is a {kind}")));
        }
        Ok(id.to_string())
    }

    /// Validate a list of time-spanned [`crate::entity::FieldChange`] items
    /// against `ty` and the project's calendars/events/documents.
    pub(crate) fn check_entity_changes(
        &self,
        ty: &EntityType,
        meta: &EntityMeta,
        changes: &[crate::entity::FieldChange],
    ) -> Result<Vec<crate::entity::FieldChange>, Vec<String>> {
        let mut out = Vec::with_capacity(changes.len());
        let mut errors = Vec::new();
        for (i, change) in changes.iter().enumerate() {
            let prefix = format!("changes[{}]", i + 1);
            if let Err(msg) = self.check_change_anchor(&change.from) {
                errors.push(format!("{prefix}.from: {msg}"));
            }
            if let Some(until) = &change.until
                && let Err(msg) = self.check_change_anchor(until)
            {
                errors.push(format!("{prefix}.until: {msg}"));
            }
            let value = if change.field == crate::entity::NAME_KEY {
                if change.value.is_null() {
                    Value::Null
                } else {
                    match scalar_string(&change.value) {
                        Some(s) if !s.trim().is_empty() => Value::String(s.trim().to_owned()),
                        _ => {
                            errors.push(format!("{prefix}: name takes non-empty text (or null)"));
                            continue;
                        }
                    }
                }
            } else {
                match self.check_field(ty, meta, &change.field, &change.value) {
                    Ok(Some(v)) => v,
                    Ok(None) => Value::Null,
                    Err(FieldError::Unknown) => {
                        errors.push(format!("{prefix}: {} has no field \"{}\"", ty.name, change.field));
                        continue;
                    }
                    Err(FieldError::Invalid(msg)) => {
                        errors.push(format!("{prefix}: {msg}"));
                        continue;
                    }
                }
            };
            out.push(crate::entity::FieldChange {
                field: change.field.clone(),
                from: change.from.clone(),
                until: change.until.clone(),
                value,
                note: change.note.trim().to_owned(),
            });
        }
        if errors.is_empty() { Ok(out) } else { Err(errors) }
    }

    fn check_change_anchor(&self, anchor: &crate::entity::ChangeAnchor) -> Result<(), String> {
        match anchor {
            crate::entity::ChangeAnchor::Date { at, calendar } => {
                self.calendars().span(at, calendar.as_ref()).map(|_| ())
            }
            crate::entity::ChangeAnchor::Event { event } => {
                if self.record::<crate::story::Event>(event).is_some() {
                    Ok(())
                } else {
                    Err(format!("there's no event {event}"))
                }
            }
            crate::entity::ChangeAnchor::Scene { scene } => {
                if self.document(scene).is_some() {
                    Ok(())
                } else {
                    Err(format!("there's no scene {scene}"))
                }
            }
        }
    }
}

const ALIASES: &str = "aliases";

/// A string, number or boolean as text.
pub(super) fn scalar_string(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

fn parse_number(text: &str) -> Option<Value> {
    let text = text.trim();
    if let Ok(n) = text.parse::<i64>() {
        return Some(Value::Number(n.into()));
    }
    text.parse::<f64>().ok().and_then(serde_json::Number::from_f64).map(Value::Number)
}

pub(super) fn value_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "true or false",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

/// A date as the app stores it (`crates/longhand/src/sheet/fields.rs`): a
/// plain string, or `{ at, calendar }`. A plain string given for a date
/// stored as a map sets its `at` and keeps the rest, as the sheet does.
fn check_date(key: &str, value: &Value, current: Option<&Value>) -> Result<Value, FieldError> {
    let wrong = || {
        FieldError::Invalid(format!(
            "{key} takes a date: a string such as \"1158-11-02\", or {{\"at\": \"1158-11-02\", \"calendar\": \
             \"calder\"}}; not {value}"
        ))
    };
    match value {
        Value::String(_) | Value::Number(_) => {
            let at = scalar_string(value).ok_or_else(wrong)?.trim().to_owned();
            Ok(match current {
                Some(Value::Object(map)) => {
                    let mut map = map.clone();
                    map.insert("at".into(), Value::String(at));
                    Value::Object(map)
                }
                _ => Value::String(at),
            })
        }
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                if k != "at" && k != "calendar" {
                    return Err(FieldError::Invalid(format!(
                        "{key}: a date takes \"at\" and, optionally, \"calendar\"; not \"{k}\""
                    )));
                }
                let text = scalar_string(v).ok_or_else(wrong)?.trim().to_owned();
                if !text.is_empty() {
                    out.insert(k.clone(), Value::String(text));
                }
            }
            if !out.contains_key("at") {
                return Err(wrong());
            }
            Ok(Value::Object(out))
        }
        Value::Null | Value::Bool(_) | Value::Array(_) => Err(wrong()),
    }
}

/// The type's fields for a message: `role (enum: protagonist, …)`.
pub(super) fn field_list(ty: &EntityType) -> String {
    let mut fields: Vec<String> = Vec::new();
    if !ty.fields.iter().any(|f| f.key == ALIASES) {
        fields.push(format!("{ALIASES} (list)"));
    }
    for f in &ty.fields {
        fields.push(match f.kind {
            FieldKind::Enum => {
                format!("{} ({}enum: {})", f.key, if f.multiple { "multiple " } else { "" }, f.options.join(", "))
            }
            FieldKind::Ref => {
                let to = f.to.as_ref().map_or_else(|| "any entity".to_owned(), |t| format!("{t}"));
                if f.multiple {
                    format!("{} (list of ids of {to})", f.key)
                } else {
                    format!("{} (id of {to})", f.key)
                }
            }
            FieldKind::Date => format!("{} (date)", f.key),
            FieldKind::Time => format!("{} (story time)", f.key),
            FieldKind::Quantity => match &f.dimension {
                Some(dim) => format!("{} (quantity: {dim})", f.key),
                None => format!("{} (quantity)", f.key),
            },
            kind @ (FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Number
            | FieldKind::List
            | FieldKind::Bool
            | FieldKind::Scene
            | FieldKind::Section
            | FieldKind::Thread
            | FieldKind::Facts
            | FieldKind::Knowledge
            | FieldKind::Appearance
            | FieldKind::AppearanceTable
            | FieldKind::Lexicon
            | FieldKind::Travel) => {
                format!("{} ({})", f.key, kind.key())
            }
        });
    }
    fields.join(", ")
}
