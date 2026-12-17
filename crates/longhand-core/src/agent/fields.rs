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
    pub(super) fn check_field(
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
            FieldKind::Bool | FieldKind::Scene | FieldKind::Section => value.clone(),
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
        };
        if matches!(def.kind, FieldKind::Number | FieldKind::Bool | FieldKind::Scene | FieldKind::Section)
            || (def.kind == FieldKind::Enum && def.multiple)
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
            kind @ (FieldKind::Text
            | FieldKind::Longtext
            | FieldKind::Number
            | FieldKind::List
            | FieldKind::Bool
            | FieldKind::Scene
            | FieldKind::Section) => {
                format!("{} ({})", f.key, kind.key())
            }
        });
    }
    fields.join(", ")
}
