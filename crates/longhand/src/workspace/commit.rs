//! Version control: the commit after the writer goes idle, checkpoints, and
//! the commit on exit.

use gpui_kit::*;
use longhand_core::vcs::CommitOutcome;

use super::{Checkpoint, IDLE_COMMIT_DELAY, Workspace};
use crate::binder::BinderRef;

#[derive(Debug, Clone)]
pub(super) enum CommitState {
    Idle,
    Running,
    Done(SharedString),
    Failed(SharedString),
}

impl Workspace {
    /// Commit after [`IDLE_COMMIT_DELAY`] without further edits.
    pub(super) fn schedule_commit(&mut self, cx: &mut Context<Self>) {
        if self.vcs.is_none() {
            return;
        }
        self.idle_commit = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(IDLE_COMMIT_DELAY).await;
            this.update(cx, |this, cx| this.commit(None, cx)).ok();
        }));
    }

    /// Save, then commit everything in the background.
    pub(super) fn commit(&mut self, message: Option<String>, cx: &mut Context<Self>) {
        self.save_now(cx);
        self.idle_commit = None;
        let Some(vcs) = self.vcs.clone() else { return };
        let author_name = self.project.manifest.author.clone();
        let limits = self.project.manifest.versioning.clone();
        self.commit_state = CommitState::Running;
        cx.notify();
        let task = cx.background_spawn(async move {
            let mut vcs = vcs.lock().unwrap_or_else(|e| e.into_inner());
            let author = vcs.author(&author_name);
            vcs.commit_all(message.as_deref(), &author, &limits)
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| this.commit_finished(result, cx)).ok();
        })
        .detach();
    }

    /// Save and commit now, on this thread: before a large change, and on exit.
    /// `false` if the commit failed (the status bar says so); without
    /// version control there is nothing to fail.
    pub(super) fn commit_blocking(&mut self, message: Option<String>, cx: &mut Context<Self>) -> bool {
        self.save_now(cx);
        self.idle_commit = None;
        let Some(vcs) = self.vcs.clone() else { return true };
        let result = {
            let mut vcs = vcs.lock().unwrap_or_else(|e| e.into_inner());
            let author = vcs.author(&self.project.manifest.author);
            vcs.commit_all(message.as_deref(), &author, &self.project.manifest.versioning)
        };
        let committed = result.is_ok();
        self.commit_finished(result, cx);
        committed
    }

    /// Commit the project as it is, before something is replaced or deleted,
    /// so it can be had back from the history. `false` if that failed: then
    /// the caller does nothing, and the status bar says what (`not_done`,
    /// such as "Nothing was replaced") and why.
    pub(super) fn commit_first(&mut self, not_done: &str, cx: &mut Context<Self>) -> bool {
        let committed = self.commit_blocking(None, cx);
        if !committed {
            self.report(format!("{not_done}: the project as it is now couldn't be committed first.").into(), cx);
        }
        committed
    }

    /// [`Self::commit_first`] for deleting `item`. `None` too if it has
    /// edits that can't be saved, so the commit wouldn't have them: the
    /// writer was asked about those (`ask_to_delete`), but its file may have
    /// changed on disk since.
    pub(super) fn commit_before_deleting(&mut self, item: &BinderRef, cx: &mut Context<Self>) -> Option<super::binder_undo::Pending> {
        let name = self.title_of(item).unwrap_or_else(|| item.id().to_string());
        if !self.save_to_delete(item, cx) {
            self.report(format!("“{name}” wasn't deleted: it has edits that can't be saved.").into(), cx);
            return None;
        }
        if !self.commit_first(&format!("“{name}” wasn't deleted"), cx) {
            return None;
        }
        self.before_removal(item, false, cx)
    }

    pub(super) fn commit_finished(&mut self, result: longhand_core::Result<CommitOutcome>, cx: &mut Context<Self>) {
        match result {
            Ok(outcome) => {
                if let Some(summary) = outcome.summary {
                    self.commit_state = CommitState::Done(summary.into());
                    self.history_changed(cx);
                    self.after_commit(cx);
                } else if matches!(self.commit_state, CommitState::Running) {
                    self.commit_state = CommitState::Idle;
                }
                for held in &outcome.held_back {
                    eprintln!("longhand: not versioned (too large): {} ({} bytes)", held.path, held.size);
                }
                self.held_back = outcome.held_back;
            }
            Err(e) => self.commit_state = CommitState::Failed(e.to_string().into()),
        }
        cx.notify();
    }

    pub(super) fn on_checkpoint(&mut self, _: &Checkpoint, window: &mut Window, cx: &mut Context<Self>) {
        if self.vcs.is_none() {
            return self.report("This project isn't under version control.".into(), cx);
        }
        self.prompt(
            "Checkpoint",
            "Describe this checkpoint (optional)",
            String::new(),
            "Checkpoint",
            |this, message, _, cx| {
                this.commit(Some(message), cx);
                Ok(())
            },
            window,
            cx,
        );
    }
}
