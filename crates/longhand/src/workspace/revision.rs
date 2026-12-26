//! Scene reviews and visibility of retained previous edits.
use gpui_kit::*;
use super::Workspace;

mod progress;

actions!(workspace, [ToggleRevisionMarks]);

impl Workspace {
    pub(super) fn on_toggle_revision_marks(&mut self, _: &ToggleRevisionMarks, _: &mut Window, cx: &mut Context<Self>) {
        self.toggle_marks(|m| &mut m.hide_revision_marks, cx);
    }


    pub(super) fn revision_actions(div: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        Self::progress_actions(div, cx).on_action(cx.listener(Self::on_toggle_revision_marks))
    }
}
