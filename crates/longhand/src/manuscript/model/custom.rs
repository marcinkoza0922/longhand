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

pub fn answers(project: &Project, scene: &Values, section: Option<&Section>) -> Answers {
    let mut answers = Answers::new();
    let fields = &project.manifest.manuscript.fields;
    if fields.is_empty() {
        return answers;
    }
    let mut add = |field: &Field, values: &Values| {
        answers.insert(id(field), values.get(&field.key).map(|v| Answer::new(project, field, v)));
    };
    for field in fields.iter().filter(|f| f.on_text_files(project.levels())) {
        add(field, scene);
    }
    if let Some(section) = section {
        for owner in project.structure.ancestors(&section.id).into_iter().chain([section]) {
            for field in fields.iter().filter(|f| f.on_level(&owner.level)) {
                add(field, &owner.custom);
            }
        }
    }
    answers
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
    use crate::manuscript::model::{Filters, Manuscript, Pending};
    use serde_json::json;

    #[test]
    fn planning_filters_distinguish_missing_sections_and_answers() {
        let dir = tempfile::tempdir().unwrap();
        let mut project = Project::create(dir.path().join("novel"), "Novel").unwrap();
        let first = project.chapters().next().unwrap().id.clone();
        let scene = project.structure.scenes().next().unwrap().clone();
        let second = project.create_chapter("Second").unwrap();
        project.create_scene(&second, "After").unwrap();
        let last = project.create_scene(&first, "Unused").unwrap();
        project.place_scene(&last, None).unwrap();
        let mut purpose = Field::new("scene", "purpose", "Purpose", FieldKind::Enum);
        purpose.multiple = true;
        purpose.options = vec!["Clue".into(), "Answer".into()];
        let cue = Field::new("scene", "cue", "Cue", FieldKind::Text);
        let date = Field::new("scene", "date", "Date", FieldKind::Date);
        project
            .set_fields(vec![
                Field::new("level:chapter", "arc", "Arc", FieldKind::Text),
                Field::new("scene", "done", "Done", FieldKind::Bool),
                cue.clone(),
                date.clone(),
                purpose,
            ])
            .unwrap();
        project.set_section_field(&second, "arc", Some(json!("Return"))).unwrap();
        for (key, value) in [
            ("purpose", json!(["Clue"])),
            ("done", json!(false)),
            ("cue", json!("The Ship")),
            ("date", json!({"at":"1182-02-14"})),
        ] {
            project.set_scene_field(&scene, key, Some(value)).unwrap();
        }
        let book = Manuscript::of(&project, &Pending::new());
        let mut filters = Filters::default();
        filters.custom.insert("level:chapter.arc".into(), Condition::Missing);
        let matches = |f: &Filters| book.scenes.iter().filter(|s| f.matches(s)).map(|s| s.id()).collect::<Vec<_>>();
        assert_eq!(matches(&filters), [&scene]);
        filters.custom.insert("scene.purpose".into(), Condition::Any(vec!["Answer".into(), "Clue".into()]));
        filters.custom.insert("scene.done".into(), Condition::Any(vec!["false".into()]));
        filters.custom.insert(id(&cue), Condition::parse(&project, &cue, "ship").unwrap());
        filters.custom.insert(id(&date), Condition::parse(&project, &date, "..1182-02-14").unwrap());
        assert_eq!(matches(&filters), [&scene]);
        filters.custom.insert("scene.done".into(), Condition::Missing);
        assert!(matches(&filters).is_empty());
        assert!(Condition::parse(&project, &date, "1182-02-14..1182-01-01").is_err());
    }
}
