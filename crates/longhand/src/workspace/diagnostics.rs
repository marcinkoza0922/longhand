//! Spelling and grammar in the workspace
//! (`docs/design/editor/language-tools.md`): the status bar's count of the
//! open document's issues.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

use super::Workspace;
use crate::editor::NextDiagnostic;

impl Workspace {
    /// "3 issues" for the open scene or sheet, if it has any; clicking it
    /// goes to the next one.
    pub(super) fn render_diagnostic_count(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let editor = self.prose_editor(cx)?;
        let count = editor.read(cx).diagnostics().len();
        if count == 0 {
            return None;
        }
        let label = if count == 1 { "1 issue".to_owned() } else { format!("{count} issues") };
        Some(
            Button::new("diagnostic-count")
                .ghost()
                .xsmall()
                .label(label)
                .tooltip(crate::keys::tooltip("Go to the next spelling or grammar issue", &NextDiagnostic, cx))
                .on_click(move |_, window, cx| {
                    editor.update(cx, |editor, cx| {
                        editor.focus(window, cx);
                        editor.go_to_diagnostic(true, window, cx);
                    });
                }),
        )
    }
}
