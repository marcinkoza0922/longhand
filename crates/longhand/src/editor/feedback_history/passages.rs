//! Undo a deletion at the exact occurrence that lost its feedback.
//! Replaying an insertion shifts surviving ranges but cannot recover a
//! missing one. Never search for a quote or reattach an earlier orphan.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use longhand_core::annotation::{Kind, DocumentAnnotations};
use longhand_core::issue::DocumentPassage;

#[derive(Default)]
struct Places {
    notes: BTreeMap<String, Range<usize>>,
    issues: Vec<DocumentPassage>,
}

#[derive(Default)]
pub(super) struct History {
    // Several edits can share a step. Its first edit supplies the offsets.
    start: Places,
    lost: HashMap<u64, Places>,
}

impl History {
    pub(super) fn begin(&mut self, notes: &DocumentAnnotations, issues: &[DocumentPassage]) {
        self.start.notes.clear();
        for (note, range) in notes.iter() {
            if matches!(note.kind, Kind::Comment | Kind::Suggestion)
                && let Some(range) = range
            {
                self.start.notes.insert(note.id.clone(), range.clone());
            }
        }
        self.start.issues.clear();
        self.start
            .issues
            .extend(issues.iter().filter(|p| p.range.is_some()).cloned());
    }

    /// Keep history only for the attachments that actually disappeared.
    pub(super) fn record_losses(&mut self, step: u64, notes: &DocumentAnnotations, issues: &[DocumentPassage]) {
        for (note, range) in notes.iter() {
            if range.is_none()
                && let Some(at) = self.start.notes.remove(&note.id)
            {
                self.lost.entry(step).or_default().notes.insert(note.id.clone(), at);
            }
        }
        for passage in issues.iter().filter(|p| p.range.is_none()) {
            if let Some(ix) = self.start.issues.iter().position(|p| p.is_same(passage)) {
                self.lost
                    .entry(step)
                    .or_default()
                    .issues
                    .push(self.start.issues.swap_remove(ix));
            }
        }
    }

    /// A writer may have deleted or manually placed a comment since the
    /// edit. Respect that decision. Redo moves the ranges normally.
    pub(super) fn restore(
        &self,
        step: u64,
        notes: &mut DocumentAnnotations,
        issues: &mut [DocumentPassage],
        text: &str,
    ) -> bool {
        let Some(lost) = self.lost.get(&step) else { return false };
        let mut restored = false;
        for (id, range) in &lost.notes {
            if notes.get(id).is_some() && notes.range(id).is_none() && text.get(range.clone()).is_some() {
                notes.place(id, range.clone(), text);
                restored = true;
            }
        }
        for old in &lost.issues {
            if let Some(current) = issues.iter_mut().find(|p| p.is_same(old) && p.range.is_none())
                && let Some(at) = &old.range
                && text.get(at.clone()).is_some()
            {
                current.range = Some(at.clone());
                restored = true;
            }
        }
        restored
    }
}
