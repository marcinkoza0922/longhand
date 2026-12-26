//! Presentation data shared by the Issues page and the source inspector.

use crate::binder::BinderRef;
use crate::inspector::StaleScene;
use longhand_core::record_suggestion::{RecordSuggestion, RecordSuggestionState};
use longhand_core::{
    Slug,
    annotation::Annotation,
    issue::IssueKind,
    language::Diagnostic,
    review::{Document, Kind, Outcome, Summary},
    story::RecordRef,
};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Debug, Clone, PartialEq)]
pub struct ProposalItem {
    pub reviewed: Rc<RecordSuggestion>,
    pub record: String,
    pub kind: String,
    pub author: String,
    pub created: String,
    pub task: Option<String>,
    pub note: String,
    pub state: RecordSuggestionState,
    pub is_type: bool,
    pub planning: bool,
    pub preview: bool,
    pub target: Option<BinderRef>,
}

#[derive(Debug,PartialEq)]
pub struct StaleItem {
    pub record: RecordRef,
    pub name: String,
    pub kind: String,
    pub target: Option<BinderRef>,
    pub scenes: Vec<StaleScene>,
}

#[derive(Debug,Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Feedback,
    Stale,
    Spelling,
    Grammar,
}

impl Group {
    pub const ALL: [Self; 4] = [Self::Feedback, Self::Stale, Self::Spelling, Self::Grammar];
    pub fn label(self) -> &'static str {
        match self {
            Self::Feedback => "Feedback",
            Self::Stale => "Stale records",
            Self::Spelling => "Spelling",
            Self::Grammar => "Grammar",
        }
    }
}

#[derive(Default)]
pub struct Model {
    pub rows: Vec<Rc<Row>>,
    pub problems: Vec<String>,
    pub scopes: Vec<(Scope, String)>,
    pub previous: Option<Document>,
    pub readonly: bool,
}

impl Model {
    pub fn open_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.group == Group::Feedback && r.summary.outcome == Outcome::Open)
            .count()
    }
}

#[derive(Debug,Clone, PartialEq, Eq, Default)]
pub enum Scope {
    #[default]
    Project,
    Codex,
    Section(Slug),
    Document(Document),
}

#[derive(Default)]
pub struct Filters {
    pub scope: Scope,
    pub kind: Option<Kind>,
    pub issue: Option<IssueKind>,
    pub author: Option<String>,
    pub status: Status,
    pub group: Option<Group>,
    pub checks: bool,
    pub import: Option<String>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    #[default]
    Open,
    Closed,
    All,
    Outcome(Outcome),
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Closed => "Closed",
            Self::All => "All",
            Self::Outcome(outcome) => outcome_label(outcome),
        }
    }
}

pub fn outcome_label(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Open => "Open",
        Outcome::Resolved => "Resolved",
        Outcome::Dismissed => "Dismissed",
        Outcome::Accepted => "Accepted",
        Outcome::Rejected => "Rejected",
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    #[default]
    Priority,
    Reading,
    Newest,
}

impl Order {
    pub fn label(self) -> &'static str {
        match self {
            Self::Priority => "Stage priority",
            Self::Reading => "Reading order",
            Self::Newest => "Newest first",
        }
    }
}

#[derive(Debug,PartialEq)]
pub struct Row {
    pub summary: Summary,
    pub group: Group,
    pub kind: String,
    pub author: String,
    pub source: String,
    pub title: String,
    pub search: String,
    pub scopes: Vec<Scope>,
    pub order: (usize, usize),
    pub labels: Vec<String>,
    pub issue: Option<IssueKind>,
    pub note: Option<Annotation>,
    pub proposal: Option<ProposalItem>,
    pub diagnostic: Option<Diagnostic>,
    pub stale: Option<StaleItem>,
    pub discussion: Vec<(String, String)>,
    pub evidence: Vec<String>,
    pub import: Option<String>,
    pub sections: HashMap<Document, Vec<Slug>>,
}

impl Row {
    pub fn matches(&self, f: &Filters) -> bool {
        let s = &self.summary;
        let open = s.outcome == Outcome::Open;
        let status = match f.status {
            Status::Open => open,
            Status::Closed => !open,
            Status::All => true,
            Status::Outcome(o) => o == s.outcome,
        };
        status
            && (f.scope == Scope::Project || self.scopes.contains(&f.scope))
            && f.group.is_none_or(|g| g == self.group)
            && (!f.checks || matches!(self.group, Group::Spelling | Group::Grammar))
            && f.kind.is_none_or(|k| self.group == Group::Feedback && k == s.kind)
            && f.issue.is_none_or(|k| self.issue == Some(k))
            && f.author.as_ref().is_none_or(|a| a == &self.author)
            && f.import.as_ref().is_none_or(|i| self.import.as_ref() == Some(i))
    }

    pub fn first_location(&self, scope: &Scope) -> Option<usize> {
        self.summary.locations.iter().position(|l| {
            let fits = match scope {
                Scope::Project => true,
                Scope::Codex => matches!(l.document, Document::Entry(_)),
                Scope::Document(doc) => doc == &l.document,
                Scope::Section(id) => self.sections.get(&l.document).is_some_and(|v| v.contains(id)),
            };
            fits && !matches!(
                l.availability,
                longhand_core::review::Availability::Missing | longhand_core::review::Availability::Unplaced
            )
        })
    }
}

pub fn filtered(model: &Model, f: &Filters, order: Order, search: &str) -> Vec<Rc<Row>> {
    if !model.scopes.iter().any(|(scope, _)| scope == &f.scope) {
        return Vec::new();
    }
    let mut rows: Vec<_> = model.rows.iter().filter(|row| row.matches(f)).cloned().collect();
    rows.sort_by_key(|row| (row.order, format!("{:?}", row.summary.key)));
    if order == Order::Newest {
        rows.sort_by(|a, b| b.summary.created.cmp(&a.summary.created));
    }
    if !search.is_empty() {
        rows = crate::fuzzy::rank(search, rows.iter().map(|r| r.search.as_str()))
            .into_iter()
            .filter_map(|rank| rows.get(rank.index).cloned())
            .collect();
    }
    rows.sort_by_key(|r| r.group);
    rows
}
