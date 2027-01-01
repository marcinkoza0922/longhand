//! Snapshots of TODO and provisional draft marks for editor undo and redo.

use std::ops::Range;

use super::{Annotation, Line, DocumentAnnotations};

/// Draft marks with their current prose ranges, for undo snapshots.
pub type DraftSnapshot = Vec<(Annotation, Option<Range<usize>>)>;

impl DocumentAnnotations {
    /// Every TODO or provisional draft mark, with its range.
    pub fn draft_marks(&self) -> DraftSnapshot {
        self.iter()
            .filter(|(a, _)| a.is_draft_mark())
            .map(|(a, r)| (a.clone(), r.cloned()))
            .collect()
    }

    /// Put the draft marks `ids` back as `snapshot` has them: those it
    /// lacks are removed, the others replaced or added. For undo/redo, with
    /// the prose as it was when the snapshot was taken.
    pub fn restore_draft_marks(&mut self, ids: &[String], snapshot: &[(Annotation, Option<Range<usize>>)]) {
        for id in ids {
            let gone = !snapshot.iter().any(|(a, _)| &a.id == id);
            if gone && self.get(id).is_some_and(Annotation::is_draft_mark) {
                self.remove(id);
            }
        }
        for (mark, range) in snapshot.iter().filter(|(a, _)| ids.contains(&a.id)) {
            self.restore_mark(mark, range);
        }
    }

    pub(super) fn restore_mark(&mut self, mark: &Annotation, range: &Option<Range<usize>>) {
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
