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

#[derive(Debug,PartialEq,Clone)]
pub struct StaleItem {
    pub record: RecordRef,
    pub name: String,
    pub kind: String,
    pub target: Option<BinderRef>,
    pub scenes: Vec<StaleScene>,
    pub hashes: Vec<(Slug, Option<String>, String)>,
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

#[derive(Default,Clone)]
pub struct Model {
    pub stages: HashMap<Scope, longhand_core::levels::Stage>,
    pub rows: Vec<Rc<Row>>,
    pub ignored: Vec<Rc<Row>>,
    pub problems: Vec<String>,
    pub scopes: Vec<(Scope, String)>,
    pub scope_details: HashMap<Scope,String>,
    pub previous: Option<Document>,
    pub readonly: bool,
    pub checking: Option<Checking>,
}

#[derive(Clone,PartialEq)]
pub struct Checking {
    pub done: usize,
    pub total: usize,
    pub stopped: bool,
    pub errors: Vec<String>,
}

impl Checking {
    pub fn label(&self) -> String {
        if !self.errors.is_empty() {format!("Checked {} of {} documents · {} failed",self.done,self.total,self.errors.len())}
        else if self.done==self.total && self.total==1 {"Checked 1 document".into()}
        else if self.done==self.total {format!("Checked {} documents",self.total)}
        else if self.stopped {format!("Partial · {} of {} documents",self.done,self.total)}
        else {format!("Checking {} of {} documents",self.done,self.total)}
    }
}

impl Model {
    pub fn stage(&self, scope: &Scope) -> longhand_core::levels::Stage {
        self.stages.get(scope).copied().unwrap_or_default()
    }

    pub fn groups(&self, scope: &Scope, order: Order) -> [Group; 4] {
        if order == Order::Priority && self.stage(scope) == longhand_core::levels::Stage::Proofreading {
            [Group::Spelling, Group::Grammar, Group::Feedback, Group::Stale]
        } else {
            Group::ALL
        }
    }

    pub fn open_count(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| r.group == Group::Feedback && r.summary.outcome == Outcome::Open)
            .count()
    }
}

#[derive(Debug,Clone, PartialEq, Eq, Default, Hash)]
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
    pub feedback_only: bool,
    pub import: Option<String>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    #[default]
    Open,
    Closed,
    Decided,
    All,
    Outcome(Outcome),
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Closed => "Closed",
            Self::Decided => "Decided",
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

#[derive(Debug,PartialEq,Clone)]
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
    pub linked: Option<Rc<Row>>,
    pub has_languages: bool,
    pub ignored: Option<String>,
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
            Status::Decided => matches!(s.outcome, Outcome::Accepted | Outcome::Rejected),
            Status::All => true,
            Status::Outcome(o) => o == s.outcome,
        };
        let checks_only = f.checks || matches!(f.group,Some(Group::Spelling|Group::Grammar)) || f.author.as_deref()==Some("Automatic checks");
        status
            && (self.linked.is_none() || checks_only)
            && (f.scope == Scope::Project || self.scopes.contains(&f.scope))
            && f.group.is_none_or(|g| g == self.group)
            && (!f.feedback_only || self.group == Group::Feedback)
            && (!f.checks || matches!(self.group, Group::Spelling | Group::Grammar))
            && f.kind.is_none_or(|k| self.group == Group::Feedback && k == s.kind)
            && f.issue.is_none_or(|k| self.issue == Some(k))
            && f.author.as_ref().is_none_or(|a| a == &self.author)
            && f.import.as_ref().is_none_or(|i| self.import.as_ref() == Some(i))
    }

    pub fn first_location(&self, scope: &Scope) -> Option<usize> {
        self.summary.locations.iter().position(|l| {
            self.in_scope(l, scope) && !matches!(
                l.availability,
                longhand_core::review::Availability::Missing | longhand_core::review::Availability::Unplaced | longhand_core::review::Availability::Unreadable
            )
        })
    }

    pub fn in_scope(&self, l: &longhand_core::review::Location, scope: &Scope) -> bool {
            match scope {
                Scope::Project => true,
                Scope::Codex => matches!(l.document, Document::Entry(_)),
                Scope::Document(doc) => doc == &l.document,
                Scope::Section(id) => self.sections.get(&l.document).is_some_and(|v| v.contains(id)),
            }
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
    let groups = model.groups(&f.scope, order);
    let stage = model.stage(&f.scope);
    rows.sort_by_key(|r| {
        use longhand_core::levels::Stage;
        let group = groups.iter().position(|g| *g == r.group);
        let priority = if order != Order::Priority || r.group != Group::Feedback {
            0
        } else {
            match stage {
                Stage::Plan | Stage::Revision => usize::from(r.summary.kind != Kind::Issue),
                Stage::Editing => match r.summary.kind {
                    Kind::Suggestion => 0,
                    Kind::Comment => 1,
                    Kind::Issue => 2,
                    Kind::PreviousEdit => 3,
                },
                Stage::Draft | Stage::Complete | Stage::Proofreading => 0,
            }
        };
        (group, priority)
    });
    rows
}
