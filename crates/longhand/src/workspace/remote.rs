//! Remotes in the workspace (`docs/design/version-control/milestone-9.md#remotes`):
//! pushing in the background, and the push's state in the status bar. The
//! remote itself is set on Project settings' Version control page
//! (`novel_settings`), which `VersionControlSettings` opens.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::vcs::remote::{self, PushError};

use super::Workspace;

mod update;

actions!(
    workspace,
    [
        /// Push the project to its remote.
        Push,
        /// Fetch and preview work from the other computer.
        CheckForChanges,
        /// Project settings at the Version control page: the remote, pushing
        /// after each commit, and the size limits.
        VersionControlSettings,
    ]
);

/// A push's progress, for the status bar.
#[derive(Debug, Clone, Default)]
pub(super) enum PushState {
    #[default]
    Idle,
    Running,
    Done,
    /// The short message, and git's whole message for the tooltip.
    Failed(SharedString, Option<SharedString>),
}

impl Workspace {
    pub(super) fn on_push(&mut self, _: &Push, _: &mut Window, cx: &mut Context<Self>) {
        if self.vcs.is_none() {
            return self.report("This project isn't under version control.".into(), cx);
        }
        self.push(cx);
    }

    /// Push in the background. One asked for while another runs waits for
    /// it (only one waits).
    pub(super) fn push(&mut self, cx: &mut Context<Self>) {
        if self.update_preview.upgrade().is_some() {
            return;
        }
        if matches!(self.push_state, PushState::Running) {
            self.push_again = true;
            return;
        }
        self.push_state = PushState::Running;
        cx.notify();
        let root = self.project.root().to_path_buf();
        let backups = self.backups.clone();
        let task = cx.background_spawn(async move { backups.push(&root) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            this.update(cx, |this, cx| {
                this.push_state = match &result {
                    Ok(()) => PushState::Done,
                    Err(e) => PushState::Failed(e.to_string().into(), e.details().map(|d| d.to_owned().into())),
                };
                if let Err(PushError::Failed(details) | PushError::Rejected(details)) = &result {
                    eprintln!("longhand: push failed: {details}");
                }
                if std::mem::take(&mut this.push_again) {
                    this.push(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// After one of the app's commits: push if the project asks for it and
    /// has somewhere to push to.
    pub(super) fn after_commit(&mut self, cx: &mut Context<Self>) {
        if !self.project.manifest.versioning.auto_push {
            return;
        }
        let has_remote = remote::remote_url(self.project.root()).ok().flatten().is_some();
        if has_remote {
            self.push(cx);
        }
    }

    /// The push's state for the status bar: its text, color and tooltip.
    pub(super) fn render_push_status(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let theme = component::ActiveTheme::theme(cx);
        let (text, color, tooltip): (SharedString, Hsla, Option<SharedString>) = match &self.push_state {
            PushState::Idle => return None,
            PushState::Running => ("Pushing…".into(), theme.muted_foreground, None),
            PushState::Done => (format!("Pushed to {}", remote::REMOTE).into(), theme.muted_foreground, None),
            PushState::Failed(message, details) => {
                (format!("Push failed: {message}").into(), theme.danger, details.clone().or_else(|| Some(message.clone())))
            }
        };
        Some(
            div()
                .id("push-status")
                .text_color(color)
                .child(text)
                .when_some(tooltip, |this, tip| this.tooltip(crate::keys::tip(tip))),
        )
    }
}
