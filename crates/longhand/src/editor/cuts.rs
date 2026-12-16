//! A cut or restore is one normal prose edit. Remember the locations of
//! comments across it, including the ones whose entire quote disappears.

use std::collections::HashMap;
use std::ops::Range;

use gpui_base::input::InputHistoryEvent;
use gpui_kit::*;
use longhand_core::annotation::Places;
use longhand_core::format::Edit;

use super::SceneEditor;

#[derive(Default)]
pub(super) struct CutHistory {
    pending: Option<(Places, Operation)>,
    steps: HashMap<u64, (Places, Places)>,
}

pub(crate) enum Operation {
    Remove,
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
        match operation {
            Operation::Remove => {}
            Operation::Insert(range) => notes.restored_prose(&self.text, Some(range)),
            Operation::Version => notes.restored_prose(&self.text, None),
        }
        notes.reanchor(&self.text);
        if let Some(step) = self.state.read(cx).last_undo_step() {
            self.cuts.steps.insert(step, (before, notes.places()));
        }
        self.annotations_changed(cx);
    }

    pub(super) fn cut_replayed(&mut self, event: &InputHistoryEvent, cx: &mut Context<Self>) {
        let Some((before, after)) = self.cuts.steps.get(&event.step) else { return };
        self.annotations.annotations.restore_places(if event.undo { before } else { after }, &self.text);
        self.annotations_changed(cx);
    }
}
