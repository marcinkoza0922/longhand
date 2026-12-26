//! Smart pair wrapping: typing a quote or bracket while text is selected
//! wraps the selection instead of replacing it, as a single undo step.

use gpui_kit::*;
use longhand_core::format::Edit;

use super::SceneEditor;
use super::modal::Mode;
use crate::config::Config;

fn wrap_pair(key_char: &str, autocorrect: bool) -> Option<(&'static str, &'static str)> {
    match key_char {
        "\"" if autocorrect => Some(("“", "”")),
        "'" if autocorrect => Some(("‘", "’")),
        "(" => Some(("(", ")")),
        "[" => Some(("[", "]")),
        _ => None,
    }
}

impl SceneEditor {
    /// Wrap a non-empty prose selection when the writer types `"`, `'`, `(` or
    /// `[` (curly quotes when `[editor] autocorrect` is on). Runs in the
    /// capture phase before the text input replaces the selection.
    pub(super) fn on_wrap_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.suggesting.is_some() { return; }
        if self.modal.mode != Mode::Insert || !self.text_focused(window, cx) {
            return;
        }
        let modifiers = &event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        let Some(key_char) = event.keystroke.key_char.as_deref() else {
            return;
        };
        let autocorrect = cx.try_global::<Config>().is_none_or(|c| c.editor.autocorrect);
        let Some((open, close)) = wrap_pair(key_char, autocorrect) else {
            return;
        };
        let state = self.state.read(cx);
        let selection = state.selected_range();
        if selection.is_empty() || state.selections().len() > 1 {
            return;
        }
        let Some(selected) = self.text.get(selection.clone()).map(str::to_owned) else {
            return;
        };
        cx.stop_propagation();
        let inner_start = selection.start + open.len();
        let inner_end = inner_start + selected.len();
        let wrapped = format!("{open}{selected}{close}");
        self.apply(Edit { range: selection, text: wrapped, selection: inner_start..inner_end }, window, cx);
    }
}
