//! The outline, cards and filter picker share one representation of each
//! answer. Membership uses stored IDs and text search uses display names.

use std::collections::BTreeMap;

use longhand_core::Project;
use longhand_core::fields::{Field, FieldKind, Order, Values};
use longhand_core::structure::Section;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub id: String,
    pub key: String,
    pub name: String,
    pub scene: bool,
    pub kind: FieldKind,
    pub choices: Vec<(String, String)>,
}

pub fn id(field: &Field) -> String {
    format!("{}.{}", field.target, field.key)
}

impl Question {
    pub fn new(project: &Project, field: &Field) -> Self {
        let scene = field.on_text_files(project.levels());
        let name = if scene {
            field.name.clone()
        } else {
            match project.levels().field_types().find(|level| field.on_level(&level.id)) {
                Some(level) => format!("{} · {}", level.name, field.name),
                None => field.name.clone(),
            }
        };
        Self { id: id(field), key: field.key.clone(), name, scene, kind: field.kind, choices: field.choices(project) }
    }

    pub fn label(&self, condition: &Condition) -> String {
        let answer = match condition {
            Condition::Missing => "Missing".to_owned(),
            Condition::Contains(text) => format!("contains “{text}”"),
            Condition::Range { input, .. } => input.clone(),
            Condition::Any(values) => values
                .iter()
                .map(|v| {
                    self.choices
                        .iter()
                        .find(|(k, _)| k == v)
                        .map_or_else(|| format!("{v} (missing)"), |(_, name)| name.clone())
                })
                .collect::<Vec<_>>()
                .join(" or "),
        };
        format!("{} · {answer}", self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub display: String,
    pub order: Option<Order>,
    values: Vec<String>,
}

impl Answer {
    fn new(project: &Project, field: &Field, value: &Value) -> Self {
        let display = field.display(project, value);
        let items = value.as_array().map_or(std::slice::from_ref(value), Vec::as_slice);
        let values: Vec<_> = items.iter().map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned)).collect();
        let order = field.order(project, value);
        Self { display, order, values }
    }
}

/// No entry means this scene has no such parent or the definition went
/// away. An entry with None is an unanswered field on an existing target.
pub type Answers = BTreeMap<String, Option<Answer>>;

pub fn answers(_project: &Project, _scene: &Values, _section: Option<&Section>) -> Answers {
    Answers::new()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    Missing,
    Contains(String),
    Any(Vec<String>),
    Range { input: String, min: Option<Order>, max: Option<Order> },
}

impl Condition {
    pub fn parse(project: &Project, field: &Field, input: &str) -> Result<Self, String> {
        let input = input.trim();
        if input.is_empty() {
            return Err("Enter a value.".into());
        }
        if !matches!(field.kind, FieldKind::Number | FieldKind::Date) {
            return Ok(Self::Contains(input.to_owned()));
        }
        let bound = |text: &str| {
            if text.trim().is_empty() {
                return Ok(None);
            }
            let value = field.parse(project, text).map_err(|e| e.to_string())?;
            Ok::<_, String>(field.order(project, &value))
        };
        let (a, b) = input.split_once("..").unwrap_or((input, input));
        let (min, max) = (bound(a)?, bound(b)?);
        if min.is_none() && max.is_none() {
            return Err("Enter at least one end of the range.".into());
        }
        if min.as_ref().zip(max.as_ref()).is_some_and(|(a, b)| a > b) {
            return Err("Put the lower value first.".into());
        }
        Ok(Self::Range { input: input.to_owned(), min, max })
    }

    pub fn matches(&self, answer: Option<&Answer>) -> bool {
        let Some(answer) = answer else { return *self == Self::Missing };
        match self {
            Self::Missing => false,
            Self::Contains(needle) => answer.display.to_lowercase().contains(&needle.to_lowercase()),
            Self::Any(values) => values.iter().any(|v| answer.values.contains(v)),
            Self::Range { min, max, .. } => answer
                .order
                .as_ref()
                .is_some_and(|v| min.as_ref().is_none_or(|lo| lo <= v) && max.as_ref().is_none_or(|hi| v <= hi)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manuscript::model::{Manuscript, Pending};

    #[test]
    fn custom_manuscript_fields_are_retired() {
        let dir = tempfile::tempdir().unwrap();
        let project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let book = Manuscript::of(&project, &Pending::new());
        assert!(book.fields.is_empty());
    }
}
