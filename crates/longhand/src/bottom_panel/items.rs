//! What the Review tab lists ([`ReviewItem`]: proposals, findings, notes,
//! spelling & grammar issues, and stale records), as the workspace and editor
//! build them, and what the panel asks the workspace to do with them
//! ([`BottomPanelEvent`]).

use std::rc::Rc;

use longhand_core::Slug;
use longhand_core::diff::Diff;
use longhand_core::proposal::ProposalState;

use crate::binder::BinderRef;
use crate::inspector::StaleScene;

/// An agent's proposed change to a record, as Review lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct ProposalItem {
    pub id: String,
    /// The record's name ("Mara Voss"), or its id if it's gone.
    pub record: String,
    /// "Character", "Entity type".
    pub kind: String,
    /// "claude (agent)".
    pub author: String,
    /// `2026-12-14 10:02`.
    pub created: String,
    pub task: Option<String>,
    pub note: String,
    pub state: ProposalState,
    /// An entity type (a TOML file, diffed by line in a fixed-width font).
    pub is_type: bool,
    pub planning: bool,
    pub preview: bool,
    /// The record, if it still exists.
    pub target: Option<BinderRef>,
    /// What accepting would change, against the record as it is now.
    pub diff: Rc<Diff>,
}

/// An open story finding listed in Review.
#[derive(Debug, Clone, PartialEq)]
pub struct FindingItem {
    pub id: Slug,
    pub kind: String,
    pub summary: String,
    pub author: String,
    pub scenes: String,
    pub changed: bool,
    pub passages: Vec<(String, String)>,
}

/// An open comment or suggestion by someone other than the writer.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteItem {
    pub scene: Slug,
    pub scene_title: String,
    pub id: String,
    pub suggestion: bool,
    pub author: String,
    pub created: String,
    /// The annotated text, on one line.
    pub quote: String,
    pub body: String,
    /// A suggestion's replacement.
    pub replacement: Option<String>,
    pub replies: usize,
    /// Whether it has a place in the prose (orphans don't).
    pub placed: bool,
}

impl NoteItem {
    pub(crate) fn hint(&self) -> &'static str {
        match (self.placed, self.suggestion) {
            (true, false) => "Press Enter to open this comment in the scene.",
            (true, true) => "Press Enter to open this suggestion, then choose Apply or Reject.",
            (false, false) => "The passage is gone. Open the scene to reattach or delete this comment.",
            (false, true) => "The passage is gone. Open the scene to reattach or delete this suggestion.",
        }
    }
}

/// A spelling or grammar diagnostic in the open document.
#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticItem {
    /// Stable selection key across refreshes.
    pub key: String,
    /// Its index among the editor's diagnostics.
    pub index: usize,
    /// 1-based line in the document's prose.
    pub line: usize,
    pub kind: String,
    pub message: String,
    pub flagged: String,
}

/// A stale record: derived from scenes that changed (or were deleted) since.
#[derive(Debug, Clone, PartialEq)]
pub struct StaleItem {
    /// The record's binder id (`event:mara-arrives`), which keeps it selected.
    pub key: String,
    pub name: String,
    /// "Event", "Character".
    pub kind: String,
    /// The record, if it still exists.
    pub target: Option<BinderRef>,
    pub scenes: Vec<StaleScene>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReviewItem {
    Proposal(ProposalItem),
    Finding(FindingItem),
    Note(NoteItem),
    Diagnostic(DiagnosticItem),
    Stale(StaleItem),
}

impl ReviewItem {
    /// What keeps a row selected across refreshes.
    pub(super) fn key(&self) -> (&str, &str) {
        match self {
            Self::Proposal(p) => ("proposal", &p.id),
            Self::Finding(f) => ("@finding", f.id.as_str()),
            Self::Note(n) => (n.scene.as_str(), &n.id),
            Self::Diagnostic(d) => ("@diagnostic", &d.key),
            Self::Stale(s) => ("@stale", &s.key),
        }
    }

    /// Rows are grouped under a header per group: proposals, findings, each
    /// scene's notes, spelling & grammar, stale records.
    pub(super) fn group(&self) -> &str {
        match self {
            Self::Proposal(_) => "",
            Self::Finding(_) => "@finding",
            Self::Note(n) => n.scene.as_str(),
            Self::Diagnostic(_) => "@diagnostic",
            Self::Stale(_) => "@stale",
        }
    }
}

/// What the panel asks the workspace to do.
#[derive(Debug, Clone, PartialEq)]
pub enum BottomPanelEvent {
    /// Open what a Review row is about: a note's scene at the note, a
    /// finding, or a proposal's record.
    Activate(Box<ReviewItem>),
    SelectPlans(String),
    Accept(String),
    Reject(String),
    /// History: open a file a commit changed (relative to the project root).
    OpenFile(String),
    /// History, in Whole project: open the first file the commit changed
    /// that the app can open.
    OpenCommit(String),
    /// History's scope changed (kept in UI state).
    HistoryScopeChanged(super::HistoryScope),
}
