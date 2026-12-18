//! How each kind of story record (event, fact, thread) merges an agent's
//! fields, one key at a time. Separate from the write flow in `story.rs`,
//! which is the same for every kind.

use serde_json::Value;

use super::AgentRecord;
use super::values::Ref;
use crate::Project;
use crate::agent::FieldError;
use crate::agent::fields::{scalar_string, value_kind};
use crate::story::records::{Event, Fact, THREAD_COLORS, Thread, ThreadKind};

/// Text for `key`: `None` for `null` or blank; `required` refuses those.
fn text_value(key: &str, value: &Value, required: bool) -> Result<Option<String>, FieldError> {
    let text = match value {
        Value::Null => None,
        other @ (Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_)) => Some(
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
        other @ (Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_)) => {
            Err(FieldError::Invalid(format!("{key} takes text, not {} ({other})", value_kind(other))))
        }
    }
}

impl AgentRecord for Event {
    const KEYS: &'static str = "title (text), time (a time, see below), summary (text), participants (list of \
         entity ids), location (an entity id), threads (list of thread ids), depicted_in (list of scene ids), \
         leads_to (list of event ids)";

    fn merge(project: &Project, event: &mut Self, key: &str, value: &Value) -> Result<(), FieldError> {
        let own = event.id.clone();
        let list = |to: Ref| match value {
            Value::Null => Ok(Vec::new()),
            Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => project.ref_list(key, value, to, Some(&own)),
        };
        match key {
            "title" => event.title = text_value(key, value, true)?.expect("required"),
            "time" => event.time = project.check_time(value, &own)?,
            "summary" => event.summary = long_text(key, value)?,
            "participants" => event.participants = list(Ref::Entity)?,
            "location" => {
                event.location = match value {
                    Value::Null => None,
                    Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => Some(project.ref_one(key, value, Ref::Entity, None)?),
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
    const KEYS: &'static str = "statement (text), truth (true or false), group (fact group id), subjects (list of \
         entity ids), structure ({predicate, subject, object_entity or object_text, optional qualifier}), valid \
         ({from, until}), states (each character's id, or \"@reader\", mapped to their complete list of changes)";

    fn merge(project: &Project, fact: &mut Self, key: &str, value: &Value) -> Result<(), FieldError> {
        match key {
            "statement" => fact.statement = text_value(key, value, true)?.expect("required"),
            "truth" => {
                fact.truth = match value {
                    Value::Null => true,
                    Value::Bool(b) => *b,
                    Value::String(s) if s.trim().eq_ignore_ascii_case("true") => true,
                    Value::String(s) if s.trim().eq_ignore_ascii_case("false") => false,
                    other @ (Value::String(_) | Value::Number(_) | Value::Array(_) | Value::Object(_)) => {
                        return Err(FieldError::Invalid(format!(
                            "truth takes true or false, not {} ({other})",
                            value_kind(other)
                        )));
                    }
                }
            }
            "group" => {
                fact.group = match value {
                    Value::Null => None,
                    Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => {
                        Some(project.ref_one(key, value, Ref::FactGroup, None)?)
                    }
                }
            }
            "subjects" => {
                fact.subjects = match value {
                    Value::Null => Vec::new(),
                    Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => {
                        project.ref_list(key, value, Ref::Entity, None)?
                    }
                }
            }
            "structure" => {
                fact.structure = project.check_structure(value)?;
            }
            "valid" => {
                fact.valid = project.check_fact_span(value)?;
            }
            "states" => project.merge_states(fact, value)?,
            _ => return Err(FieldError::Unknown),
        }
        Ok(())
    }

    fn finish(project: &Project, fact: &mut Self, input: &crate::agent::RecordInput) {
        if let Some(structure) = &mut fact.structure
            && input.fields.contains_key("statement")
        {
            structure.custom_statement = true;
        }
        project.sync_structured_fact(fact);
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
                    Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => project.ref_list(key, value, Ref::Event, None)?,
                }
            }
            _ => return Err(FieldError::Unknown),
        }
        Ok(())
    }
}
