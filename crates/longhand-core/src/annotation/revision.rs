//! Revision marks: `revision` annotations that record what a revision pass
//! changed (`docs/design/revision-tools.md`, "Revision passes in the app").
//!
//! A mark names its pass (`pass`) and keeps `original`, the text before any
//! pass touched it; its range is the text there now. A mark may be empty
//! (its text deleted): a point that remembers what was there.
//!
//! While a pass is active, every edit is marked ([`SceneAnnotations::mark_edit`]):
//!
//! - The edit takes in the marks it touches: those of the active pass that
//!   it overlaps or meets at an edge (so typing on at the end of a mark, or
//!   backspacing into it, extends it), and those of other passes that it
//!   overlaps (one it only meets at an edge stays a separate mark). With the
//!   new text they become one mark of the active pass, covering all of them
//!   and the edit; its `original` is the text before any pass touched any of
//!   it: the prose around them as it was, with each mark's own `original`
//!   in its place. A mark of another pass that the edit overlaps is so
//!   taken over by the active pass, keeping its original.
//! - With no mark touched, the new text gets a new mark whose `original` is
//!   the text the edit replaced (empty for an insertion). A pure deletion
//!   leaves an empty mark.
//! - A mark whose text ends up the same as its `original` (typing a letter
//!   and deleting it again) is dropped: there is nothing left to review.
//!
//! Without an active pass, edits move and resize marks like any annotation
//! ([`SceneAnnotations::apply_edit`]), except that a mark whose text is
//! deleted becomes empty instead of orphaned.
//!
//! Accepting a mark removes it and keeps the text; reverting puts its
//! `original` back ([`SceneAnnotations::revert_edit`]) and removes it.
//! Neither leaves anything in the file. Undo in the editor restores the
//! marks an edit touched from a snapshot ([`SceneAnnotations::revision_marks`],
//! [`SceneAnnotations::restore_revision_marks`]).

use std::ops::Range;

use super::{AUTHOR_HUMAN, Anchor, Annotation, Kind, Line, SceneAnnotations};

/// Revision marks as they were, with their ranges: what undo puts back.
pub type MarkSnapshot = Vec<(Annotation, Option<Range<usize>>)>;

impl Annotation {
    /// A new revision mark of `pass`, by the writer, that replaced `original`.
    pub fn revision(pass: &str, original: impl Into<String>) -> Self {
        let mut mark = Self::new(Kind::Revision, AUTHOR_HUMAN);
        mark.pass = Some(pass.to_owned());
        mark.original = Some(original.into());
        mark
    }

    pub fn is_revision(&self) -> bool {
        self.kind == Kind::Revision
    }
}

impl SceneAnnotations {
    /// The prose was edited while `pass` was active: `edit` (bytes of
    /// `before`, the prose before the edit) was replaced by `new_text`.
    /// Moves every annotation as [`Self::apply_edit`] does, then marks the
    /// edit (see the module docs). Returns the ids of the revision marks it
    /// added, changed or removed, beyond moving them.
    pub fn mark_edit(&mut self, before: &str, edit: Range<usize>, new_text: &str, pass: &str) -> Vec<String> {
        if edit.is_empty() && new_text.is_empty() {
            return Vec::new();
        }
        if before.get(edit.clone()).is_none() {
            // Not an edit of `before`: move the annotations, mark nothing.
            return self.apply_edit(edit, new_text.len());
        }
        // The marks the edit takes in, in text order.
        let mut taken: Vec<(String, Range<usize>, String)> = self
            .iter()
            .filter(|(a, _)| a.is_revision())
            .filter_map(|(a, r)| Some((a, r?.clone())))
            .filter(|(a, r)| if a.pass.as_deref() == Some(pass) { meets(r, &edit) } else { overlaps(r, &edit) })
            .map(|(a, r)| (a.id.clone(), r, a.original.clone().unwrap_or_default()))
            .collect();
        taken.sort_by_key(|(_, r, _)| (r.start, r.end));

        let start = taken.iter().map(|(_, r, _)| r.start).fold(edit.start, usize::min);
        let end = taken.iter().map(|(_, r, _)| r.end).fold(edit.end, usize::max);
        let Some((original, now)) = original_and_now(before, &taken, start..end, &edit, new_text) else {
            // A mark's range isn't a range of `before` (stale): move the
            // annotations, mark nothing.
            return self.apply_edit(edit, new_text.len());
        };
        let range = start..start + now.len();

        let mut touched = self.apply_edit(edit, new_text.len());
        touched.extend(taken.iter().map(|(id, _, _)| id.clone()));
        let mut taken = taken.into_iter().map(|(id, _, _)| id);
        let keep = taken.next();
        for id in taken {
            self.remove(&id);
        }
        if now == original {
            if let Some(id) = keep {
                self.remove(&id);
            }
        } else if let Some(id) = keep
            && let Some((mark, slot)) = self.index(&id).and_then(|ix| self.at_mut(ix))
        {
            mark.pass = Some(pass.to_owned());
            mark.original = Some(original);
            mark.anchor = Some(quoted(&now, range.start, mark.anchor.take()));
            *slot = Some(range);
        } else {
            let mut mark = Annotation::revision(pass, original);
            mark.id = self.new_id();
            mark.anchor = Some(quoted(&now, range.start, None));
            touched.push(mark.id.clone());
            self.lines.push(Line::Parsed(self.items.len()));
            self.items.push(mark);
            self.ranges.push(Some(range));
        }
        touched.sort();
        touched.dedup();
        touched
    }

    /// Every revision mark, with its range.
    pub fn revision_marks(&self) -> MarkSnapshot {
        self.iter().filter(|(a, _)| a.is_revision()).map(|(a, r)| (a.clone(), r.cloned())).collect()
    }

    /// The marks of one pass that are placed, in text order.
    pub fn marks_of_pass(&self, pass: &str) -> Vec<(&Annotation, Range<usize>)> {
        let mut marks: Vec<_> = self
            .iter()
            .filter(|(a, _)| a.is_revision() && a.pass.as_deref() == Some(pass))
            .filter_map(|(a, r)| Some((a, r?.clone())))
            .collect();
        marks.sort_by_key(|(_, r)| (r.start, r.end));
        marks
    }

    /// Put the revision marks `ids` back as `snapshot` has them: those it
    /// lacks are removed, the others replaced or added. For undo, with the
    /// prose as it was when the snapshot was taken.
    pub fn restore_revision_marks(&mut self, ids: &[String], snapshot: &[(Annotation, Option<Range<usize>>)]) {
        for id in ids {
            let gone = !snapshot.iter().any(|(a, _)| &a.id == id);
            if gone && self.get(id).is_some_and(Annotation::is_revision) {
                self.remove(id);
            }
        }
        for (mark, range) in snapshot.iter().filter(|(a, _)| ids.contains(&a.id)) {
            match self.index(&mark.id).and_then(|ix| self.at_mut(ix)) {
                Some((item, slot)) => {
                    *item = mark.clone();
                    *slot = range.clone();
                }
                None => {
                    self.lines.push(Line::Parsed(self.items.len()));
                    self.items.push(mark.clone());
                    self.ranges.push(range.clone());
                }
            }
        }
    }

    /// Accept a revision mark: keep the text, drop the mark. Returns
    /// whether there was one.
    pub fn accept_mark(&mut self, id: &str) -> bool {
        let found = self.get(id).is_some_and(Annotation::is_revision);
        if found {
            self.remove(id);
        }
        found
    }

    /// The edit that reverts a revision mark: its range and its original.
    /// Make the edit without marking it, then [`Self::accept_mark`] to drop
    /// the mark.
    pub fn revert_edit(&self, id: &str) -> Option<(Range<usize>, String)> {
        let mark = self.get(id).filter(|a| a.is_revision())?;
        Some((self.range(id)?, mark.original.clone().unwrap_or_default()))
    }

    /// Accept every mark of `pass`, placed or not. Returns their ids.
    pub fn accept_pass(&mut self, pass: &str) -> Vec<String> {
        let ids: Vec<String> = (self.items.iter())
            .filter(|a| a.is_revision() && a.pass.as_deref() == Some(pass))
            .map(|a| a.id.clone())
            .collect();
        for id in &ids {
            self.remove(id);
        }
        ids
    }

    /// How many marks of `pass` there are, placed or not.
    pub fn count_pass(&self, pass: &str) -> usize {
        self.items.iter().filter(|a| a.is_revision() && a.pass.as_deref() == Some(pass)).count()
    }
}

/// The text of `span` of `before` as it was before any pass touched it (the
/// prose with each taken mark's own `original` in its place), and as it is
/// once `edit` is replaced by `new_text`. `None` if a range isn't a range of
/// `before`.
fn original_and_now(
    before: &str,
    taken: &[(String, Range<usize>, String)],
    span: Range<usize>,
    edit: &Range<usize>,
    new_text: &str,
) -> Option<(String, String)> {
    let mut original = String::new();
    let mut at = span.start;
    for (_, r, theirs) in taken {
        if r.start >= at {
            original.push_str(before.get(at..r.start)?);
        }
        original.push_str(theirs);
        at = at.max(r.end);
    }
    original.push_str(before.get(at..span.end)?);
    let now = format!("{}{new_text}{}", before.get(span.start..edit.start)?, before.get(edit.end..span.end)?);
    Some((original, now))
}

/// An anchor that quotes `text` at `hint`, keeping the old one's unknown
/// keys; the context is filled in when the file is written.
fn quoted(text: &str, hint: usize, old: Option<Anchor>) -> Anchor {
    let extra = old.map(|a| a.extra).unwrap_or_default();
    Anchor { quote: text.to_owned(), prefix: String::new(), suffix: String::new(), hint, extra }
}

/// Whether a mark at `r` overlaps `edit` or meets it at an edge.
fn meets(r: &Range<usize>, edit: &Range<usize>) -> bool {
    r.start <= edit.end && edit.start <= r.end
}

/// Whether a mark at `r` and `edit` share text, or one is a point strictly
/// inside the other.
fn overlaps(r: &Range<usize>, edit: &Range<usize>) -> bool {
    if r.is_empty() {
        edit.start < r.start && r.start < edit.end
    } else if edit.is_empty() {
        r.start < edit.start && edit.start < r.end
    } else {
        r.start < edit.end && edit.start < r.end
    }
}

#[cfg(test)]
mod tests;
