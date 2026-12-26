//! Previous edits retain their original text and placement for review and undo.

use std::ops::Range;

use super::{Anchor, AUTHOR_HUMAN, Annotation, Kind, Line, SceneAnnotations};

/// Revision marks as they were, with their ranges: what undo puts back.
pub type MarkSnapshot = Vec<(Annotation, Option<Range<usize>>)>;

impl Anchor {
    /// Require the exact quote and, for a relocated mark or a deletion,
    /// the surrounding evidence as well.
    pub(super) fn matches_previous_edit(&self, prose: &str, range: &Range<usize>) -> bool {
        if prose.get(range.clone()) != Some(self.quote.as_str()) {
            return false;
        }
        if range.start == self.hint && !range.is_empty() {
            return true;
        }
        let context = format!("{}{}{}", self.prefix, self.quote, self.suffix);
        if context.is_empty() {
            return range.start == self.hint;
        }
        let Some(start) = range.start.checked_sub(self.prefix.len()) else { return false };
        prose.get(start..range.end.saturating_add(self.suffix.len())) == Some(context.as_str())
            && prose.match_indices(&context).count() == 1
    }
}

impl Annotation {
    /// Construct a historical mark for a fixture.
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
    /// Every revision mark, with its range.
    pub fn revision_marks(&self) -> MarkSnapshot {
        self.iter().filter(|(a, _)| a.is_revision()).map(|(a, r)| (a.clone(), r.cloned())).collect()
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

}

#[cfg(test)]
mod tests;
