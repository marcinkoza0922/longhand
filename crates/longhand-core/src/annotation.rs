//! Annotations: comments, suggestions, link overrides and revision marks,
//! stored outside the scene in `annotations/<scene>.jsonl`
//! (`docs/design/file-formats/annotations.md`).
//!
//! Each line of the file is one [`Annotation`]. In memory a scene's
//! annotations are a [`SceneAnnotations`]: the records plus where each one
//! is in the prose right now (its *range*), or `None` for an orphan.
//!
//! - [`SceneAnnotations::attach`] places every annotation in prose read from
//!   disk: the quote at the hint, else the best occurrence of the quote by
//!   prefix and suffix, else a fuzzy match; otherwise it is orphaned.
//! - [`SceneAnnotations::apply_edit`] moves ranges exactly when the prose
//!   is edited in the app.
//! - [`SceneAnnotations::to_jsonl`] rewrites each anchor (quote, prefix,
//!   suffix, hint) from the current prose before writing.
//! - [`SceneAnnotations::mark_edit`] marks an edit made during a revision
//!   pass (`revision`).
//!
//! Lines that don't parse are kept verbatim and written back unchanged, so a
//! hand-edit gone wrong never loses anything. Unknown keys (in the record
//! and in its anchor) and unknown kinds survive a round trip too.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::Slug;
use crate::mentions::LinkOverride;

mod attach;
mod merge;
mod revision;
pub use revision::MarkSnapshot;
#[cfg(test)]
mod tests;

pub const ANNOTATIONS_DIR: &str = "annotations";

/// How many bytes of context an anchor keeps on each side of its quote.
pub const CONTEXT_BYTES: usize = 32;

/// The author of annotations the writer makes in the app.
pub const AUTHOR_HUMAN: &str = "human";
/// The author of suggestions made from Harper diagnostics.
pub const AUTHOR_HARPER: &str = "harper";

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
    /// The anchor for `range` of `prose`. `range` must be on char boundaries.
    pub fn new(prose: &str, range: Range<usize>) -> Self {
        let mut before = range.start.saturating_sub(CONTEXT_BYTES);
        while !prose.is_char_boundary(before) {
            before += 1;
        }
        let mut after = (range.end + CONTEXT_BYTES).min(prose.len());
        while !prose.is_char_boundary(after) {
            after -= 1;
        }
        Self {
            quote: prose[range.clone()].to_owned(),
            prefix: prose[before..range.start].to_owned(),
            suffix: prose[range.end..after].to_owned(),
            hint: range.start,
            extra: serde_json::Map::new(),
        }
    }

    /// Point `anchor` at `range` of `prose`, keeping any unknown keys it
    /// has. Does nothing if `range` isn't a valid range of `prose`.
    fn set(anchor: &mut Option<Anchor>, prose: &str, range: &Range<usize>) {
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
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub body: String,
    /// For a suggestion: the text to put in place of the quote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<String>,
    /// For a link: the entity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<Slug>,
    /// For a reply: the id of the comment that starts the thread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<String>,
    /// For a revision mark: the id of its pass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass: Option<String>,
    /// For a revision mark: the text before the pass touched it (empty for
    /// text the pass added).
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
            body: String::new(),
            replacement: None,
            target: None,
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
}

/// A line of the file, parsed or not.
#[derive(Debug, Clone, PartialEq)]
enum Line {
    Parsed(usize),
    /// Kept verbatim: it didn't parse.
    Raw(String),
}

/// A scene's annotations and where each is in its prose.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneAnnotations {
    items: Vec<Annotation>,
    /// Index-aligned with `items`: the range in the prose, `None` for an
    /// orphan or a reply.
    ranges: Vec<Option<Range<usize>>>,
    /// The file's lines in order, so unparsed lines keep their place.
    lines: Vec<Line>,
}

/// An annotations-file line that didn't parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadLine {
    /// 1-based.
    pub line: usize,
    pub message: String,
}

/// Why a suggestion can't be applied as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApplyError {
    NotASuggestion,
    /// It has no place in the prose.
    Orphaned,
    /// The text at its range no longer matches its quote.
    Changed { now: String },
}

impl SceneAnnotations {
    /// Parse a JSONL file. Ranges are unset until [`Self::attach`].
    pub fn parse(jsonl: &str) -> (Self, Vec<BadLine>) {
        let mut this = Self::default();
        let mut bad = Vec::new();
        for (ix, line) in jsonl.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            match serde_json::from_str::<Annotation>(line) {
                Ok(annotation) => {
                    this.lines.push(Line::Parsed(this.items.len()));
                    this.items.push(annotation);
                    this.ranges.push(None);
                }
                Err(e) => {
                    bad.push(BadLine { line: ix + 1, message: e.to_string() });
                    this.lines.push(Line::Raw(line.to_owned()));
                }
            }
        }
        (this, bad)
    }

    /// The file's contents for `prose` (the prose the ranges refer to):
    /// one line per annotation in file order (new ones at the end), anchors
    /// rewritten from the prose; orphans keep the anchor they had; unparsed
    /// lines as they were. Empty when there is nothing to keep.
    pub fn to_jsonl(&self, prose: &str) -> String {
        let mut out = String::new();
        for line in &self.lines {
            match line {
                Line::Parsed(ix) => {
                    let mut annotation = self.items[*ix].clone();
                    if let Some(range) = &self.ranges[*ix] {
                        Anchor::set(&mut annotation.anchor, prose, range);
                    }
                    out.push_str(&serde_json::to_string(&annotation).expect("annotations serialize"));
                }
                Line::Raw(raw) => out.push_str(raw),
            }
            out.push('\n');
        }
        out
    }

    /// Place every anchored annotation in `prose`, read from disk (or
    /// changed outside the app's exact edits): the quote at the hint, else
    /// the occurrence of the quote whose prefix and suffix match best
    /// (closest to the hint on a tie), else a fuzzy match (edit distance at
    /// most a quarter of the quote, in chars); otherwise it is orphaned.
    /// An empty quote marks a point between its prefix and suffix. Ranges
    /// are always on char boundaries. Anchors are left as they are.
    pub fn attach(&mut self, prose: &str) {
        let prose = attach::Prose::new(prose);
        for (ix, annotation) in self.items.iter().enumerate() {
            self.ranges[ix] = annotation.anchor.as_ref().and_then(|anchor| attach::locate(&prose, anchor));
        }
    }

    /// Rewrite the anchor (quote, prefix, suffix, hint) of every placed
    /// annotation from `prose`, the prose its range refers to, as
    /// [`Self::to_jsonl`] does when writing. Orphans keep theirs.
    pub fn reanchor(&mut self, prose: &str) {
        for (item, range) in self.items.iter_mut().zip(&self.ranges) {
            if let Some(range) = range {
                Anchor::set(&mut item.anchor, prose, range);
            }
        }
    }

    /// The prose was edited in the app: `range` (bytes, before the edit)
    /// was replaced by `new_len` bytes. For each annotation's range:
    ///
    /// - an edit that ends at or before its start (an insertion exactly at
    ///   its start included) shifts it; one that starts at or after its end
    ///   (an insertion exactly at its end included) leaves it alone;
    /// - an edit within it (typing inside it, or replacing part of it) grows
    ///   or shrinks it, and the new text is part of it;
    /// - an edit that overlaps one side and starts (or ends) outside it
    ///   trims that side; the new text is not part of it;
    /// - an edit that removes all of it orphans it; the annotation is kept.
    ///   Replacing exactly its text with new text counts as an edit within
    ///   it, so the new text becomes its range.
    ///
    /// An empty range is a point: it moves like a range's start and is
    /// orphaned only when deleted text surrounds it. Replies, which have no
    /// range of their own, are unaffected.
    ///
    /// Revision marks are never orphaned: where another annotation would be,
    /// a mark becomes empty, at the edit's start, keeping its `original`.
    /// Returns the ids of the revision marks the edit did more to than move
    /// (see [`Self::restore_revision_marks`]).
    pub fn apply_edit(&mut self, range: Range<usize>, new_len: usize) -> Vec<String> {
        let mut touched = Vec::new();
        for (item, slot) in self.items.iter().zip(&mut self.ranges) {
            let Some(r) = slot.clone() else { continue };
            if item.kind != Kind::Revision {
                *slot = edited(r, &range, new_len);
                continue;
            }
            let moved_only = range.end <= r.start || range.start >= r.end;
            *slot = Some(edited(r, &range, new_len).unwrap_or(range.start..range.start));
            if !moved_only {
                touched.push(item.id.clone());
            }
        }
        touched
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Every annotation with its range, in file order.
    pub fn iter(&self) -> impl Iterator<Item = (&Annotation, Option<&Range<usize>>)> {
        self.items.iter().zip(self.ranges.iter().map(Option::as_ref))
    }

    pub fn get(&self, id: &str) -> Option<&Annotation> {
        self.items.iter().find(|a| a.id == id)
    }

    /// Where an annotation is; for a reply, where its thread is.
    pub fn range(&self, id: &str) -> Option<Range<usize>> {
        let ix = self.index(id)?;
        match &self.items[ix].reply_to {
            Some(parent) if parent != id => self.range(parent),
            _ => self.ranges[ix].clone(),
        }
    }

    /// Anchored annotations that couldn't be placed (replies excluded).
    pub fn orphans(&self) -> impl Iterator<Item = &Annotation> {
        self.iter().filter(|(a, r)| a.anchor.is_some() && !a.is_reply() && r.is_none()).map(|(a, _)| a)
    }

    /// Replies to a comment, oldest first.
    pub fn replies(&self, id: &str) -> impl Iterator<Item = &Annotation> {
        let id = id.to_owned();
        self.items.iter().filter(move |a| a.reply_to.as_deref() == Some(id.as_str()))
    }

    /// Add an annotation at `range` of `prose` (`None` for a reply), giving
    /// it a fresh id, which is returned.
    pub fn add(&mut self, mut annotation: Annotation, range: Option<Range<usize>>, prose: &str) -> String {
        annotation.id = self.new_id();
        if let Some(range) = &range {
            Anchor::set(&mut annotation.anchor, prose, range);
        }
        let id = annotation.id.clone();
        self.lines.push(Line::Parsed(self.items.len()));
        self.items.push(annotation);
        self.ranges.push(range);
        id
    }

    /// Change an annotation in place (body, status…). Returns whether it exists.
    pub fn update(&mut self, id: &str, edit: impl FnOnce(&mut Annotation)) -> bool {
        match self.index(id) {
            Some(ix) => {
                edit(&mut self.items[ix]);
                true
            }
            None => false,
        }
    }

    /// Set a thread's status: the comment and all its replies.
    pub fn set_status(&mut self, id: &str, status: Status) {
        for a in &mut self.items {
            if a.id == id || a.reply_to.as_deref() == Some(id) {
                a.status = status;
            }
        }
    }

    /// Put an annotation (an orphan, usually) at `range` of `prose`.
    pub fn place(&mut self, id: &str, range: Range<usize>, prose: &str) {
        if let Some(ix) = self.index(id) {
            Anchor::set(&mut self.items[ix].anchor, prose, &range);
            self.ranges[ix] = Some(range);
        }
    }

    /// Delete an annotation and, for a comment, its replies.
    pub fn remove(&mut self, id: &str) {
        let keep: Vec<bool> = self.items.iter().map(|a| a.id != id && a.reply_to.as_deref() != Some(id)).collect();
        let mut map = vec![None; self.items.len()];
        let mut items = Vec::new();
        let mut ranges = Vec::new();
        for (ix, (item, range)) in self.items.drain(..).zip(self.ranges.drain(..)).enumerate() {
            if keep[ix] {
                map[ix] = Some(items.len());
                items.push(item);
                ranges.push(range);
            }
        }
        self.items = items;
        self.ranges = ranges;
        self.lines.retain_mut(|line| match line {
            Line::Parsed(ix) => match map[*ix] {
                Some(new) => {
                    *ix = new;
                    true
                }
                None => false,
            },
            Line::Raw(_) => true,
        });
    }

    /// Point every link at `old` to `new` (an entity's id changed). Returns
    /// how many changed.
    pub fn retarget(&mut self, old: &Slug, new: &Slug) -> usize {
        let mut n = 0;
        for a in &mut self.items {
            if a.target.as_ref() == Some(old) {
                a.target = Some(new.clone());
                n += 1;
            }
        }
        n
    }

    /// The `link` and `no-link` annotations that are placed, sorted by start.
    pub fn link_overrides(&self) -> Vec<LinkOverride> {
        let mut out: Vec<LinkOverride> = self
            .iter()
            .filter_map(|(a, r)| {
                let range = r?.clone();
                match a.kind {
                    Kind::Link => Some(LinkOverride { range, target: Some(a.target.clone()?) }),
                    Kind::NoLink => Some(LinkOverride { range, target: None }),
                    _ => None,
                }
            })
            .collect();
        out.sort_by_key(|o| (o.range.start, o.range.end));
        out
    }

    /// The edit that applies a suggestion: the range to replace and the
    /// replacement. Fails if the text there no longer matches the quote.
    pub fn suggestion_edit(&self, id: &str, prose: &str) -> Result<(Range<usize>, String), ApplyError> {
        let a = self.get(id).ok_or(ApplyError::NotASuggestion)?;
        let (Kind::Suggestion, Some(replacement)) = (&a.kind, &a.replacement) else {
            return Err(ApplyError::NotASuggestion);
        };
        let range = self.range(id).ok_or(ApplyError::Orphaned)?;
        let now = prose.get(range.clone()).unwrap_or_default();
        match &a.anchor {
            Some(anchor) if anchor.quote != now => Err(ApplyError::Changed { now: now.to_owned() }),
            _ => Ok((range, replacement.clone())),
        }
    }

    /// A short hex id not used in this file.
    pub fn new_id(&self) -> String {
        loop {
            let id = uuid::Uuid::new_v4().simple().to_string()[..6].to_owned();
            if self.get(&id).is_none() {
                return id;
            }
        }
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|a| a.id == id)
    }
}

/// Where `r` is after `edit` (bytes before the edit) was replaced by
/// `new_len` bytes; `None` if the edit removed it (see
/// [`SceneAnnotations::apply_edit`]).
fn edited(r: Range<usize>, edit: &Range<usize>, new_len: usize) -> Option<Range<usize>> {
    // Where a position at or after the edit's end moves to.
    let shift = |at: usize| at - edit.len() + new_len;
    if edit.end <= r.start {
        Some(shift(r.start)..shift(r.end))
    } else if edit.start >= r.end {
        Some(r)
    } else if r.start <= edit.start && edit.end <= r.end {
        let end = shift(r.end);
        (r.start < end).then_some(r.start..end)
    } else if edit.start <= r.start && r.end <= edit.end {
        None
    } else if edit.start < r.start {
        Some(edit.start + new_len..shift(r.end))
    } else {
        Some(r.start..edit.start)
    }
}

/// The current time as RFC 3339 in UTC, to the second
/// (`2026-12-13T10:02:00Z`).
pub fn now_rfc3339() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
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
