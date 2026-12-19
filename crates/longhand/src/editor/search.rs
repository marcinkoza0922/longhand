//! What Find and Replace in Project does in an open document
//! (`docs/design/editor/find-replace.md`): showing a match selected, and
//! replacing matches as one undo step, so annotations follow each edit
//! exactly and a revision pass marks them like any edit.

use std::ops::Range;

use gpui_kit::component::input::InputContent;
use gpui_kit::*;

use super::SceneEditor;

impl SceneEditor {
    /// Select `range` (bytes of the Markdown) and scroll to it. Doesn't move
    /// the keyboard.
    pub fn select_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        if self.text.get(range.clone()).is_none() {
            return;
        }
        self.set_cursor(range.start, window, cx);
        self.state.update(cx, |state, cx| state.set_selected_range(range.clone(), cx));
        self.update_selection(cx);
        self.flash_arrival(Some(range), cx);
    }

    /// Replace each `(range, text)` of the text, as one step to undo. Every
    /// range must still hold `found` (what the search found there); if one
    /// doesn't, nothing is changed and `false` is returned.
    pub fn replace_matches(
        &mut self,
        edits: &[(Range<usize>, String, String)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if edits.is_empty()
            || edits.iter().any(|(range, found, _)| self.text.get(range.clone()) != Some(found.as_str()))
        {
            return false;
        }
        let ranges: Vec<(Range<usize>, String)> =
            edits.iter().map(|(range, _, with)| (range.clone(), with.clone())).collect();
        // Where the last replacement ends once all are made: the
        // replacements before it shift it by how much they change.
        let last = edits.iter().max_by_key(|(range, _, _)| range.start);
        let end = last.map(|(range, _, with)| {
            let before = edits.iter().filter(|(r, _, _)| r.start < range.start);
            let (old, new) = before.fold((0, 0), |(old, new), (r, _, w)| (old + r.len(), new + w.len()));
            range.start.saturating_sub(old) + new + with.len()
        });
        self.edit_base = Some(self.text.clone());
        self.state.update(cx, |state, cx| {
            // Tokens must not cut through the ranges being replaced; they
            // are recomputed from the new text right after.
            state.set_tokens(InputContent::new(state.value()), cx).ok();
            state.replace_ranges(&ranges, window, cx);
            if let Some(end) = end {
                state.set_selected_range(end..end, cx);
            }
        });
        self.text_changed(cx);
        true
    }
}
