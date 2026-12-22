//! Spelling and grammar in the workspace
//! (`docs/design/editor/language-tools.md`): the status bar's count of the
//! open document's issues.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

use super::{ShowDiagnostics, Workspace};

impl Workspace {
    /// "3 issues" for the open scene or sheet, if it has any; clicking it
    /// opens the bottom panel to Project review at the first issue.
    pub(super) fn render_diagnostic_count(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let editor = self.prose_editor(cx)?;
        let count = editor.read(cx).diagnostics().len();
        if count == 0 {
            return None;
        }
        let label = if count == 1 { "1 issue".to_owned() } else { format!("{count} issues") };
        Some(
            div().debug_selector(|| "diagnostic-count".into()).child(
                Button::new("diagnostic-count")
                    .ghost()
                    .xsmall()
                    .label(label)
                    .tooltip(crate::keys::tooltip("Open spelling and grammar issues in Project review", &ShowDiagnostics, cx))
                    .on_click(|_, window, cx| window.dispatch_action(ShowDiagnostics.boxed_clone(), cx)),
            ),
        )
    }
}
