//! Typed review identities, source locations and shared decision policy.

use std::ops::Range;

use crate::annotation::Anchor;
use crate::{Slug, record_suggestion};
use serde::{Deserialize, Serialize};

pub const ENTRY_ANNOTATIONS_DIR: &str = "entry-annotations";
pub(crate) const EVIDENCE_KEYS: &[&str] = &["slot", "key", "observed", "absent", "digest"];

#[derive(Debug, Clone, PartialEq, Eq, Hash,PartialOrd,Ord)]
pub enum Document {
    Scene(Slug),
    Entry(Slug),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReviewKey {
    Scene(Slug, String),
    Entry(Slug, String),
    Issue(Slug),
    Record(String),
    Language { document: Document, slot: TextSlot, rule: String, range: Range<usize>, revision: String },
    Stale(crate::story::RecordRef),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash,PartialOrd,Ord,serde::Serialize,serde::Deserialize)]
pub enum TextSlot {
    Notes,
    Field(String),
}

/// Byte ranges refer to the saved source of this exact slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Scene(Slug, Range<usize>),
    Entry(Slug),
    Field(Slug, String),
    EntryText(Slug, TextSlot, Range<usize>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "slot", rename_all = "lowercase")]
pub enum EntryEvidence {
    Entry {
        digest: String,
    },
    Field {
        key: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        observed: Option<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        absent: bool,
    },
    Notes,
}

impl EntryEvidence {
    pub fn slot(&self) -> Option<TextSlot> {
        match self {
            Self::Notes => Some(TextSlot::Notes),
            Self::Field { key, observed: None, absent: false } => Some(TextSlot::Field(key.clone())),
            Self::Entry { .. } | Self::Field { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntryLocation {
    pub id: Slug,
    pub entry: Slug,
    #[serde(flatten)]
    pub evidence: EntryEvidence,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Anchor>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(flatten)]
    pub extra: toml::Table,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub id: String,
    pub author: String,
    pub created: String,
    pub body: String,
    #[serde(flatten)]
    pub extra: toml::Table,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Comment,
    Suggestion,
    Issue,
    PreviousEdit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Open,
    Resolved,
    Dismissed,
    Accepted,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Current,
    Changed,
    Unplaced,
    Missing,
    Unreadable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub id: Option<Slug>,
    pub document: Document,
    pub field: Option<String>,
    pub range: Option<Range<usize>>,
    pub excerpt: String,
    pub availability: Availability,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Summary {
    pub key: ReviewKey,
    pub kind: Kind,
    pub outcome: Outcome,
    pub author: String,
    pub created: String,
    pub decided_at: Option<String>,
    pub title: String,
    pub excerpt: String,
    pub locations: Vec<Location>,
    pub issue: Option<Slug>,
    pub uncertain: bool,
    pub replies: usize,
    pub record: Option<record_suggestion::Target>,
    pub availability: Availability,
}

impl Summary {
    pub fn can_accept(&self) -> bool {
        self.kind == Kind::Suggestion && self.outcome == Outcome::Open && self.availability == Availability::Current
    }

    pub fn can_reject(&self) -> bool {
        self.kind == Kind::Suggestion && self.outcome == Outcome::Open && self.availability != Availability::Unreadable
    }

    pub fn can_reply(&self) -> bool {
        matches!(self.kind, Kind::Comment | Kind::Issue)
            && self.outcome == Outcome::Open
            && self.availability != Availability::Unreadable
    }
}

#[cfg(test)]
#[path = "review_tests.rs"]
mod tests;
