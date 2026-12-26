//! Spelling and grammar in the workspace
//! (`docs/design/editor/language-tools.md`): the status bar's count of the
//! open document's issues.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

use super::{ShowDiagnostics, Workspace};

impl Workspace {
    pub(super) fn render_diagnostic_count(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let editor = self.prose_editor(cx)?;
        let count = if let Some(crate::binder::BinderRef::Entity(id)) = self.pane.target() {
            let doc=longhand_core::review::Document::Entry(id.clone());
            let fields=self.story_doc.feedback.rows.iter().filter(|r|r.diagnostic.is_some() && r.summary.locations.iter().any(|l|l.document==doc && l.field.is_some())).count();
            editor.read(cx).diagnostics().len()+fields
        } else {editor.read(cx).diagnostics().len()};
        if count == 0 {
            return None;
        }
        let label = format!("Spelling and grammar · {count}");
        Some(
            div().debug_selector(|| "diagnostic-count".into()).child(
                Button::new("diagnostic-count")
                    .ghost()
                    .xsmall()
                    .label(label)
                    .tooltip(crate::keys::tooltip("Show spelling and grammar in Issues", &ShowDiagnostics, cx))
                    .on_click(|_, window, cx| window.dispatch_action(ShowDiagnostics.boxed_clone(), cx)),
            ),
        )
    }
}
