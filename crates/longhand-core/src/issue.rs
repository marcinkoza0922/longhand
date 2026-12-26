//! Findings (`issues/<id>.toml`): plot holes, loose ends, contradictions
//! and other problems an agent or the writer found in the story, each with
//! the passages involved and never a fix
//! (`docs/design/ui/views/findings.md`).
//!
//! A passage is anchored in its scene as an annotation is ([`Anchor`]), by
//! the same attaching code. In memory a finding is a [`PlacedIssue`]: the
//! record, with each passage's quote kept to the prose as last saved, and
//! where each passage is, or `None` for an orphan. [`ScenePassage`] is one
//! passage as the editor holds it while its scene is being written.

use std::fmt;
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::Slug;
use crate::annotation::{self, Anchor, now_rfc3339};
use crate::story::RecordRef;

pub const ISSUES_DIR: &str = "issues";

/// The longest summary an agent may write, in characters: what is wrong,
/// not an essay on it.
pub const MAX_SUMMARY: usize = 400;

/// What sort of problem a finding is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IssueKind {
    /// Two passages, or a passage and a record, can't both be true.
    Contradiction,
    /// An event the story's own logic doesn't allow.
    PlotHole,
    /// Something set up and never paid off.
    LooseEnd,
    /// Something that happens without a cause the reader is given.
    Unexplained,
    /// A detail that drifts: a name, an eye color, an injury, a date.
    Continuity,
    Other,
}

impl IssueKind {
    pub const ALL: [IssueKind; 6] =
        [Self::Contradiction, Self::PlotHole, Self::LooseEnd, Self::Unexplained, Self::Continuity, Self::Other];

    /// As written in files: `plot-hole`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Contradiction => "contradiction",
            Self::PlotHole => "plot-hole",
            Self::LooseEnd => "loose-end",
            Self::Unexplained => "unexplained",
            Self::Continuity => "continuity",
            Self::Other => "other",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Contradiction => "Contradiction",
            Self::PlotHole => "Plot hole",
            Self::LooseEnd => "Loose end",
            Self::Unexplained => "Unexplained",
            Self::Continuity => "Continuity",
            Self::Other => "Other",
        }
    }

    /// What the kind means, for a picker and for agents.
    pub fn meaning(self) -> &'static str {
        match self {
            Self::Contradiction => "two passages, or a passage and an entry, event or fact, can't both be true",
            Self::PlotHole => "an event the story's own logic doesn't allow",
            Self::LooseEnd => "something set up and never paid off",
            Self::Unexplained => "something that happens without a cause the reader is given",
            Self::Continuity => "a detail that drifts: a name, an eye color, an injury, a date",
            Self::Other => "any other problem in the story",
        }
    }
}

impl fmt::Display for IssueKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

/// What the writer decided about a finding.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IssueStatus {
    #[default]
    Open,
    /// Not a problem, or not one the writer will act on; agents don't raise
    /// it again while its passages stay as they are.
    Dismissed,
    Resolved,
}

impl IssueStatus {
    pub const ALL: [IssueStatus; 3] = [Self::Open, Self::Dismissed, Self::Resolved];

    pub fn key(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Dismissed => "dismissed",
            Self::Resolved => "resolved",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Dismissed => "Dismissed",
            Self::Resolved => "Resolved",
        }
    }

    pub fn is_open(self) -> bool {
        self == Self::Open
    }
}

/// `issues/<id>.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Issue {
    pub id: Slug,
    pub kind: IssueKind,
    /// What is wrong.
    pub summary: String,
    #[serde(default)]
    pub status: IssueStatus,
    /// Why the writer dismissed it, if they said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// When the status last changed: RFC 3339, UTC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_changed: Option<String>,
    /// The revision pass that resolved or dismissed this finding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_pass: Option<Slug>,
    /// `human` or `agent:<name>`, as for annotations.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub created: String,
    /// Records involved, as binder ids: `event:mara-arrives`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub records: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub uncertain: bool,
    /// At least one; tables, so last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passages: Vec<Passage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<crate::review::EntryLocation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replies: Vec<crate::review::Reply>,
    /// Keys this version doesn't know, kept so they survive a save.
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// One `[[passages]]` of a finding: text in a scene, and what it
/// contributes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    /// Stable within the issue, including when its scene or position changes.
    pub id: Slug,
    pub scene: Slug,
    /// The text as the scene has it now; for an orphan, as it last was.
    pub quote: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prefix: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub suffix: String,
    /// Byte offset of the quote in the prose when last saved.
    #[serde(default)]
    pub hint: usize,
    /// The quote as it was when the finding was made; never rewritten.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub found: String,
    /// The quote as it was when the writer dismissed the finding, if it
    /// wasn't `found` any more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dismissed_as: Option<String>,
    /// What the passage contributes to the problem.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(flatten)]
    pub extra: toml::Table,
}

impl Passage {
    /// A passage at `range` of `prose`, `scene`'s text.
    pub fn new(scene: Slug, prose: &str, range: Range<usize>, note: &str) -> Self {
        let anchor = Anchor::new(prose, range);
        Self {
            id: Slug::new(format!("loc-{}", uuid::Uuid::new_v4().simple())).expect("a UUID is a valid location id"),
            scene,
            found: anchor.quote.clone(),
            quote: anchor.quote,
            prefix: anchor.prefix,
            suffix: anchor.suffix,
            hint: anchor.hint,
            dismissed_as: None,
            note: note.trim().to_owned(),
            extra: toml::Table::new(),
        }
    }

    fn anchor(&self) -> Anchor {
        Anchor {
            quote: self.quote.clone(),
            prefix: self.prefix.clone(),
            suffix: self.suffix.clone(),
            hint: self.hint,
            extra: serde_json::Map::new(),
        }
    }

    /// Where the passage is in `prose`, as annotations attach.
    pub fn locate(&self, prose: &str) -> Option<Range<usize>> {
        self.anchor().locate(prose)
    }

    /// Rewrite the anchor for `range` of `prose`; `found` stays.
    fn set_anchor(&mut self, prose: &str, range: &Range<usize>) {
        let anchor = Anchor::new(prose, range.clone());
        self.quote = anchor.quote;
        self.prefix = anchor.prefix;
        self.suffix = anchor.suffix;
        self.hint = anchor.hint;
    }
}

impl Issue {
    /// An open finding made now.
    pub fn new(id: Slug, kind: IssueKind, summary: &str, author: impl Into<String>, passages: Vec<Passage>) -> Self {
        Self {
            id,
            kind,
            summary: summary.trim().to_owned(),
            status: IssueStatus::Open,
            reason: None,
            status_changed: None,
            status_pass: None,
            author: author.into(),
            created: now_rfc3339(),
            records: Vec::new(),
            evidence: Vec::new(),
            uncertain: false,
            passages,
            entries: Vec::new(),
            replies: Vec::new(),
            extra: toml::Table::new(),
        }
    }

    /// Change the status, now. Dismissing keeps `reason` and what each
    /// passage said, so that the finding may be raised again once that
    /// changes; any other status drops both.
    pub fn set_status(&mut self, status: IssueStatus, reason: Option<&str>) {
        self.decide(status, reason, None, jiff::Timestamp::now());
    }

    pub(crate) fn decide(&mut self, status: IssueStatus, reason: Option<&str>, pass: Option<&Slug>, at: jiff::Timestamp) {
        if self.status != status {
            self.status_changed = (!status.is_open()).then(|| crate::stats::to_second(at).to_string());
            self.status_pass = if status.is_open() { None } else { pass.cloned() };
        }
        self.status = status;
        let dismissed = status == IssueStatus::Dismissed;
        self.reason = reason.map(str::trim).filter(|r| dismissed && !r.is_empty()).map(str::to_owned);
        for passage in &mut self.passages {
            passage.dismissed_as = (dismissed && passage.quote != passage.found).then(|| passage.quote.clone());
        }
    }

    /// The records it names that are well formed, in order.
    pub fn record_refs(&self) -> impl Iterator<Item = RecordRef> {
        self.records.iter().filter_map(|r| RecordRef::parse_key(r))
    }

    /// The file's text.
    pub fn to_toml(&self) -> crate::Result<String> {
        toml::to_string(self).map_err(|e| crate::Error::serialize("finding", e))
    }

    /// Parse a finding's file. Its id must be the file's name, `id`.
    pub fn parse(text: &str, id: &Slug) -> Result<Self, String> {
        let mut finding: Self = toml::from_str(text).map_err(|e| e.to_string())?;
        for location in &mut finding.entries {
            location.extra.retain(|key, _| !crate::review::EVIDENCE_KEYS.contains(&key));
        }
        if &finding.id != id {
            return Err(format!("id {} doesn't match the file name; file skipped until they match", finding.id));
        }
        finding.validate()?;
        Ok(finding)
    }
}

/// What a new finding's id is made from: the first words of its summary.
pub fn id_base(summary: &str) -> Slug {
    const LONG_ENOUGH: usize = 32;
    let mut words = String::new();
    for word in summary.split_whitespace() {
        if words.len() >= LONG_ENOUGH {
            break;
        }
        words.push_str(word);
        words.push(' ');
    }
    Slug::from_title(&words).unwrap_or_else(|| Slug::new("finding").expect("valid"))
}

/// A finding and where its passages are.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedIssue {
    finding: Issue,
    /// Index-aligned with the passages: the range in the scene's prose as
    /// last loaded or saved, `None` for an orphan.
    ranges: Vec<Option<Range<usize>>>,
}

impl PlacedIssue {
    pub(crate) fn new(finding: Issue) -> Self {
        let ranges = vec![None; finding.passages.len()];
        Self { finding, ranges }
    }

    pub fn finding(&self) -> &Issue {
        &self.finding
    }

    /// Every passage with its range, in file order.
    pub fn passages(&self) -> impl Iterator<Item = (&Passage, Option<&Range<usize>>)> {
        self.finding.passages.iter().zip(self.ranges.iter().map(Option::as_ref))
    }

    /// Where passage `ix` is.
    pub fn range(&self, ix: usize) -> Option<&Range<usize>> {
        self.ranges.get(ix)?.as_ref()
    }

    /// Whether passage `ix` changed since the finding was made: its text
    /// differs, or it has no place any more.
    pub fn passage_changed(&self, ix: usize) -> bool {
        let Some(passage) = self.finding.passages.get(ix) else { return false };
        self.range(ix).is_none() || (!passage.found.is_empty() && passage.quote != passage.found)
    }

    /// Whether any passage changed: the writer may have fixed the problem.
    pub fn changed(&self) -> bool {
        (0..self.finding.passages.len()).any(|ix| self.passage_changed(ix))
    }

    /// Whether passage `ix` still says what it said when the finding was
    /// dismissed.
    pub fn same_as_dismissed(&self, ix: usize) -> bool {
        let Some(passage) = self.finding.passages.get(ix) else { return false };
        let then = passage.dismissed_as.as_ref().unwrap_or(&passage.found);
        self.range(ix).is_some() && (then.is_empty() || &passage.quote == then)
    }

    /// Place the passages in `scene` from its prose (`None`: the scene is
    /// gone, so they're orphaned), rewriting the anchors of the placed ones.
    pub(crate) fn place(&mut self, scene: &Slug, prose: Option<&str>) {
        for (passage, slot) in self.finding.passages.iter_mut().zip(&mut self.ranges) {
            if &passage.scene != scene {
                continue;
            }
            *slot = prose.and_then(|prose| passage.locate(prose));
            if let (Some(range), Some(prose)) = (&*slot, prose) {
                passage.set_anchor(prose, range);
            }
        }
    }

    /// Put passage `ix` at `range` of `prose`, its scene's.
    pub(crate) fn place_at(&mut self, ix: usize, prose: &str, range: Range<usize>) {
        if prose.get(range.clone()).is_none() {
            return;
        }
        if let Some((passage, slot)) = self.finding.passages.get_mut(ix).zip(self.ranges.get_mut(ix)) {
            passage.set_anchor(prose, &range);
            *slot = Some(range);
        }
    }

    /// Change the record. The passages stay as many, in the same order
    /// ([`Self::push`] and [`Self::remove`] change them).
    pub(crate) fn edit(&mut self, edit: impl FnOnce(&mut Issue)) {
        edit(&mut self.finding);
        debug_assert_eq!(self.finding.passages.len(), self.ranges.len(), "a range for every passage");
    }

    /// Add a passage, which is at `range` of its scene's prose.
    pub(crate) fn push(&mut self, passage: Passage, range: Range<usize>) {
        self.finding.passages.push(passage);
        self.ranges.push(Some(range));
    }

    /// Take passage `ix` out.
    pub(crate) fn remove(&mut self, ix: usize) {
        if ix < self.finding.passages.len() {
            self.finding.passages.remove(ix);
            self.ranges.remove(ix);
        }
    }

    /// Put passage `ix` where `new` is: its scene and anchor change, its
    /// `found` and note stay.
    pub(crate) fn move_to(&mut self, ix: usize, new: Passage, range: Range<usize>) {
        if let Some((passage, slot)) = self.finding.passages.get_mut(ix).zip(self.ranges.get_mut(ix)) {
            passage.scene = new.scene;
            passage.quote = new.quote;
            passage.prefix = new.prefix;
            passage.suffix = new.suffix;
            passage.hint = new.hint;
            *slot = Some(range);
        }
    }

    /// Move passage `ix` to `scene`, whose prose is `prose`, to `range` of it
    /// or, as an orphan, nowhere.
    pub(crate) fn move_to_scene(&mut self, ix: usize, scene: &Slug, prose: &str, range: Option<Range<usize>>) {
        if let Some((passage, slot)) = self.finding.passages.get_mut(ix).zip(self.ranges.get_mut(ix)) {
            passage.scene = scene.clone();
            *slot = range.filter(|range| prose.get(range.clone()).is_some());
            if let Some(range) = slot {
                passage.set_anchor(prose, range);
            }
        }
    }

    /// The passages in `scene`, for its editor.
    pub fn in_scene(&self, scene: &Slug) -> impl Iterator<Item = ScenePassage> {
        self.passages().enumerate().filter(move |(_, (p, _))| &p.scene == scene).map(|(ix, (p, range))| ScenePassage {
            finding: self.finding.id.clone(),
            passage: ix,
            found: p.found.clone(),
            range: range.cloned(),
        })
    }
}

/// A finding's passage in one scene, with its range in that scene's text:
/// what an editor holds and moves as the writer types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScenePassage {
    pub finding: Slug,
    /// Its place among the finding's passages.
    pub passage: usize,
    /// The passage's `found`, to tell it from another that took its place.
    pub found: String,
    pub range: Option<Range<usize>>,
}

impl ScenePassage {
    /// Whether this is the same passage as `other`, wherever each is.
    pub fn is_same(&self, other: &Self) -> bool {
        self.finding == other.finding && self.passage == other.passage && self.found == other.found
    }

    /// `edit` (bytes before the edit) was replaced by `new_len` bytes: the
    /// range follows as an annotation's does
    /// ([`annotation::SceneAnnotations::apply_edit`]).
    pub fn apply_edit(&mut self, edit: &Range<usize>, new_len: usize) {
        self.range = self.range.take().and_then(|r| annotation::edited(r, edit, new_len));
    }
}


#[cfg(test)]
mod tests;
mod records;
mod validation;
pub(crate) use validation::merge_replies;
