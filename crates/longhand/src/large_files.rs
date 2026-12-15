//! The Large files dialog (`docs/design/version-control/milestone-9.md#large-files`):
//! the files held back from commits for being over a size limit, largest
//! first, each with what can be done about it: shrink it (images), commit it
//! anyway, or leave it out of version control.
//!
//! The dialog reads the list from the workspace each time it is drawn, so it
//! follows the commits each action makes.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::vcs::HoldReason;

use crate::research_dialog::size_label;
use crate::workspace::Workspace;

/// What the writer chose for a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LargeFileAction {
    Shrink,
    CommitAnyway,
    LeaveOut,
}

pub struct LargeFilesDialog {
    workspace: WeakEntity<Workspace>,
    focus: FocusHandle,
    _subscription: Subscription,
}

impl LargeFilesDialog {
    pub fn new(workspace: Entity<Workspace>, cx: &mut Context<Self>) -> Self {
        // Each action commits, which changes the list.
        let subscription = cx.observe(&workspace, |_, _, cx| cx.notify());
        Self { workspace: workspace.downgrade(), focus: cx.focus_handle(), _subscription: subscription }
    }
}

impl Focusable for LargeFilesDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for LargeFilesDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let held = self.workspace.upgrade().map(|ws| ws.read(cx).held_back().to_vec()).unwrap_or_default();
        let limits = self.workspace.upgrade().map(|ws| ws.read(cx).versioning().clone()).unwrap_or_default();
        if held.is_empty() {
            return v_flex()
                .id("large-files")
                .track_focus(&self.focus)
                .child(div().text_sm().text_color(muted).child("Every file is versioned: none is over the size limits."));
        }
        let rows = held.into_iter().enumerate().map(|(ix, file)| {
            let reason = match file.reason {
                HoldReason::FileTooLarge => format!("over the {} MB limit for one file", limits.max_file_mb),
                HoldReason::BinariesTooLarge => format!("binaries would pass {} MB in all", limits.max_binaries_mb),
            };
            let image = longhand_core::research::is_image(std::path::Path::new(&file.path));
            let button = |id: &'static str, label: &'static str, tip: &'static str, action: LargeFileAction, cx: &mut Context<Self>| {
                let (workspace, path) = (self.workspace.clone(), file.path.clone());
                Button::new((id, ix)).xsmall().label(label).tooltip(tip).on_click(cx.listener(move |_, _, window, cx| {
                    workspace.update(cx, |ws, cx| ws.large_file_action(&path, action, window, cx)).ok();
                }))
            };
            let shrink = image.then(|| {
                button("large-shrink", "Shrink…", "Convert or scale down the project's copy", LargeFileAction::Shrink, cx).primary()
            });
            h_flex()
                .gap_2()
                .py_1()
                .border_b_1()
                .border_color(border)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().truncate().child(file.path.clone()))
                        .child(div().text_xs().text_color(muted).child(format!("{} · {reason}", size_label(file.size)))),
                )
                .children(shrink)
                .child(button("large-commit", "Commit anyway", "Version it as it is (allow_large)", LargeFileAction::CommitAnyway, cx))
                .child(button("large-leave", "Leave out", "Keep it in the folder, unversioned (.gitignore)", LargeFileAction::LeaveOut, cx))
                .into_any_element()
        });
        v_flex()
            .id("large-files")
            .track_focus(&self.focus)
            .gap_2()
            .child(div().text_sm().text_color(muted).child(
                "These files are held back from commits: once committed, a file stays in the history for good, \
                 however it changes later. Left out, a file stays in the folder but isn't versioned or archived.",
            ))
            .child(v_flex().children(rows.collect::<Vec<_>>()))
    }
}
