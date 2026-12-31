//! Feedback lost during a text edit, grouped by the editor's undo step.

use std::collections::HashMap;

use gpui_base::input::InputHistoryEvent;
use gpui_kit::{App, Context};
use longhand_core::annotation::Ignored;

use super::SceneEditor;

mod passages;

#[derive(Default)]
pub(super) struct FeedbackHistory {
    passages: passages::History,
    step: Option<u64>,
    decisions: Vec<Ignored>,
    retired: HashMap<u64, Vec<Ignored>>,
}

impl SceneEditor {
    /// Several text changes can share a step. Capture the original positions once.
    pub(super) fn begin_feedback_edits(&mut self, replay: bool, cx: &App) {
        if replay {
            return;
        }
        let step = self.state.read(cx).last_undo_step();
        if step.is_none() || step != self.feedback_history.step {
            self.feedback_history.step = step;
            self.feedback_history
                .passages
                .begin(&self.annotations.annotations, &self.findings.passages);
            self.feedback_history.decisions = self.annotations().ignored().to_vec();
        }
    }

    pub(super) fn end_feedback_edits(&mut self, replay: bool) {
        if replay {
            return;
        }
        let Some(step) = self.feedback_history.step else {
            return;
        };
        self.feedback_history.passages.record_losses(
            step,
            &self.annotations.annotations,
            &self.findings.passages,
        );
        let retired: Vec<_> = self
            .feedback_history
            .decisions
            .iter()
            .filter(|i| {
                !self
                    .annotations()
                    .ignored()
                    .iter()
                    .any(|current| current.id == i.id)
            })
            .cloned()
            .collect();
        if !retired.is_empty() {
            self.feedback_history.retired.insert(step, retired);
        }
    }

    /// The editor has already replayed the text. Restore the associated feedback.
    pub(super) fn feedback_history_replayed(
        &mut self,
        event: &InputHistoryEvent,
        cx: &mut Context<Self>,
    ) {
        self.feedback_history.step = None;
        if event.undo
            && self.feedback_history.passages.restore(
                event.step,
                &mut self.annotations.annotations,
                &mut self.findings.passages,
                &self.text,
            )
        {
            self.sync_finding_marks(cx);
            self.annotations_changed(cx);
        }
        if let Some(retired) = self.feedback_history.retired.get(&event.step) {
            let mut current = self.annotations().ignored().to_vec();
            current.retain(|i| !retired.iter().any(|old| old.id == i.id));
            if event.undo {
                current.extend(retired.iter().cloned());
            }
            self.set_ignored(current, cx);
        }
    }
}
