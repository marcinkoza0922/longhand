//! One annotation as a line of the file stores it: its kind, status and
//! anchor, and the timestamp it's made with. The scene's set of them, and
//! where each sits in the prose, is `SceneAnnotations` in the parent.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use super::CONTEXT_BYTES;
use crate::Slug;
use crate::num::LossyFrom;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// A margin note; may start a thread of replies.
    Comment,
    /// A proposed replacement for the anchored text.
    Suggestion,
    /// A manual entity link.
    Link,
    /// Suppresses automatic links in the anchored text.
    NoLink,
    /// A revision-pass mark (milestone 7).
    Revision,
    /// A reminder at the writer's cursor.
    NextTime,
    /// A passage set aside from the draft.
    Cut,
    /// A named copy of a scene's prose.
    SceneVersion,
    /// Private highlight shared by scenes and Continuous draft.
    ReaderHighlight,
    /// Draft text marked as still to be written or checked (included in collation).
    Todo,
    /// Draft text marked as provisional wording or placeholder (included in collation).
    Provisional,
    /// A kind this version doesn't know; kept as written.
    #[serde(untagged)]
    Other(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    #[default]
    Open,
    /// A comment thread that's been dealt with.
    Resolved,
    /// A suggestion whose replacement was applied.
    Applied,
    /// A suggestion the writer turned down.
    Rejected,
}

impl Status {
    pub fn is_open(&self) -> bool {
        *self == Self::Open
    }
}

/// Where an annotation sits, as a W3C-style text-quote selector.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Anchor {
    /// The annotated text, exactly as in the prose.
    pub quote: String,
    /// Up to [`CONTEXT_BYTES`] of prose before the quote (on a char boundary).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prefix: String,
    /// Up to [`CONTEXT_BYTES`] of prose after the quote.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub suffix: String,
    /// Byte offset of the quote in the prose when last saved.
    #[serde(default)]
    pub hint: usize,
    /// Keys this version doesn't know, kept so they survive a save.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Anchor {
    /// The anchor for `range` of `prose`. `range` should be on char
    /// boundaries; any part that isn't (a stale range) is left empty.
    pub fn new(prose: &str, range: Range<usize>) -> Self {
        let before = prose.ceil_char_boundary(range.start.saturating_sub(CONTEXT_BYTES));
        let after = prose.floor_char_boundary(range.end.saturating_add(CONTEXT_BYTES));
        let part = |r: Range<usize>| prose.get(r).unwrap_or_default().to_owned();
        Self {
            quote: part(range.clone()),
            prefix: part(before..range.start),
            suffix: part(range.end..after),
            hint: range.start,
            extra: serde_json::Map::new(),
        }
    }

    /// Point `anchor` at `range` of `prose`, keeping any unknown keys it
    /// has. Does nothing if `range` isn't a valid range of `prose`.
    pub(super) fn set(anchor: &mut Option<Anchor>, prose: &str, range: &Range<usize>) {
        if prose.get(range.clone()).is_none() {
            return;
        }
        let extra = anchor.take().map(|a| a.extra).unwrap_or_default();
        *anchor = Some(Anchor { extra, ..Anchor::new(prose, range.clone()) });
    }
}

/// One line of an annotations file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Annotation {
    /// Short random hex, unique within its file ([`SceneAnnotations::new_id`]).
    pub id: String,
    pub kind: Kind,
    /// [`AUTHOR_HUMAN`], [`AUTHOR_HARPER`] or `agent:<name>`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// When it was made: RFC 3339, UTC ([`now_rfc3339`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub created: String,
    /// `None` for a reply, which shares its thread's anchor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<Anchor>,
    /// The text offered for replacement, before the live anchor moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected: Option<Anchor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<Slug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_at: Option<String>,
    #[serde(default, flatten)]
    pub entry: Option<crate::review::EntryEvidence>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    /// For a suggestion, the proposed text. For a cut, the delimiters
    /// and whitespace left at its point by the formatted deletion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<String>,
    /// For a link: the entity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Slug>,
    /// For a link: optional Codex field key (e.g. `"first_name"`, `"born"`).
    /// `None` links to the entry as a whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// For a link to a list field such as `aliases`: the specific item value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_value: Option<String>,
    /// For a reply: the id of the comment that starts the thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<String>,
    /// For a revision mark: the id of its pass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<String>,
    /// For a revision mark, the text before the pass touched it. For a cut
    /// or a scene version, the exact source to put back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original: Option<String>,
    #[serde(default, skip_serializing_if = "Status::is_open")]
    pub status: Status,
    /// Keys this version doesn't know, kept so they survive a save.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Annotation {
    /// A new annotation of `kind` by `author`, created now, with a
    /// placeholder id ([`SceneAnnotations::add`] assigns the real one).
    pub fn new(kind: Kind, author: impl Into<String>) -> Self {
        Self {
            id: String::new(),
            kind,
            author: author.into(),
            created: now_rfc3339(),
            anchor: None,
            expected: None,
            issue: None,
            decided_at: None,
            entry: None,
            body: String::new(),
            replacement: None,
            target: None,
            field: None,
            field_value: None,
            reply_to: None,
            pass: None,
            original: None,
            status: Status::Open,
            extra: serde_json::Map::new(),
        }
    }

    pub fn is_reply(&self) -> bool {
        self.reply_to.is_some()
    }

    /// Shown with the scene, outside comment lists and the agent's tools.
    pub fn is_writing_aid(&self) -> bool {
        matches!(self.kind, Kind::NextTime | Kind::Cut | Kind::SceneVersion | Kind::ReaderHighlight)
    }

    pub fn is_cut(&self) -> bool {
        matches!(self.kind, Kind::Cut | Kind::SceneVersion)
    }

    /// Draft text marked as TODO or provisional: stays in the prose and
    /// appears in the collated manuscript, flagged with a warning.
    pub fn is_draft_mark(&self) -> bool {
        matches!(self.kind, Kind::Todo | Kind::Provisional)
    }
}

/// The current time as RFC 3339 in UTC, to the second
/// (`2026-12-13T10:02:00Z`).
pub fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::lossy_from(d.as_secs()));
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}
