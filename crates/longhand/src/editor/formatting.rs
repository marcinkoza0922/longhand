//! Apply formatting and verified source edits to the prose buffer.

use gpui_kit::*;
use gpui_kit::component::input::InputContent;
use longhand_core::format::{self, Edit, Inline};
use super::{SceneEditor, ToggleBold, ToggleItalic, ToggleQuote, InsertSceneBreak};

impl SceneEditor {
    pub(super) fn on_toggle_visible_break(
        &mut self, _: &super::ToggleVisibleBreak, window: &mut Window, cx: &mut Context<Self>,
    ) {
        let cursor = self.state.read(cx).selected_range().end;
        let Some(edit) = format::toggle_visible_break(&self.text, cursor) else { return };
        self.apply(edit, window, cx);
    }

    pub(super) fn apply(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        if self.block_suggesting(cx) || self.text.get(edit.range.clone()) == Some(&edit.text) { return; }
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
        // Empty Markdown pairs have no visible content to anchor concealment.
        // Use the same typing attributes as the other buttons (docs/spec/editor.md#edit-010).
        let key = match style { Inline::Emphasis => "italic", Inline::Strong => "bold" };
        // A single delimiter pair cannot span paragraphs or turn off a run's
        // explicit emphasis. Edit those passages one run at a time.
        if selection.is_empty()
            || self.text.get(selection.clone()).is_some_and(|s| s.contains(['\n', '⟪', '⟫']))
            || self.samples(cx).iter().any(|r| r.direct.get(key).is_some())
        {
            return self.draft_action(key, window, cx);
        }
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
        let direction = self.formatting_direction(cx);
        let edit = format::toggle_quote(&self.text, self.passage_range(cx));
        if !self.block_suggesting(cx) && self.text.get(edit.range.clone()) != Some(&edit.text) {
            self.formatting = true;
            self.move_pending_style(edit.selection.start);
            self.apply_direct(edit, window, cx);
            self.restore_formatting_direction(direction, cx);
        }
    }
}
