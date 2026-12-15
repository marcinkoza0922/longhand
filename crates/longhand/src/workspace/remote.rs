//! Remotes in the workspace (`docs/design/version-control/milestone-9.md#remotes`):
//! the Version control settings dialog, pushing in the background, and the
//! push's state in the status bar.

use std::cell::Cell;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::vcs::remote::{self, PushError};

use super::Workspace;
use crate::vcs_dialog::{VcsDialog, VcsInit};

actions!(
    workspace,
    [
        /// Push the project to its remote.
        Push,
        /// The remote, pushing after each commit, and the size limits.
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
        if matches!(self.push_state, PushState::Running) {
            self.push_again = true;
            return;
        }
        self.push_state = PushState::Running;
        cx.notify();
        let root = self.project.root().to_path_buf();
        let task = cx.background_spawn(async move { remote::push(&root) });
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

    pub(super) fn on_version_control_settings(
        &mut self,
        _: &VersionControlSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.vcs.is_none() {
            return self.report("This project isn't under version control.".into(), cx);
        }
        let git = remote::git_available();
        let init = VcsInit {
            git,
            remote: remote::remote_url(self.project.root()).ok().flatten(),
            versioning: self.project.manifest.versioning.clone(),
        };
        let dialog = cx.new(|cx| VcsDialog::new(init, window, cx));
        let this = cx.entity().downgrade();
        let first = Cell::new(true);
        window.open_dialog(cx, move |d, window, cx| {
            if first.replace(false) {
                let focus = dialog.read(cx).first_field(cx);
                window.focus(&focus, cx);
            }
            let (this, content) = (this.clone(), dialog.clone());
            d.title("Version control settings")
                .w(px(520.))
                .child(dialog.clone())
                .footer(
                    DialogFooter::new()
                        .child(DialogClose::new().trigger(|button| button.label("Cancel")))
                        .child(DialogAction::new().child(Button::new("vcs-ok").primary().label("Save"))),
                )
                .on_ok(move |_, _, cx| {
                    let choice = content.read(cx).choice(cx);
                    match choice {
                        Ok(choice) => {
                            this.update(cx, |this, cx| this.apply_vcs_choice(choice, cx)).ok();
                            true
                        }
                        Err(message) => {
                            this.update(cx, |this, cx| this.report(message.into(), cx)).ok();
                            false
                        }
                    }
                })
        });
    }

    pub(super) fn apply_vcs_choice(&mut self, choice: crate::vcs_dialog::VcsChoice, cx: &mut Context<Self>) {
        if let Some(url) = &choice.remote
            && let Err(e) = remote::set_remote_url(self.project.root(), url.as_deref())
        {
            return self.report(format!("The remote couldn't be set: {e}").into(), cx);
        }
        if let Err(e) = self.project.set_versioning(choice.versioning) {
            return self.report_error(e, cx);
        }
        self.report_info("Version control settings saved.".into(), None, cx);
        // New limits may let held-back files through, or hold others back.
        self.schedule_commit(cx);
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
