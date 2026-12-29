//! The project archive dialog: one question, whether to include the
//! history (`docs/design/import-export/export.md`, "Project archives").

use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{ActiveTheme as _, v_flex};
use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder as _;

use super::{ARCHIVE_HELP, CONTEXT, help};

/// The project archive's one question: whether to include the history.
pub struct ArchiveDialog {
    pub include_history: bool,
    pub include_linked: bool,
    pub links: Vec<String>,
    focus: FocusHandle,
}

impl ArchiveDialog {
    pub fn new(include_history: bool, cx: &mut Context<Self>) -> Self {
        Self { include_history, include_linked: false, links: Vec::new(), focus: cx.focus_handle() }
    }

    fn on_help(&mut self, _: &crate::workspace::Help, window: &mut Window, cx: &mut Context<Self>) {
        help(ARCHIVE_HELP, window, cx);
    }
}

impl Focusable for ArchiveDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ArchiveDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        v_flex()
            .id("archive-dialog")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_help))
            .gap_3()
            .child(div().text_sm().text_color(muted).child(
                "The whole project folder in one .longhand.zip file, to keep as a backup or open on another computer. \
                 Includes ignored and held-back files. The exports folder is left out.",
            ))
            .when(!self.links.is_empty(), |view| view
                .child(Checkbox::new("archive-linked").label("Include linked research files").checked(self.include_linked).on_click(
                    cx.listener(|this, checked: &bool, _, cx| {
                        this.include_linked = *checked;
                        cx.notify();
                    }),
                ))
                .child(div().text_xs().text_color(muted).child(format!("{} linked files", self.links.len())))
                .when(self.include_linked, |view| view.child(div().id("linked-list").max_h_32().overflow_y_scroll().child(self.links.join("\n")))))
            .child(Checkbox::new("archive-history").label("Include history").checked(self.include_history).on_click(
                cx.listener(|this, checked: &bool, _, cx| {
                    this.include_history = *checked;
                    cx.notify();
                }),
            ))
            .child(div().text_xs().text_color(muted).child(
                "Include history to recover earlier drafts and snapshots. Without it you keep only the current files. \
                 An archive beside the project may be on the same disk. Choose a different drive for a backup.",
            ))
            .child(div().text_xs().text_color(muted).child(
                "To check the backup, use Open project archive and unpack it in another folder. It keeps this project's identity.",
            ))
    }
}
