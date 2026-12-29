//! A reference stays where it is. Only explicit actions create editable copies.

use super::super::documents;
use super::*;
use crate::workspace::import::{Destination, Scope};
use gpui_kit::component::{Disableable as _, scroll::ScrollableElement as _};
use longhand_core::items::links;

impl ResearchView {
    pub(super) fn load_document(&mut self, cx: &mut Context<Self>) {
        let (root, path) = (self.root.clone(), self.path.clone());
        let task = cx.background_spawn(async move {
            let file = links::source(&root, &path).map_err(|e| e.to_string())?;
            documents::read(std::path::Path::new(&path), &file)
        });
        self.preview = Some(cx.spawn(async move |view, cx| {
            let result = task.await;
            // Closing the pane discards its preview.
            view.update(cx, |v, cx| {
                v.document = Some(result);
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn document_controls(&self, cx: &mut Context<Self>) -> Div {
        let page = self.document.as_ref().and_then(|p| p.as_ref().ok()).cloned();
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("convert-reference")
                    .small()
                    .label("Create editable page…")
                    .debug_selector(|| "convert-reference".into())
                    .disabled(page.is_none())
                    .on_click(cx.listener(move |view, _, window, cx| {
                        if let Some(page) = page.clone() {
                            view.workspace
                                .update(cx, |ws, cx| ws.convert_reference(view.path.clone(), page, window, cx))
                                .ok();
                        }
                    })),
            )
            .child(
                Button::new("import-reference")
                    .small()
                    .label("Import into manuscript…")
                    .debug_selector(|| "import-reference".into())
                    .disabled(self.location.is_none())
                    .on_click(cx.listener(|view, _, window, cx| {
                        let path = view.path.clone();
                        view.workspace
                            .update(cx, |ws, cx| {
                                ws.with_location(Scope::Manuscript, window, cx, move |ws, target, window, cx| {
                                    if let Destination::Manuscript(position) = target {
                                        match links::source(ws.root(), &path) {
                                            Ok(file) => ws.read_import(vec![file], position, window, cx),
                                            Err(error) => ws.report_error(error, cx),
                                        }
                                    }
                                });
                            })
                            .ok();
                    })),
            )
    }

    pub(super) fn document_body(&self, cx: &App) -> Div {
        let body = v_flex().gap_2().p_3().text_sm();
        let body = match &self.document {
            None => body.child("Reading document…"),
            Some(Err(error)) => body.child(
                div()
                    .text_color(cx.theme().danger)
                    .child(format!("Couldn't preview this file. {error}")),
            ),
            Some(Ok(page)) => body
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child("Read-only Markdown preview. Formatting may differ from the original."),
                )
                .children(page.warnings.iter().map(|w| div().text_xs().child(w.clone())))
                .child(div().child(page.text.clone())),
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .child(div().id("reference-preview").overflow_y_scrollbar().child(body))
    }
}
