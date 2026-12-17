//! What the Review tab lists ([`ReviewItem`]: proposals, notes, stale
//! records), as the workspace builds them, and what the panel asks the
//! workspace to do with them ([`BottomPanelEvent`]).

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
    Note(NoteItem),
    Stale(StaleItem),
}

impl ReviewItem {
    /// What keeps a row selected across refreshes.
    pub(super) fn key(&self) -> (&str, &str) {
        match self {
            Self::Proposal(p) => ("proposal", &p.id),
            Self::Note(n) => (n.scene.as_str(), &n.id),
            Self::Stale(s) => ("@stale", &s.key),
        }
    }

    /// Rows are grouped under a header per group: proposals, each scene's
    /// notes, stale records.
    pub(super) fn group(&self) -> &str {
        match self {
            Self::Proposal(_) => "",
            Self::Note(n) => n.scene.as_str(),
            Self::Stale(_) => "@stale",
        }
    }
}

/// What the panel asks the workspace to do.
#[derive(Debug, Clone, PartialEq)]
pub enum BottomPanelEvent {
    /// Open what a Review row is about: a note's scene at the note, a
    /// proposal's record.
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
