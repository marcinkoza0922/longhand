//! Apply formatting and verified source edits to the prose buffer.

use gpui_kit::*;
use gpui_kit::component::input::InputContent;
use longhand_core::format::{self, Edit, Inline};
use super::{SceneEditor, ToggleBold, ToggleItalic, ToggleQuote, InsertSceneBreak};

impl SceneEditor {
    pub(super) fn apply(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        if self.block_suggesting(cx) { return; }
        self.apply_direct(edit, window, cx);
    }

    pub(super) fn apply_direct(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_base = Some(self.text.clone());
        self.state.update(cx, |state, cx| {
            // Tokens must not cut through the range being replaced; they are
            // recomputed from the new text right after.
            state.set_tokens(InputContent::new(state.value()), cx).ok();
            state.divert_edits(false);
            state.set_selected_range(edit.range.clone(), cx);
            state.replace(edit.text.clone(), window, cx);
            state.divert_edits(self.suggesting.is_some());
            state.set_selected_range(edit.selection.clone(), cx);
        });
        self.text_changed(cx);
    }

    pub(super) fn toggle_inline(&mut self, style: Inline, window: &mut Window, cx: &mut Context<Self>) {
        let direction = self.formatting_direction(cx);
        let selection = self.passage_range(cx);
        let edit = format::toggle_inline(&self.text, selection, style);
        if !self.block_suggesting(cx) {
            self.apply_direct(edit, window, cx);
            self.restore_formatting_direction(direction, cx);
        }
    }

    pub(super) fn on_toggle_italic(&mut self, _: &ToggleItalic, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_inline(Inline::Emphasis, window, cx);
    }

    pub(super) fn on_toggle_bold(&mut self, _: &ToggleBold, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_inline(Inline::Strong, window, cx);
    }

    pub(super) fn on_scene_break(&mut self, _: &InsertSceneBreak, window: &mut Window, cx: &mut Context<Self>) {
        let cursor = self.state.read(cx).selected_range().end;
        let edit = format::insert_scene_break(&self.text, cursor);
        self.apply(edit, window, cx);
    }

    pub(super) fn on_toggle_quote(&mut self, _: &ToggleQuote, window: &mut Window, cx: &mut Context<Self>) {
        let selection = self.state.read(cx).selected_range();
        let edit = format::toggle_quote(&self.text, selection);
        self.apply(edit, window, cx);
    }
}
