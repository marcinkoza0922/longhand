//! A cut or restore is one normal prose edit. Remember the locations of
//! comments across it, including the ones whose entire quote disappears.

use std::collections::HashMap;
use std::ops::Range;

use gpui_base::input::InputHistoryEvent;
use gpui_kit::*;
use longhand_core::annotation::{Annotation, Places};
use longhand_core::format::Edit;

use super::SceneEditor;

struct CutStep {
    before: Places,
    after: Places,
    /// Present for `MoveToCuts`: the cut annotation removed on undo (after
    /// restoring the text) and restored on redo.
    removed_cut: Option<(Annotation, Option<Range<usize>>)>,
}

#[derive(Default)]
pub(super) struct CutHistory {
    pending: Option<(Places, Operation)>,
    steps: HashMap<u64, CutStep>,
}

pub(crate) enum Operation {
    /// Moving a selection to Cuts: save the cut id so Undo removes it after
    /// restoring the text, and Redo restores it.
    Remove { cut_id: String },
    Insert(Range<usize>),
    Version,
}

impl SceneEditor {
    pub(crate) fn edit_cut(
        &mut self,
        edit: Edit,
        operation: Operation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(old) = self.text.get(edit.range.clone()) else { return false };
        if old == edit.text || !self.annotations.enabled() {
            return false;
        }
        self.annotations.annotations.reanchor(&self.text);
        let before = self.annotations.annotations.places();
        let replacement = (edit.range, old.to_owned(), edit.text);
        if !self.replace_matches(&[replacement], window, cx) {
            return false;
        }
        self.set_cursor(edit.selection.start, window, cx);
        self.cuts.pending = Some((before, operation));
        true
    }

    /// The editor reports the exact edit after replace_matches returns.
    /// Wait for the ordinary mark movement before reattaching anything.
    pub(super) fn finish_cut(&mut self, cx: &mut Context<Self>) {
        let Some((before, operation)) = self.cuts.pending.take() else { return };
        let notes = &mut self.annotations.annotations;
        let removed_cut = match operation {
            Operation::Remove { cut_id } => notes.get(&cut_id).cloned().map(|cut| (cut, notes.range(&cut_id))),
            Operation::Insert(range) => {
                notes.restored_prose(&self.text, Some(range));
                None
            }
            Operation::Version => {
                notes.restored_prose(&self.text, None);
                None
            }
        };
        notes.reanchor(&self.text);
        if let Some(step) = self.state.read(cx).last_undo_step() {
            self.cuts.steps.insert(step, CutStep { before, after: notes.places(), removed_cut });
        }
        self.annotations_changed(cx);
    }

    /// The editor text has already been replayed before this event fires.
    /// On undo, restore annotation places and delete any cut created by
    /// Move to Cuts; on redo, restore that cut and the post-cut places.
    pub(super) fn cut_replayed(&mut self, event: &InputHistoryEvent, cx: &mut Context<Self>) {
        let Some(step) = self.cuts.steps.get(&event.step) else { return };
        let notes = &mut self.annotations.annotations;
        if event.undo {
            notes.restore_places(&step.before, &self.text);
            if let Some((cut, _)) = &step.removed_cut {
                notes.remove(&cut.id);
            }
        } else {
            if let Some((cut, range)) = &step.removed_cut {
                let place = range.clone().filter(|r| self.text.get(r.clone()).is_some());
                notes.restore_entry(cut.clone(), place);
            }
            notes.restore_places(&step.after, &self.text);
        }
        self.annotations_changed(cx);
    }
}
