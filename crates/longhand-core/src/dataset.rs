//! Read-only, revision-labelled manuscript tables shared by the app and MCP.
//! A query always starts from the unfiltered book, including all positions.

use std::collections::BTreeMap;
use std::ops::Range;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Project, Slug};

mod catalogue;
mod evaluate;
mod rows;
mod story;
#[cfg(test)]
mod tests;

pub use catalogue::{Column, Description, Type, describe};

const MAX_ROWS: usize = 100_000;
pub const MAX_PAGE: usize = 200;
pub const MAX_COLUMNS: usize = 64;

/// Load in the background without writing a file, even for the first query.
pub fn preview_saved(root: &std::path::Path, request: &Query, page: &Page)
    -> (Vec<Column>, Result<Table, String>)
{
    let project = match Project::saved_snapshot(root) {
        Ok(project) => project,
        Err(e) => return (Vec::new(), Err(e.to_string())),
    };
    let columns = describe(&project, request.source, request.level.as_ref(), request.entry_type.as_ref())
        .map(|s| s.columns).unwrap_or_default();
    (columns, query(&project, request, page))
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    #[default]
    Scenes,
    Sections,
    Codex,
    Mentions,
    Events,
    Threads,
    Knowledge,
    Issues,
    Sessions,
    Reviews,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    #[default]
    CurrentBook,
    Project,
    Unplaced,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Query {
    pub source: Source,
    pub scope: Scope,
    pub book: Option<Slug>,
    /// Limit Sections or Codex to this level or type and include its custom columns.
    pub level: Option<Slug>,
    pub entry_type: Option<Slug>,
    pub columns: Vec<String>,
    pub filter: Vec<Condition>,
    pub expand: Option<String>,
    pub group_by: Vec<String>,
    pub measure: Option<String>,
    /// "manuscript", a column, or a column prefixed with "-" for descending.
    pub order: Option<String>,
    pub window: Option<usize>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub field: String,
    pub op: Op,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub value: Value,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Contains,
    Missing,
    Present,
}

/// Both result rows and their contributing records have independent pages.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Page {
    pub offset: usize,
    pub limit: usize,
    pub source_offset: usize,
    pub source_limit: usize,
    /// Set when fetching another page to reject a changed draft.
    pub revision: Option<String>,
}

impl Default for Page {
    fn default() -> Self {
        Self { offset: 0, limit: 50, source_offset: 0, source_limit: 20, revision: None }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Link {
    pub id: String,
    /// The source document's ID, independent of its section ID and the row ID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene: Option<Slug>,
    /// For an occurrence, the UTF-8 byte range in the document's prose.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passage: Option<Range<usize>>,
    /// Refuse stale offsets in a live editor. MCP clients use the table revision.
    #[serde(skip)]
    prose: Option<blake3::Hash>,
}

impl Link {
    fn record(id: impl ToString) -> Self {
        Self { id: id.to_string(), scene: None, passage: None, prose: None }
    }

    fn document(id: impl ToString, document_id: &Slug, at: Option<(Range<usize>, blake3::Hash)>) -> Self {
        let (passage, prose) = at.unzip();
        Self { id: id.to_string(), scene: Some(document_id.clone()), passage, prose }
    }

    pub fn current(&self, text: &str) -> bool {
        self.prose.is_none_or(|hash| hash == blake3::hash(text.as_bytes()))
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Table {
    pub revision: String,
    pub source: Source,
    pub scope: Scope,
    pub book: Option<Slug>,
    pub columns: Vec<Column>,
    pub matched: usize,
    pub total_rows: usize,
    pub rows: Vec<Row>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Row {
    pub values: BTreeMap<String, Value>,
    pub source_count: usize,
    pub sources: Vec<Link>,
}

#[derive(Clone, Serialize)]
struct Record {
    link: Link,
    values: Value,
}

impl Record {
    fn get(&self, key: &str) -> &Value {
        self.values.get(key).unwrap_or(&Value::Null)
    }
}

#[derive(Default)]
struct Input {
    rows: Vec<Record>,
    warnings: Vec<String>,
}

impl Input {
    fn add(&mut self, link: Link, values: Value) -> Result<(), String> {
        if self.rows.len() >= MAX_ROWS {
            return Err(format!("More than {MAX_ROWS} source rows. Choose a smaller scope."));
        }
        self.rows.push(Record { link, values });
        Ok(())
    }
}

/// Execute against a borrowed saved snapshot. No query can run code or modify the project.
pub fn query(project: &Project, request: &Query, page: &Page) -> Result<Table, String> {
    execute(project, request, page, None)
}

/// Graphics need a complete result, with a separate budget for retained links.
/// This never changes the public paging limits for ordinary queries.
pub(crate) fn for_view(project: &Project, request: &Query, limit: usize) -> Result<Table, String> {
    execute(project, request, &Page::default(), Some(limit))
}

fn execute(project: &Project, request: &Query, page: &Page, limit: Option<usize>) -> Result<Table, String> {
    let schema = describe(project, request.source, request.level.as_ref(), request.entry_type.as_ref())?;
    let plan = evaluate::Plan::validate(project, request, page, schema)?;
    let input = rows::collect(project, request)?;
    let mut hash = blake3::Hasher::new();
    hash.update(project.manifest.id.as_bytes());
    for (id, scene) in project.documents() {
        hash.update(id.as_str().as_bytes());
        hash.update(blake3::hash(scene.prose().as_bytes()).as_bytes());
    }
    hash.update(&serde_json::to_vec(&(&project.structure, &plan.schema)).map_err(|e| e.to_string())?);
    for record in &input.rows {
        hash.update(&serde_json::to_vec(record).map_err(|e| e.to_string())?);
    }
    let revision = hash.finalize().to_hex().to_string();
    if page.revision.as_ref().is_some_and(|r| r != &revision) {
        return Err("The draft changed. Run the query again from the first page.".into());
    }
    if let Some(limit) = limit {
        let mut page = page.clone();
        page.limit = limit + 1;
        // Limit the sum of all source links, including overlapping running windows.
        page.source_limit = if request.measure.as_ref().is_some_and(|m|
            m.starts_with("moving_average(") || m.starts_with("cumulative_sum(")) {
            MAX_ROWS / limit.max(1)
        } else { MAX_ROWS };
        let table = plan.run(project, input, request, &page, revision)?;
        if table.total_rows > limit {
            return Err(format!("View exceeds {limit} rows. Filter the source or group its rows."));
        }
        if table.rows.iter().any(|r| r.source_count != r.sources.len()) {
            return Err(format!("Running calculation exceeds {} links per row. Use a smaller window or Explore Manuscript Datasets.", page.source_limit));
        }
        return Ok(table);
    }
    plan.run(project, input, request, page, revision)
}
