//! Typographic autocorrect as the writer types
//! (`docs/design/editor/writing-aids.md`): the rules are
//! `longhand_core::autocorrect`.
//!
//! The editor reports what was typed (`InputTypedEvent`, a vendored hook:
//! keys and IME commits, not pastes, undo or programmatic edits), after the
//! change. A correction is then made as its own undo step, so Undo puts
//! back what was typed; so does Backspace right after it. It works in prose
//! and, in the modal keymaps, in insert mode (normal mode types
//! nothing). `[editor] autocorrect = false` in `config.toml` turns it off.

use std::hash::{Hash as _, Hasher as _};
use std::ops::Range;

use gpui_base::input::{Backspace, InputHistoryEvent, InputTypedEvent};
use gpui_kit::*;
use longhand_core::autocorrect;
use longhand_core::format::Edit;

use super::SceneEditor;
use crate::config::Config;

#[derive(Default)]
pub(super) struct Autocorrect {
    /// The last correction, while Backspace can still take it back.
    last: Option<Corrected>,
    /// The undo steps that corrections (and Backspace taking them back)
    /// made.
    steps: std::collections::HashSet<u64>,
}

struct Corrected {
    /// The corrected text's range, in the text after the correction.
    range: Range<usize>,
    /// What was there before it.
    typed: String,
    /// A hash of the text after the correction: anything else changing it
    /// means the moment has passed.
    after: u64,
}

fn hash(text: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

fn enabled(cx: &App) -> bool {
    cx.try_global::<Config>().is_none_or(|config| config.editor.autocorrect)
}

impl SceneEditor {
    pub(super) fn on_typed(&mut self, _: &InputTypedEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.autocorrect.last = None;
        if !enabled(cx) {
            return;
        }
        let state = self.state.read(cx);
        let selection = state.selected_range();
        if !selection.is_empty() || state.selections().len() > 1 {
            return;
        }
        // InputEvent::Change already copied this edit out of the rope.
        let Some(fix) = autocorrect::correct(&self.text, selection.end) else { return };
        let Some(typed) = self.text.get(fix.range.clone()).map(str::to_owned) else { return };
        let end = fix.range.start + fix.text.len();
        let range = fix.range.start..end;
        self.apply_correction(Edit { range: fix.range, text: fix.text, selection: end..end }, window, cx);
        self.autocorrect.last = Some(Corrected { range, typed, after: hash(&self.text) });
    }

    /// Backspace right after a correction puts back what was typed. Runs
    /// in the capture phase, before the text's own Backspace, and lets the
    /// key through otherwise.
    pub(super) fn on_backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.suggesting() { return; }
        let Some(corrected) = self.autocorrect.last.take() else { return };
        let selection = self.state.read(cx).selected_range();
        if selection != (corrected.range.end..corrected.range.end) || hash(&self.text) != corrected.after {
            return;
        }
        cx.stop_propagation();
        let end = corrected.range.start + corrected.typed.len();
        self.apply_correction(Edit { range: corrected.range, text: corrected.typed, selection: end..end }, window, cx);
    }

    /// Make a correction, as an undo step of its own.
    fn apply_correction(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        self.apply(edit, window, cx);
        if let Some(step) = self.state.read(cx).last_undo_step() {
            self.autocorrect.steps.insert(step);
        }
    }

    /// Undoing a correction leaves the cursor after what was typed (the
    /// edit selected the text it replaced, which undo would select again).
    pub(super) fn autocorrect_replayed(&mut self, event: &InputHistoryEvent, cx: &mut Context<Self>) {
        if event.undo && self.autocorrect.steps.contains(&event.step) {
            self.state.update(cx, |state, cx| {
                let end = state.selected_range().end;
                state.set_selected_range(end..end, cx);
            });
        }
    }

    /// The selection moved: a correction elsewhere can't be taken back.
    pub(super) fn autocorrect_selection_changed(&mut self) {
        if self.autocorrect.last.as_ref().is_some_and(|c| self.selection != (c.range.end..c.range.end)) {
            self.autocorrect.last = None;
        }
    }
}

#[cfg(test)]
mod tests;
