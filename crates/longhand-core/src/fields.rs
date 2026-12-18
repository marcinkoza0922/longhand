//! Project-defined planning fields. Values are kept verbatim as data, even if
//! their definition disappears or a choice or reference stops being valid.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Error, Project, Result, Slug};

pub type Values = BTreeMap<String, Value>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldKind {
    Text,
    Longtext,
    Number,
    Quantity,
    Enum,
    List,
    Bool,
    Date,
    Time,
    Ref,
    Scene,
    Section,
    Thread,
    Facts,
    Knowledge,
}

impl FieldKind {
    pub const ALL: [Self; 15] = [
        Self::Text, Self::Longtext, Self::Number, Self::Quantity, Self::Enum, Self::List,
        Self::Bool, Self::Date, Self::Time, Self::Ref, Self::Scene, Self::Section,
        Self::Thread, Self::Facts, Self::Knowledge,
    ];

    /// Field kinds valid on manuscript levels and scenes (excludes Codex-only
    /// knowledge-base and event-timeline projections).
    pub const MANUSCRIPT: [Self; 11] = [
        Self::Text, Self::Longtext, Self::Number, Self::Quantity, Self::Enum, Self::List,
        Self::Bool, Self::Date, Self::Ref, Self::Scene, Self::Section,
    ];

    pub fn is_codex_only(self) -> bool {
        matches!(self, Self::Time | Self::Thread | Self::Facts | Self::Knowledge)
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Longtext => "longtext",
            Self::Number => "number",
            Self::Quantity => "quantity",
            Self::Enum => "enum",
            Self::List => "list",
            Self::Bool => "bool",
            Self::Date => "date",
            Self::Time => "time",
            Self::Ref => "ref",
            Self::Scene => "scene",
            Self::Section => "section",
            Self::Thread => "thread",
            Self::Facts => "facts",
            Self::Knowledge => "knowledge",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Longtext => "Long text",
            Self::Number => "Number",
            Self::Quantity => "Quantity",
            Self::Enum => "Choice",
            Self::List => "List",
            Self::Bool => "Yes / No",
            Self::Date => "Date",
            Self::Time => "Story time",
            Self::Ref => "Codex reference",
            Self::Scene => "Scene reference",
            Self::Section => "Section reference",
            Self::Thread => "Thread reference",
            Self::Facts => "Facts",
            Self::Knowledge => "Knowledge",
        }
    }

    pub fn supports_multiple(self) -> bool {
        matches!(self, Self::Enum | Self::Ref | Self::Scene | Self::Section | Self::Thread)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    /// "scene" or "level:<level id>" in the manifest. The editor also
    /// uses "codex:<type id>" for fields stored in a Codex type file.
    pub target: String,
    pub key: String,
    pub name: String,
    pub kind: FieldKind,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub help: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// For `FieldKind::Enum`, allows custom values outside `options`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub allow_custom: bool,
    /// For `FieldKind::Quantity`, optional unit dimension (e.g. `"length"`, `"mass"`, `"speed"`, `"currency"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dimension: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Slug>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multiple: bool,
    /// For `FieldKind::Facts`, optional predicate category (e.g. `"relationships"`,
    /// `"preferences"`, `"affiliations"`). `None` shows uncategorized/other facts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// When `true`, this field holds authorial/editorial metadata rather than
    /// a canonical in-world fact.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub metadata: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Field {
    pub fn new(target: impl Into<String>, key: impl Into<String>, name: impl Into<String>, kind: FieldKind) -> Self {
        Self {
            target: target.into(), key: key.into(), name: name.into(), kind,
            help: String::new(), options: Vec::new(), allow_custom: false, dimension: None,
            to: None, multiple: false, category: None, metadata: false, min: None, max: None,
            extra: toml::Table::new(),
        }
    }

    pub fn is_list(&self) -> bool {
        self.kind == FieldKind::List || (self.multiple && self.kind.supports_multiple())
    }

    pub fn on_level(&self, level: &Slug) -> bool {
        self.target.strip_prefix("level:") == Some(level.as_str())
    }

    /// Whether this field targets text-file (leaf) items rather than parent
    /// container sections. Legacy format-8 fields used `target = "scene"`;
    /// current fields use `target = "level:<leaf_id>"`.
    pub fn on_text_files(&self, levels: &crate::levels::Levels) -> bool {
        if self.target == "scene" {
            return true;
        }
        self.target
            .strip_prefix("level:")
            .and_then(|s| Slug::new(s).ok())
            .is_some_and(|id| levels.is_leaf(&id))
    }

    /// Whether this field applies to a text file belonging to `leaf_level`.
    pub fn matches_leaf(&self, leaf_level: Option<&Slug>) -> bool {
        if self.target == "scene" {
            return true;
        }
        leaf_level.is_some_and(|level| self.on_level(level))
    }

    pub fn check_definition(&self, project: &Project) -> Result<()> {
        if self.kind.is_codex_only() {
            return Err(Error::Invalid(format!("{} fields can only be added to Codex types", self.kind.label())));
        }
        if self.target != "scene" && !project.levels().iter().any(|l| self.on_level(&l.id)) {
            return Err(Error::Invalid(format!("Unknown field target “{}”", self.target)));
        }
        self.check_settings(project, None)
    }

    /// Validate the shared settings. A new Codex type can refer to itself
    /// before the project has a file for it.
    pub fn check_settings(&self, project: &Project, owner: Option<&Slug>) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(Error::Invalid("Give the field a name".into()));
        }
        if !valid_key(&self.key) {
            return Err(Error::Invalid("Use lowercase letters, numbers and underscores for the key".into()));
        }
        if self.multiple && !self.kind.supports_multiple() {
            return Err(Error::Invalid("Only choices and references can be multiple".into()));
        }
        if self.kind == FieldKind::Enum {
            let mut keys = BTreeSet::new();
            if self.options.is_empty() || self.options.iter().any(|o| o.trim().is_empty() || !keys.insert(o.trim())) {
                return Err(Error::Invalid("Enter one or more distinct choices".into()));
            }
        }
        if (self.kind != FieldKind::Number && (self.min.is_some() || self.max.is_some()))
            || [self.min, self.max].into_iter().flatten().any(|v| !v.is_finite())
            || self.min.zip(self.max).is_some_and(|(a,b)| a > b)
        {
            return Err(Error::Invalid("Check the number bounds".into()));
        }
        if let Some(to) = &self.to {
            let valid = match self.kind {
                FieldKind::Ref => owner == Some(to) || project.entity_type(to).is_some(),
                FieldKind::Section => project.levels().get(to).is_some(),
                FieldKind::Text | FieldKind::Longtext | FieldKind::Number | FieldKind::Quantity | FieldKind::List
                | FieldKind::Bool | FieldKind::Date | FieldKind::Time | FieldKind::Enum | FieldKind::Scene
                | FieldKind::Thread | FieldKind::Facts | FieldKind::Knowledge => false,
            };
            if !valid {
                return Err(Error::Invalid(format!("Unknown reference type “{to}”")));
            }
        }
        Ok(())
    }

    pub fn check_number(&self, n: f64) -> Result<()> {
        if let Some(min) = self.min
            && n < min
        {
            return Err(Error::Invalid(format!("Enter a number of at least {min}")));
        }
        if let Some(max) = self.max
            && n > max
        {
            return Err(Error::Invalid(format!("Enter a number no greater than {max}")));
        }
        Ok(())
    }

    /// The same validation for settings previews, value editors and writes.
    pub fn validate(&self, project: &Project, value: &Value) -> Result<()> {
        if self.is_list() {
            let items = value.as_array().ok_or_else(|| Error::Invalid("Expected a list".into()))?;
            for item in items {
                self.validate_one(project, item)?;
            }
            return Ok(());
        }
        self.validate_one(project, value)
    }

    fn validate_one(&self, project: &Project, value: &Value) -> Result<()> {
        let error = || Error::Invalid(format!("“{}” needs a {} value", self.name, self.kind.label()));
        match self.kind {
            FieldKind::Text | FieldKind::Longtext | FieldKind::List => {
                value.as_str().ok_or_else(error)?;
            }
            FieldKind::Number => {
                self.check_number(value.as_f64().ok_or_else(error)?)?;
            }
            FieldKind::Quantity => {
                let qty = crate::world::Quantity::from_json(value)?;
                project.units().to_base(&qty, self.dimension.as_deref(), project.default_hours_per_day())?;
            }
            FieldKind::Bool => { value.as_bool().ok_or_else(error)?; }
            FieldKind::Enum => {
                let s = value.as_str().ok_or_else(error)?;
                if !self.allow_custom && !self.options.iter().any(|o| o == s) {
                    return Err(Error::Invalid(format!("Choose from {}", self.options.join(", "))));
                }
            }
            FieldKind::Date => { Self::date_tick(project, value)?; }
            FieldKind::Time => {
                serde_json::from_value::<crate::story::time::TimeSpec>(value.clone()).map_err(|_| error())?;
            }
            FieldKind::Ref | FieldKind::Scene | FieldKind::Section | FieldKind::Thread => {
                let id = value.as_str().ok_or_else(error)?;
                if self.reference_name(project, id).is_none() {
                    return Err(Error::Invalid(format!("Unknown {} “{id}”", self.kind.label())));
                }
            }
            FieldKind::Facts | FieldKind::Knowledge => {}
        }
        Ok(())
    }

    pub fn date_tick(project: &Project, value: &Value) -> Result<i64> {
        let at = value.get("at").and_then(Value::as_str).ok_or_else(|| Error::Invalid("Missing date".into()))?;
        let calendar = value.get("calendar").map(|id| {
            id.as_str().and_then(|s| Slug::new(s).ok()).ok_or_else(|| Error::Invalid("Invalid calendar".into()))
        }).transpose()?;
        project.calendars().span(at, calendar.as_ref()).map(|s| s.start).map_err(Error::Invalid)
    }

    pub fn reference_name<'a>(&self, project: &'a Project, id: &str) -> Option<&'a str> {
        let id = Slug::new(id).ok()?;
        match self.kind {
            FieldKind::Ref => {
                let meta = project.entity(&id)?.meta();
                self.to
                    .as_ref()
                    .is_none_or(|to| project.entity_type_is_or_subtype_of(&meta.kind, to))
                    .then_some(&meta.name)
            }
            FieldKind::Scene => Some(&project.scene(&id)?.meta().title),
            FieldKind::Section => {
                let section = project.structure.section(&id)?;
                self.to.as_ref().is_none_or(|to| to == &section.level).then_some(&section.title)
            }
            FieldKind::Thread => Some(&project.record::<crate::story::Thread>(&id)?.title),
            FieldKind::Text | FieldKind::Longtext | FieldKind::Number | FieldKind::Quantity | FieldKind::List
            | FieldKind::Bool | FieldKind::Date | FieldKind::Time | FieldKind::Enum | FieldKind::Facts
            | FieldKind::Knowledge => None,
        }
    }

    /// Pairs of (value, label) for a single choice, or an item in a list.
    pub fn choices(&self, project: &Project) -> Vec<(String, String)> {
        let refs = |id: &Slug| {
            self.reference_name(project, id.as_str()).map(|name| (id.to_string(), name.to_owned()))
        };
        match self.kind {
            FieldKind::Ref => project.entities().filter_map(|(id, _)| refs(id)).collect(),
            FieldKind::Section => project.structure.sections.iter().filter_map(|s| refs(&s.id)).collect(),
            FieldKind::Scene => project.scenes().filter_map(|(id, _)| refs(id)).collect(),
            FieldKind::Thread => project.records::<crate::story::Thread>().keys().filter_map(refs).collect(),
            FieldKind::Enum => self.options.iter().map(|s| (s.clone(), s.clone())).collect(),
            FieldKind::Bool => vec![("true".into(), "Yes".into()), ("false".into(), "No".into())],
            FieldKind::Text | FieldKind::Longtext | FieldKind::Number | FieldKind::Quantity | FieldKind::List
            | FieldKind::Date | FieldKind::Time | FieldKind::Facts | FieldKind::Knowledge => Vec::new(),
        }
    }

    /// Absence is explicit in the editor (Clear). Empty lists are real answers.
    pub fn parse(&self, project: &Project, input: &str) -> Result<Value> {
        let text = input.trim();
        let value = if self.is_list() {
            Value::Array(text.split(',').map(str::trim).filter(|v| !v.is_empty()).map(Value::from).collect())
        } else {
            match self.kind {
                FieldKind::Number => serde_json::from_str::<serde_json::Number>(text)
                    .map(Value::Number).map_err(|_| Error::Invalid("Enter a finite number".into()))?,
                FieldKind::Quantity => crate::world::Quantity::parse_text(text)?.to_json(),
                FieldKind::Bool => match text.to_lowercase().as_str() {
                    "true" | "yes" => Value::Bool(true),
                    "false" | "no" => Value::Bool(false),
                    _ => return Err(Error::Invalid("Choose Yes or No".into())),
                },
                FieldKind::Date => match text.split_once('@') {
                    Some((at, calendar)) => json!({"at":at.trim(), "calendar":calendar.trim()}),
                    None => json!({"at":text}),
                },
                FieldKind::Time => match text.split_once('@') {
                    Some((at, calendar)) => json!({"at":at.trim(), "calendar":calendar.trim()}),
                    None => json!({"at":text}),
                },
                FieldKind::Text | FieldKind::Longtext => input.into(),
                FieldKind::Enum | FieldKind::Ref | FieldKind::Scene | FieldKind::Section | FieldKind::Thread
                | FieldKind::List | FieldKind::Facts | FieldKind::Knowledge => text.into(),
            }
        };
        self.validate(project, &value)?;
        Ok(value)
    }

    pub fn display(&self, project: &Project, value: &Value) -> String {
        if let Some(items) = value.as_array() {
            if items.is_empty() {
                return "Empty list".into();
            }
            return items.iter().map(|v| self.display(project, v)).collect::<Vec<_>>().join(", ");
        }
        if self.kind == FieldKind::Quantity
            && let Ok(qty) = crate::world::Quantity::from_json(value)
        {
            return project.units().format(&qty);
        }
        if self.kind == FieldKind::Time
            && let Ok(spec) = serde_json::from_value::<crate::story::time::TimeSpec>(value.clone())
        {
            if let Some(label) = spec.label.as_deref().filter(|s| !s.is_empty()) {
                return label.to_owned();
            }
            if let Some(at) = spec.at.as_ref() {
                return project
                    .calendars()
                    .span(at.as_str(), spec.calendar.as_ref())
                    .map_or_else(|_| at.as_str().to_owned(), |s| project.calendars().format(&s, spec.calendar.as_ref()));
            }
            if let (Some(from), Some(to)) = (spec.from.as_ref(), spec.to.as_ref()) {
                return format!("{} to {}", from.as_str(), to.as_str());
            }
            if let Some(after) = &spec.after {
                let target = after.event.as_ref().or(after.scene.as_ref()).map(Slug::as_str).unwrap_or("?");
                return format!("after {target}");
            }
            if let Some(before) = &spec.before {
                let target = before.event.as_ref().or(before.scene.as_ref()).map(Slug::as_str).unwrap_or("?");
                return format!("before {target}");
            }
        }
        if matches!(self.kind, FieldKind::Ref | FieldKind::Scene | FieldKind::Section | FieldKind::Thread)
            && let Some(id) = value.as_str()
        {
            return self.reference_name(project, id).map_or_else(|| format!("{id} (missing)"), str::to_owned);
        }
        Self::input(value)
    }

    pub fn input(value: &Value) -> String {
        match value {
            Value::Array(items) => items.iter().map(Self::input).collect::<Vec<_>>().join(", "),
            Value::String(s) => s.clone(),
            Value::Bool(b) => if *b { "Yes" } else { "No" }.into(),
            Value::Object(_) if let Some(at) = value.get("at").and_then(Value::as_str) => {
                value.get("calendar").and_then(Value::as_str).map_or_else(|| at.to_owned(), |c| format!("{at} @ {c}"))
            }
            Value::Object(_) if value.get("value").is_some() && value.get("unit").is_some() => {
                crate::world::Quantity::from_json(value)
                    .map_or_else(|_| value.to_string(), |q| q.format_plain())
            }
            Value::Object(_) | Value::Number(_) | Value::Null => value.to_string(),
        }
    }
}

pub fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// A numeric key compares both encodings of zero equally. JSON numbers are finite.
#[derive(Debug, Clone, Copy)]
pub struct Number(f64);

impl Ord for Number {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.partial_cmp(&other.0).expect("finite field values")
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(other)) }
}

impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool { self.cmp(other).is_eq() }
}

impl Eq for Number {}

/// The outline and dataset tables use the same sort key. Missing or
/// unparseable numbers and dates stay at the end in either direction.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Order {
    Number(Number),
    Date(i64),
    Choices(Vec<usize>),
    Text(String),
}

impl Field {
    pub fn order(&self, project: &Project, value: &Value) -> Option<Order> {
        if value.is_null() { return None; }
        match self.kind {
            FieldKind::Date => Self::date_tick(project, value).ok().map(Order::Date),
            FieldKind::Number => Some(Order::Number(Number(value.as_f64()?))),
            FieldKind::Quantity => {
                let qty = crate::world::Quantity::from_json(value).ok()?;
                let (_, base) = project.units().to_base(&qty, self.dimension.as_deref(), project.default_hours_per_day()).ok()?;
                base.is_finite().then_some(Order::Number(Number(base)))
            }
            FieldKind::Enum => {
                let items = value.as_array().map_or(std::slice::from_ref(value), Vec::as_slice);
                let mut ranks = items.iter().map(|v| {
                    self.options.iter().position(|option| option == v).unwrap_or(usize::MAX)
                }).collect::<Vec<_>>();
                ranks.sort_unstable();
                Some(Order::Choices(ranks))
            }
            FieldKind::Bool | FieldKind::Text | FieldKind::Longtext | FieldKind::List
            | FieldKind::Time | FieldKind::Ref | FieldKind::Scene | FieldKind::Section | FieldKind::Thread
            | FieldKind::Facts | FieldKind::Knowledge => {
                Some(Order::Text(self.display(project, value).to_lowercase()))
            }
        }
    }
}
