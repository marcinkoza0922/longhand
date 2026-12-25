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
//! - [`SceneAnnotations::mark_edit`] marks edits during a revision pass.
//!
//! Lines that don't parse are kept verbatim and written back unchanged, so a
//! hand-edit gone wrong never loses anything. Unknown keys (in the record
//! and in its anchor) and unknown kinds survive a round trip too.

use std::ops::Range;

use crate::Slug;
use crate::mentions::LinkOverride;

mod attach;
mod cuts;
mod draft;
mod highlight;
pub use highlight::{HighlightChange, HighlightColor};
pub use cuts::Places;
pub use draft::DraftSnapshot;
mod merge;
mod record;
mod revision;
mod scenes;
pub use record::{Anchor, Annotation, Kind, Status, now_rfc3339};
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
    /// The original returned edit no longer matches. Leave it pending.
    StaleReturn,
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
                    let Some(item) = self.items.get(*ix) else { continue };
                    let mut annotation = item.clone();
                    if let Some(Some(range)) = self.ranges.get(*ix) {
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
        for (annotation, slot) in self.items.iter().zip(&mut self.ranges) {
            *slot = annotation.anchor.as_ref().and_then(|anchor| attach::locate(&prose, anchor));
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
        let mut ix = self.index(id)?;
        // At most one hop per annotation, so a reply cycle in a hand-edited
        // file ends (as no range) instead of recursing forever.
        for _ in 0..self.items.len() {
            let item = self.items.get(ix)?;
            match &item.reply_to {
                Some(parent) if *parent != item.id => ix = self.index(parent)?,
                _ => return self.ranges.get(ix)?.clone(),
            }
        }
        None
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
    /// it a fresh id, which is returned. Adding an open TODO or provisional
    /// mark removes any open mark of the opposite kind overlapping `range`,
    /// so text is never both TODO and provisional at the same time.
    pub fn add(&mut self, mut annotation: Annotation, range: Option<Range<usize>>, prose: &str) -> String {
        if annotation.status.is_open()
            && annotation.is_draft_mark()
            && let Some(range) = &range
        {
            self.clear_opposite_draft_marks(&annotation.kind, range, None);
        }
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
        match self.items.iter_mut().find(|a| a.id == id) {
            Some(item) => {
                edit(item);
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
    /// Placing an open TODO or provisional mark removes any other open mark
    /// of the opposite kind overlapping `range`.
    pub fn place(&mut self, id: &str, range: Range<usize>, prose: &str) {
        let draft_kind = self
            .get(id)
            .filter(|a| a.status.is_open() && a.is_draft_mark())
            .map(|a| a.kind.clone());
        if let Some(kind) = draft_kind {
            self.clear_opposite_draft_marks(&kind, &range, Some(id));
        }
        if let Some((item, slot)) = self.index(id).and_then(|ix| self.at_mut(ix)) {
            Anchor::set(&mut item.anchor, prose, &range);
            *slot = Some(range);
        }
    }

    /// Switch an open TODO or provisional mark to `kind`, removing any other
    /// open mark of the opposite kind that overlaps it.
    pub fn switch_draft_mark(&mut self, id: &str, kind: Kind) -> bool {
        let Some(range) = self.range(id) else {
            return self.update(id, |a| a.kind = kind);
        };
        if matches!(kind, Kind::Todo | Kind::Provisional) {
            self.clear_opposite_draft_marks(&kind, &range, Some(id));
        }
        self.update(id, |a| a.kind = kind)
    }

    /// Remove open draft marks of the opposite kind overlapping `range`.
    fn clear_opposite_draft_marks(&mut self, kind: &Kind, range: &Range<usize>, except: Option<&str>) {
        let opposite = match kind {
            Kind::Todo => Kind::Provisional,
            Kind::Provisional => Kind::Todo,
            Kind::Comment
            | Kind::Suggestion
            | Kind::Link
            | Kind::NoLink
            | Kind::Revision
            | Kind::NextTime
            | Kind::Cut
            | Kind::SceneVersion
            | Kind::ReaderHighlight
            | Kind::Other(_) => return,
        };
        let conflicts: Vec<String> = self
            .iter()
            .filter(|(a, r)| {
                a.status.is_open()
                    && a.kind == opposite
                    && except != Some(a.id.as_str())
                    && r.is_some_and(|r| r.start < range.end && range.start < r.end)
            })
            .map(|(a, _)| a.id.clone())
            .collect();
        for id in conflicts {
            self.remove(&id);
        }
    }

    /// Delete an annotation and, for a comment, its replies.
    pub fn remove(&mut self, id: &str) {
        // Old index → new index, `None` for a removed one.
        let mut map = Vec::with_capacity(self.items.len());
        let mut items = Vec::new();
        let mut ranges = Vec::new();
        for (item, range) in self.items.drain(..).zip(self.ranges.drain(..)) {
            if item.id != id && item.reply_to.as_deref() != Some(id) {
                map.push(Some(items.len()));
                items.push(item);
                ranges.push(range);
            } else {
                map.push(None);
            }
        }
        self.items = items;
        self.ranges = ranges;
        self.lines.retain_mut(|line| match line {
            Line::Parsed(ix) => match map.get(*ix).copied().flatten() {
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
                    Kind::Link => Some(LinkOverride {
                        range,
                        target: Some(a.target.clone()?),
                        field: a.field.clone(),
                        field_value: a.field_value.clone(),
                    }),
                    Kind::NoLink => Some(LinkOverride { range, target: None, field: None, field_value: None }),
                    Kind::Comment | Kind::Suggestion | Kind::Revision | Kind::NextTime | Kind::Cut
                    | Kind::SceneVersion | Kind::ReaderHighlight | Kind::Todo | Kind::Provisional
                    | Kind::Other(_) => None,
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
        if let Some(origin) = a.extra.get("returned") {
            // The ordinary anchor follows edits and is rewritten on save.
            // A reader's suggestion must still fit its original target.
            let anchor = origin.get("anchor")
                .and_then(|v| serde_json::from_value::<Anchor>(v.clone()).ok())
                .ok_or(ApplyError::StaleReturn)?;
            let current = Anchor::new(prose, range.clone());
            let before = anchor.prefix == current.prefix;
            let after = anchor.suffix == current.suffix;
            let context = if range.is_empty() { before && after } else { before || after };
            if !a.status.is_open() || !context || prose.get(range.clone()) != Some(anchor.quote.as_str()) {
                return Err(ApplyError::StaleReturn);
            }
            return Ok((range, replacement.clone()));
        }
        let now = prose.get(range.clone()).unwrap_or_default();
        match &a.anchor {
            Some(anchor) if anchor.quote != now => Err(ApplyError::Changed { now: now.to_owned() }),
            _ => Ok((range, replacement.clone())),
        }
    }

    /// A short hex id not used in this file.
    pub fn new_id(&self) -> String {
        loop {
            let id: String = uuid::Uuid::new_v4().simple().to_string().chars().take(6).collect();
            if self.get(&id).is_none() {
                return id;
            }
        }
    }

    /// The annotation that starts the thread of the one at `ix`: itself,
    /// unless it is a reply.
    fn root(&self, ix: usize) -> usize {
        let mut root = ix;
        // At most one hop per annotation, as in `range`.
        for _ in 0..self.items.len() {
            let parent = self.items.get(root).and_then(|item| self.index(item.reply_to.as_deref()?));
            match parent {
                Some(parent) if parent != root => root = parent,
                Some(_) | None => break,
            }
        }
        root
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.items.iter().position(|a| a.id == id)
    }

    /// The annotation at index `ix` and its range.
    fn at(&self, ix: usize) -> Option<(&Annotation, &Option<Range<usize>>)> {
        self.items.get(ix).zip(self.ranges.get(ix))
    }

    /// [`Self::at`], mutably.
    fn at_mut(&mut self, ix: usize) -> Option<(&mut Annotation, &mut Option<Range<usize>>)> {
        self.items.get_mut(ix).zip(self.ranges.get_mut(ix))
    }
}

/// Where `r` is after `edit` (bytes before the edit) was replaced by
/// `new_len` bytes; `None` if the edit removed it (see
/// [`SceneAnnotations::apply_edit`]).
pub(crate) fn edited(r: Range<usize>, edit: &Range<usize>, new_len: usize) -> Option<Range<usize>> {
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
