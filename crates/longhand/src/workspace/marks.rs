//! View › Marks. Clean page temporarily covers the per-kind switches.

use gpui_kit::*;

use super::Workspace;
use crate::editor::MarkSettings;

actions!(workspace, [ToggleHighlightMarks, ToggleCleanPage, ToggleLinkMarks, ToggleCommentMarks, ToggleSuggestionMarks, ToggleDiagnosticMarks,]);

impl Workspace {
    pub(super) fn mark_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        div.on_action(cx.listener(|this, _: &ToggleCleanPage, _, cx| {
            this.marks.clean_page = !this.marks.clean_page;
            this.marks_changed(cx);
        }))
        .on_action(cx.listener(|this, _: &ToggleHighlightMarks, _, cx| {
            this.marks.hide_highlights = !this.marks.hide_highlights;
            this.marks_changed(cx);
        }))
        .on_action(cx.listener(|this, _: &ToggleLinkMarks, _, cx| {
            this.toggle_marks(|m| &mut m.hide_links, cx);
        }))
        .on_action(cx.listener(|this, _: &ToggleCommentMarks, _, cx| {
            this.toggle_marks(|m| &mut m.hide_comments, cx);
        }))
        .on_action(cx.listener(|this, _: &ToggleSuggestionMarks, _, cx| {
            this.toggle_marks(|m| &mut m.hide_suggestions, cx);
        }))
        .on_action(cx.listener(|this, _: &ToggleDiagnosticMarks, _, cx| {
            this.toggle_marks(|m| &mut m.hide_diagnostics, cx);
        }))
    }

    /// Checking a kind on a clean page leaves Clean page and shows that kind.
    pub(super) fn toggle_marks(&mut self, field: fn(&mut MarkSettings) -> &mut bool, cx: &mut Context<Self>) {
        let clean = std::mem::take(&mut self.marks.clean_page);
        let hidden = field(&mut self.marks);
        *hidden = !clean && !*hidden;
        self.marks_changed(cx);
    }

    fn marks_changed(&self, cx: &mut Context<Self>) {
        self.sync_marks(cx);
        self.persist_ui_state(cx);
        cx.notify();
    }

    pub(super) fn sync_marks(&self, cx: &mut Context<Self>) {
        // The menu bar observes the current project's switches.
        if cx.try_global::<MarkSettings>() != Some(&self.marks) {
            cx.set_global(self.marks);
        }
        for editor in self.prose_editors(cx) {
            editor.update(cx, |editor, cx| editor.set_mark_settings(self.marks, cx));
        }
    }
}
