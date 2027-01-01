//! Versioned custom views. All sources use the same project snapshot and book.
//! The only drawable primitives are the typed marks below.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::dataset::{self, Column, Query, Scope, Table, Type};
use crate::{Project, Slug};
use serde::{Deserialize, Serialize};
use serde_json::Value;

mod chart;
mod files;
mod layout;
pub(crate) mod references;
mod render;
pub use files::Saved;
pub use layout::{Graphic, Hit};
pub use render::Palette;
#[cfg(test)]
mod tests;

pub const MAX_LAYERS: usize = 16;
pub const MAX_ROWS: usize = 5000;
pub const MAX_MARKS: usize = 4000;
const MAX_BYTES: usize = 256 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct View {
    pub version: u32,
    pub id: Slug,
    pub name: String,
    #[serde(flatten)]
    pub query: Query,
    pub chart: Option<Chart>,
    pub interaction: Option<Interaction>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, Query>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scales: BTreeMap<String, Scale>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<Layer>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Interaction {
    pub select: Select,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Select {
    /// Saved views and MCP use `open-scene` to open a manuscript document.
    OpenScene,
    OpenPassage,
    OpenRecord,
    Inspect,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Table,
    Bar,
    Line,
    Scatter,
    Distribution,
    Heatmap,
    Matrix,
    Timeline,
    Swimlane,
    Network,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Axis {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub label: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Chart {
    #[serde(rename = "type")]
    pub kind: Kind,
    #[serde(default)]
    pub x: String,
    #[serde(default)]
    pub y: String,
    pub label: Option<String>,
    #[serde(alias = "color")]
    pub point_color: Option<String>,
    #[serde(default)]
    pub points: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<String>,
    #[serde(default)]
    pub x_axis: Axis,
    #[serde(default)]
    pub y_axis: Axis,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ScaleType {
    Numeric,
    Categorical,
    Calendar,
    ManuscriptWords,
    ManuscriptScenes,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Scale {
    #[serde(rename = "type")]
    pub kind: ScaleType,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub label: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub field: Option<String>,
    pub value: Option<Value>,
    pub scale: Option<String>,
}

impl Binding {
    pub fn column(key: &str, scale: Option<&str>) -> Self {
        Self { field: Some(key.into()), value: None, scale: scale.map(str::to_owned) }
    }

    fn check(&self, columns: &[Column]) -> Result<Type, String> {
        match (&self.field, &self.value) {
            (Some(key), None) => Ok(column(columns, key)?.kind),
            (None, Some(Value::Number(_))) => Ok(Type::Number),
            (None, Some(Value::String(_))) => Ok(Type::Text),
            (None, Some(Value::Bool(_))) => Ok(Type::Boolean),
            _ => Err("Bind exactly one field or scalar value.".into()),
        }
    }

    fn get<'a>(&'a self, row: &'a dataset::Row) -> &'a Value {
        self.value.as_ref().or_else(|| self.field.as_ref().and_then(|k| row.values.get(k))).unwrap_or(&Value::Null)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Mark {
    Point,
    Line,
    Rectangle,
    Text,
    Arrow,
    Path,
    Bar,
    Network,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub source: String,
    pub mark: Mark,
    pub x: Binding,
    pub y: Binding,
    pub x2: Option<Binding>,
    pub y2: Option<Binding>,
    pub size: Option<Binding>,
    pub color: Option<Binding>,
    pub label: Option<Binding>,
    pub group: Option<Binding>,
    pub select: Option<Select>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub points: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<String>,
}

fn column<'a>(columns: &'a [Column], key: &str) -> Result<&'a Column, String> {
    columns.iter().find(|c| !c.list && c.key == key).ok_or_else(|| {
        let options = columns.iter().filter(|c| !c.list).map(|c| c.key.as_str()).collect::<Vec<_>>().join(", ");
        format!("Missing or list field “{key}”. Choose from {options} or change Columns.")
    })
}

pub struct Preview {
    pub tables: BTreeMap<String, Table>,
    pub graphic: Graphic,
    pub warnings: Vec<String>,
}

impl View {
    pub fn new(id: Slug, name: String, query: Query) -> Self {
        Self {
            version: 1,
            id,
            name,
            query,
            chart: None,
            interaction: None,
            sources: BTreeMap::new(),
            scales: BTreeMap::new(),
            layers: Vec::new(),
        }
    }

    pub fn parse(text: &str) -> Result<Self, String> {
        if text.len() > MAX_BYTES {
            return Err("A view can contain up to 256 KiB of TOML.".into());
        }
        let raw = text.parse::<toml::Table>().map_err(|e| e.to_string())?;
        if raw.get("version").and_then(toml::Value::as_integer) != Some(1) {
            return Err("Unsupported view version. This Longhand reads version 1.".into());
        }
        // Serde's flattened map can silently skip an unknown query key.
        // Check the exact table separately with Query's deny_unknown_fields.
        let mut query = raw.clone();
        for key in ["id", "name", "version", "chart", "interaction", "sources", "scales", "layers"] {
            query.remove(key);
        }
        for source in std::iter::once(&raw).chain(
            raw.get("sources").and_then(toml::Value::as_table).into_iter()
                .flat_map(toml::Table::values).filter_map(toml::Value::as_table)
        ) {
            if source.get("source").and_then(toml::Value::as_str) == Some("findings") {
                return Err("Edit the view to use issues and the issue column, or create a new view.".into());
            }
        }
        let _: Query = query.try_into().map_err(|e: toml::de::Error| e.to_string())?;
        let view: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        for q in std::iter::once(&view.query).chain(view.sources.values()) {
            if q.source == dataset::Source::Reviews
                && (q.columns.iter().chain(&q.group_by).any(|key| key == "pass")
                    || q.filter.iter().any(|filter| filter.field == "pass")
                    || q.expand.as_deref() == Some("pass")
                    || matches!(q.order.as_deref(), Some("pass" | "-pass"))
                    || q.measure.as_deref() == Some("count(pass)"))
            {
                return Err("Reviews has one decision per scene. Remove the pass column or create a new view.".into());
            }
        }
        if !view.sources.is_empty() && raw.contains_key("source") {
            return Err("Choose a single source or named sources.".into());
        }
        if view.sources.is_empty() && !raw.contains_key("source") {
            return Err("Choose a dataset with source or define named sources.".into());
        }
        view.check()?;
        Ok(view)
    }

    pub fn text(&self) -> Result<String, String> {
        let mut data = toml::Table::try_from(self).map_err(|e| e.to_string())?;
        if !self.sources.is_empty() {
            data.remove("source");
        }
        data.retain(|_, value| !value.as_array().is_some_and(Vec::is_empty));
        toml::to_string_pretty(&data).map_err(|e| e.to_string())
    }

    fn check(&self) -> Result<(), String> {
        if self.version != 1 || self.name.trim().is_empty() {
            return Err("Use version 1 and give the view a name.".into());
        }
        if self.sources.len() > MAX_LAYERS || self.layers.len() > MAX_LAYERS || self.scales.len() > 32 {
            return Err(format!("Use up to {MAX_LAYERS} layers and sources and 32 scales."));
        }
        for (key, scale) in &self.scales {
            if key.is_empty()
                || [scale.min, scale.max].into_iter().flatten().any(|n| !n.is_finite())
                || scale.min.zip(scale.max).is_some_and(|(min, max)| min >= max)
            {
                return Err(format!("Scale “{key}” needs a name and finite bounds with min below max."));
            }
        }
        if self.sources.is_empty() {
            if !self.layers.is_empty() || !self.scales.is_empty() {
                return Err("Layers require named sources.".into());
            }
        } else {
            let scope_only = Query { scope: self.query.scope, book: self.query.book.clone(), ..Query::default() };
            if self.query != scope_only || self.chart.is_some() || self.layers.is_empty() {
                return Err("Use a chart with one query, or named queries with layers and a shared scope.".into());
            }
            for (name, query) in &self.sources {
                if name.is_empty() || query.book.is_some() || query.scope != Scope::CurrentBook {
                    return Err(format!("Source “{name}” needs a name and must inherit the view's scope and book."));
                }
            }
        }
        Ok(())
    }

    pub fn queries(&self, current: Option<&Slug>) -> BTreeMap<String, Query> {
        let mut queries = self.sources.clone();
        if queries.is_empty() {
            let mut q = self.query.clone();
            if let Some(c) = &self.chart {
                c.group_counts(&mut q);
            }
            queries.insert("data".into(), q);
        }
        for q in queries.values_mut() {
            q.scope = self.query.scope;
            q.book.clone_from(&self.query.book);
            if q.scope == Scope::CurrentBook && q.book.is_none() {
                q.book = current.cloned();
            }
        }
        queries
    }

    pub fn preview(&self, project: &Project, current: Option<&Slug>, cancel: &AtomicBool) -> Result<Preview, String> {
        self.check()?;
        let mut tables = BTreeMap::new();
        let mut warnings = Vec::new();
        let mut remaining = MAX_ROWS;
        let order: BTreeMap<_, _> = project.structure.documents().enumerate().map(|(i, id)| (id, i)).collect();
        for (name, q) in self.queries(current) {
            cancelled(cancel)?;
            let mut table = dataset::for_view(project, &q, remaining).map_err(|e| format!("Source {name} · {e}"))?;
            remaining -= table.rows.len();
            if table.rows.is_empty() {
                warnings.push(format!("{name} has no matching rows."));
            }
            warnings.extend(table.warnings.iter().cloned());
            for row in &mut table.rows {
                row.sources
                    .sort_by_key(|l| l.scene.as_ref().and_then(|id| order.get(id)).copied().unwrap_or(usize::MAX));
            }
            tables.insert(name, table);
        }
        let mut expanded = self.clone();
        if let Some(table) = tables.get("data") {
            expanded.expose(&table.columns)?;
        }
        let graphic = layout::build(&expanded, &tables, project, &mut warnings, cancel)?;
        Ok(Preview { graphic, tables, warnings })
    }
}

fn cancelled(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) { Err("Preview cancelled.".into()) } else { Ok(()) }
}

pub fn preview_saved(
    root: &Path,
    view: &View,
    current: Option<&Slug>,
    pending: &[Slug],
    cancel: &AtomicBool,
) -> Result<Preview, String> {
    cancelled(cancel)?;
    let mut project = Project::saved_snapshot(root).map_err(|e| e.to_string())?;
    let mut notices = Vec::new();
    // Review can outlive an assessment. Show saved data in place of rejected,
    // accepted or conflicting contributions, with a warning for each omission.
    let mut plans = Vec::new();
    for id in pending {
        match project.open_record_suggestion(id.as_str()) {
            Ok(p) if project.record_suggestion_state(&p) == crate::record_suggestion::RecordSuggestionState::Current => plans.push(p),
            Ok(_) => notices.push(format!("Excluded conflicting suggestion {id}.")),
            Err(_) => notices.push(format!("RecordSuggestion {id} is no longer pending. Using saved data.")),
        }
    }
    if !plans.is_empty() {
        project.stage(&plans).map_err(|e| e.to_string())?;
        notices.push(format!("Preview includes {} unaccepted suggestions.", plans.len()));
    }
    let mut result = view.preview(&project, current, cancel)?;
    result.warnings.extend(notices);
    Ok(result)
}
