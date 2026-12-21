//! Stable column keys and the relationships that put a shared record in a book.

use serde::Serialize;

use super::{Op, Source};
use crate::{Project, Slug};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Type {
    Text,
    Number,
    Boolean,
    Reference,
    Date,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Column {
    pub key: String,
    pub label: String,
    pub kind: Type,
    pub list: bool,
    pub optional: bool,
    pub unit: Option<String>,
    pub choices: Vec<String>,
    pub filters: Vec<Op>,
}

impl Column {
    pub(super) fn new(key: &str, kind: Type, list: bool, optional: bool) -> Self {
        let mut filters = vec![Op::Missing, Op::Present];
        if !list {
            filters.extend([Op::Eq, Op::Ne]);
            if kind == Type::Number {
                filters.extend([Op::Lt, Op::Le, Op::Gt, Op::Ge]);
            }
        }
        if list || kind == Type::Text {
            filters.push(Op::Contains);
        }
        let unit = match key {
            "words" | "start_words" | "end_words" | "word_offset" | "gap_words" | "added" | "removed" => Some("words"),
            "scene_count" | "gap_scenes" => Some("scenes"),
            "duration" => Some("seconds"),
            _ => None,
        };
        let label = if key == "pov" { "POV".to_owned() } else { key.replace('_', " ") };
        let mut chars = label.chars();
        let initial = chars.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        Self {
            key: key.into(), label: initial + chars.as_str(), kind, list, optional,
            unit: unit.map(str::to_owned), choices: Vec::new(), filters,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Description {
    pub source: Source,
    pub row: &'static str,
    pub inclusion: &'static str,
    pub columns: Vec<Column>,
    pub measures: &'static [&'static str],
}

impl Source {
    pub const ALL: [Self; 11] = [
        Self::Scenes, Self::Sections, Self::Codex, Self::Mentions, Self::Events, Self::Threads,
        Self::Knowledge, Self::Findings, Self::Sessions, Self::Reviews, Self::LocalChecks,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Scenes => "Scenes",
            Self::Sections => "Sections",
            Self::Codex => "Codex",
            Self::Mentions => "Mentions",
            Self::Events => "Events",
            Self::Threads => "Threads",
            Self::Knowledge => "Knowledge",
            Self::Findings => "Findings",
            Self::Sessions => "Sessions",
            Self::Reviews => "Reviews",
            Self::LocalChecks => "Local checks",
        }
    }

    pub fn row(self) -> &'static str {
        match self {
            Self::Scenes => "One scene",
            Self::Sections => "One section, including its descendants in totals",
            Self::Codex => "One Codex entry",
            Self::Mentions => "One linked occurrence in the prose",
            Self::Events => "One event, regardless of participant count",
            Self::Threads => "One thread in one scene",
            Self::Knowledge => "One change of knowledge for a character or the reader",
            Self::Findings => "One finding, regardless of passage count",
            Self::Sessions => "One recorded writing session",
            Self::Reviews => "Latest decision for a scene in a revision pass",
            Self::LocalChecks => "One occurrence flagged by an enabled local rule",
        }
    }

    fn inclusion(self) -> &'static str {
        match self {
            Self::Codex => "Shared across books. In a series a specific book includes entries mentioned or used as POV.",
            Self::Events => "Depicted in a scene in the book. Project includes undepicted events.",
            Self::Knowledge => "Reading order, at the change's scene or first depiction. Initial states are shared.",
            Self::Findings => "At least one passage in the book. A shared finding appears once.",
            Self::Threads => "Explicit scene membership or a member event depicted in the scene.",
            Self::Sessions => "Totals for saves in the selected book, with duration for the whole session.",
            Self::Sections => "All sections in the book or at the specified level.",
            Self::Scenes | Self::Mentions | Self::Reviews | Self::LocalChecks =>
                "Placed scenes in manuscript order. Query unplaced scenes separately.",
        }
    }
}

pub fn describe(project: &Project, source: Source, level: Option<&Slug>, entry_type: Option<&Slug>)
    -> Result<Description, String>
{
    use Type::{Boolean, Date, Number, Reference, Text};
    if let Some(level) = level
        && (source != Source::Sections || project.levels().field_type(level).is_none())
    {
        return Err(format!("Choose an existing section level for Sections instead of {level}."));
    }
    if let Some(ty) = entry_type
        && (source != Source::Codex || project.entity_type(ty).is_none())
    {
        return Err(format!("Choose an existing entry_type for Codex instead of {ty}."));
    }

    let mut columns = Vec::new();
    // A question mark means optional. A trailing star marks an explicit list.
    let mut add = |keys: &str, kind| {
        for key in keys.split_whitespace() {
            columns.push(Column::new(key.trim_end_matches(['?', '*']), kind, key.ends_with('*'), key.contains('?')));
        }
    };
    match source {
        Source::Scenes => {
            add("scene book? chapter? pov?", Reference);
            add("title chapter_title? status", Text);
            add("position? start_words? end_words? words", Number);
        }
        Source::Sections => {
            add("section book? level parent?", Reference);
            add("title", Text);
            add("position scene_count words", Number);
        }
        Source::Codex => {
            add("entry entry_type parent_type?", Reference);
            add("name aliases*", Text);
        }
        Source::Mentions => {
            add("entry entry_type? scene book?", Reference);
            add("word_offset? position?", Number);
            add("passage", Text);
        }
        Source::Events => {
            add("event participants* location? depicted_in*", Reference);
            add("title time?", Text);
            add("tick?", Number);
        }
        Source::Threads => {
            add("thread scene book?", Reference);
            add("title", Text);
            add("position? gap_words? gap_scenes?", Number);
        }
        Source::Knowledge => {
            add("fact who scene? event?", Reference);
            add("step?", Number);
            add("state source?", Text);
        }
        Source::Findings => {
            add("finding check? scenes*", Reference);
            add("kind author status summary", Text);
        }
        Source::Sessions => {
            add("date", Date);
            add("duration added removed", Number);
        }
        Source::Reviews => {
            add("scene pass", Reference);
            add("date", Date);
            add("finished changed?", Boolean);
        }
        Source::LocalChecks => {
            add("rule scene book?", Reference);
            add("passage", Text);
            add("word_offset?", Number);
        }
    }
    for field in &project.manifest.manuscript.fields {
        use crate::fields::FieldKind as K;
        let applies = match source {
            Source::Scenes => field.on_text_files(project.levels()),
            Source::Sections => level.is_some_and(|l| field.on_level(l)),
            Source::Codex | Source::Events | Source::Threads | Source::Mentions | Source::Knowledge
            | Source::Reviews | Source::Sessions | Source::Findings | Source::LocalChecks => false,
        };
        if !applies {
            continue;
        }
        let kind = match field.kind {
            K::Text | K::Longtext | K::List | K::Enum | K::Quantity | K::Appearance | K::AppearanceTable => Text,
            K::Number => Number,
            K::Date | K::Time => Date,
            K::Bool => Boolean,
            K::Ref | K::Scene | K::Section | K::Thread | K::Facts | K::Knowledge => Reference,
        };
        let mut col = Column::new(&format!("custom.{}", field.key), kind, field.is_list(), true);
        if kind == Date && !col.list {
            col.filters.extend([Op::Lt, Op::Le, Op::Gt, Op::Ge]);
        }
        col.label.clone_from(&field.name);
        col.choices.clone_from(&field.options);
        columns.push(col);
    }
    if let Some(ty) = entry_type.and_then(|id| project.resolved_entity_type(id)) {
        use crate::entity::FieldKind as K;
        for field in &ty.fields {
            let kind = match field.kind {
                K::Text | K::Longtext | K::List | K::Enum | K::Quantity | K::Appearance | K::AppearanceTable => Text,
                K::Number => Number,
                K::Date | K::Time => Date,
                K::Bool => Boolean,
                K::Ref | K::Scene | K::Section | K::Thread | K::Facts | K::Knowledge => Reference,
            };
            let mut col = Column::new(&format!("custom.{}", field.key), kind, field.multiple || field.kind == K::List, true);
            col.label = field.label();
            col.choices.clone_from(&field.options);
            columns.push(col);
        }
    }
    Ok(Description {
        source, row: source.row(), inclusion: source.inclusion(), columns,
        measures: &["count()", "count(field)", "sum(number)", "mean(number)", "min(number)", "max(number)",
            "cumulative_sum(number)", "moving_average(number)", "distance(words)", "distance(scenes)"],
    })
}
