//! The revision mark commands: accepting and reverting a mark or a whole
//! pass, and moving between marks.

use std::ops::Range;

use gpui_kit::*;
use longhand_core::annotation::MarkSnapshot;
use longhand_core::format::Edit;

use super::super::SceneEditor;
use super::super::links::Target;
use super::{AcceptRevisionMark, MarkChange, NextRevisionMark, PreviousRevisionMark, RevertRevisionMark, is_mark};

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

    /// Accept every mark of a pass in this scene, as one undo step. Returns
    /// how many.
    pub fn accept_revision_pass(&mut self, pass: &str, cx: &mut Context<Self>) -> usize {
        let before: MarkSnapshot = (self.annotations.annotations.revision_marks().into_iter())
            .filter(|(a, _)| a.pass.as_deref() == Some(pass))
            .collect();
        let ids = self.annotations.annotations.accept_pass(pass);
        if ids.is_empty() {
            return 0;
        }
        let step = self.state.update(cx, |state, _| state.push_undo_marker());
        self.revision.step = None;
        let n = ids.len();
        self.revision.history.insert(step, MarkChange { ids, before, after: Vec::new() });
        self.annotations_changed(cx);
        n
    }

    /// Revert a mark: put its original back, as one undo step with the mark
    /// dropped. The edit isn't marked, even with a pass active.
    pub fn revert_revision_mark(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some((range, original)) = self.annotations.annotations.revert_edit(id) else { return };
        if self.text.get(range.clone()) == Some(original.as_str()) {
            return self.accept_revision_mark(id, cx);
        }
        self.revision.pending_revert = Some(id.to_owned());
        let end = range.start + original.len();
        self.apply(Edit { range, text: original, selection: end..end }, window, cx);
    }

    /// The marks in text order, for moving between them.
    fn navigable_marks(&self) -> Vec<(String, Range<usize>)> {
        let mut marks: Vec<_> = (self.annotations.annotations.iter())
            .filter(|(a, _)| a.is_revision())
            .filter_map(|(a, r)| Some((a.id.clone(), r?.clone())))
            .collect();
        marks.sort_by_key(|(_, r)| (r.start, r.end));
        marks
    }

    /// Whether there is a mark to move to.
    pub(in crate::editor) fn has_marks_to_visit(&self) -> bool {
        self.visibility.revisions() && !self.navigable_marks().is_empty()
    }

    /// Move to the next or previous mark, wrapping around, and show its card.
    fn step_revision_mark(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.visibility.revisions() {
            return;
        }
        let all = self.navigable_marks();
        let at = self.selection(cx).start;
        let found = if forward {
            all.iter().find(|(_, r)| r.start > at).or_else(|| all.first())
        } else {
            all.iter().rev().find(|(_, r)| r.start < at).or_else(|| all.last())
        };
        if let Some((id, _)) = found.cloned() {
            self.reveal_annotation(&id, window, cx);
        }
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

    fn on_next_revision_mark(&mut self, _: &NextRevisionMark, window: &mut Window, cx: &mut Context<Self>) {
        self.step_revision_mark(true, window, cx);
    }

    fn on_previous_revision_mark(&mut self, _: &PreviousRevisionMark, window: &mut Window, cx: &mut Context<Self>) {
        self.step_revision_mark(false, window, cx);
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
        div.on_action(cx.listener(Self::on_next_revision_mark))
            .on_action(cx.listener(Self::on_previous_revision_mark))
            .on_action(cx.listener(Self::on_accept_revision_mark))
            .on_action(cx.listener(Self::on_revert_revision_mark))
    }
}
