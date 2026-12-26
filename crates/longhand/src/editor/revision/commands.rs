//! Keep or revert a previous edit as one undo step.

use gpui_kit::*;
use longhand_core::annotation::MarkSnapshot;
use longhand_core::format::Edit;

use super::super::SceneEditor;
use super::super::links::Target;
use super::{AcceptRevisionMark, MarkChange, RevertRevisionMark, is_mark};

impl SceneEditor {
    /// Accept a mark, as a step of the undo history.
    pub fn accept_revision_mark(&mut self, id: &str, cx: &mut Context<Self>) {
        let before: MarkSnapshot =
            self.annotations.annotations.revision_marks().into_iter().filter(|(a, _)| a.id == id).collect();
        if !self.annotations.annotations.accept_mark(id) {
            return;
        }
        let step = self.state.update(cx, |state, _| state.push_undo_marker());
        self.revision.step = None;
        self.revision.history.insert(step, MarkChange { ids: vec![id.to_owned()], before, after: Vec::new() });
        self.annotations_changed(cx);
    }

    /// Revert a mark: put its original back, as one undo step with the mark
    /// dropped.
    pub fn revert_revision_mark(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((range, original)) = self.annotations.annotations.revert_edit(id) else { return };
        let Some(mark) = self.annotations.annotations.get(id) else { return };
        let Some(anchor) = &mark.anchor else { return };
        if mark.original.is_none() || self.text.get(range.clone()) != Some(anchor.quote.as_str()) {
            return;
        }
        if self.text.get(range.clone()) == Some(original.as_str()) {
            return self.accept_revision_mark(id, cx);
        }
        self.revision.pending_revert = Some(id.to_owned());
        let end = range.start + original.len();
        self.apply(Edit { range, text: original, selection: end..end }, window, cx);
    }

    /// The mark a command acts on: the one whose card is shown, else the
    /// smallest under the cursor.
    pub(in crate::editor) fn mark_for_command(&self, cx: &App) -> Option<String> {
        if !self.visibility.revisions() {
            return None;
        }
        if let Some(Target::Annotation { id, .. }) = self.shown_card()
            && self.annotations.annotations.get(id).is_some_and(is_mark)
        {
            return Some(id.clone());
        }
        let offset = self.selection(cx).start;
        self.annotations.at(offset, is_mark).map(|(a, _)| a.id.clone())
    }

    fn on_accept_revision_mark(&mut self, _: &AcceptRevisionMark, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.mark_for_command(cx) {
            self.accept_revision_mark(&id, cx);
        }
    }

    fn on_revert_revision_mark(&mut self, _: &RevertRevisionMark, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.mark_for_command(cx) {
            self.revert_revision_mark(&id, window, cx);
        }
    }

    /// Register the revision commands on the editor's root element.
    pub(in crate::editor) fn revision_actions(div: Div, cx: &mut Context<Self>) -> Div {
        div            .on_action(cx.listener(Self::on_accept_revision_mark))
            .on_action(cx.listener(Self::on_revert_revision_mark))
    }
}
