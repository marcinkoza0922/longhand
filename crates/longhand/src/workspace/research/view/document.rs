//! A reference stays where it is. Only explicit actions create editable copies.

use super::super::documents;
use super::*;
use crate::workspace::import::{Destination, Scope};
use gpui_kit::component::Disableable as _;
use longhand_core::items::links;

use gpui_kit::base::SelectableText;
use longhand_core::search::Query;
use std::ops::Range;

pub(super) struct Preview {
    page: documents::Page,
    lines: Vec<Range<usize>>,
    pub(super) list: ListState,
}

impl Preview {
    fn new(page: documents::Page) -> Self {
        let mut start = 0;
        let lines: Vec<_> = page
            .text
            .split_inclusive('\n')
            .map(|line| {
                let end = start + line.trim_end_matches('\n').len();
                let range = start..end;
                start += line.len();
                range
            })
            .collect();
        let list = ListState::new(lines.len(), ListAlignment::Top, px(600.));
        Self { page, lines, list }
    }

    fn line(&self, row: usize) -> Option<&str> {
        self.page.text.get(self.lines.get(row)?.clone())
    }
}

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
                v.document = Some(result.map(Preview::new));
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn document_controls(&self, cx: &mut Context<Self>) -> Div {
        let page = self
            .document
            .as_ref()
            .and_then(|p| p.as_ref().ok())
            .map(|p| p.page.clone());
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("find-reference")
                    .small()
                    .label("Find…")
                    .disabled(page.is_none())
                    .on_click(cx.listener(|v, _, window, cx| v.find_document(window, cx))),
            )
            .child(
                Button::new("convert-reference")
                    .small()
                    .label("Create editable page…")
                    .debug_selector(|| "convert-reference".into())
                    .disabled(page.is_none())
                    .on_click(cx.listener(move |view, _, window, cx| {
                        if let Some(page) = page.clone() {
                            view.workspace
                                .update(cx, |ws, cx| {
                                    ws.convert_reference(view.path.clone(), page, window, cx)
                                })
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
                                ws.with_location(
                                    Scope::Manuscript,
                                    window,
                                    cx,
                                    move |ws, target, window, cx| {
                                        if let Destination::Manuscript(position) = target {
                                            match links::source(ws.root(), &path) {
                                                Ok(file) => {
                                                    ws.read_import(vec![file], position, window, cx)
                                                }
                                                Err(error) => ws.report_error(error, cx),
                                            }
                                        }
                                    },
                                );
                            })
                            .ok();
                    })),
            )
    }

    pub(super) fn find_document(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Ok(preview)) = &self.document else {
            return;
        };
        let text = preview.page.text.clone();
        let view = cx.entity().downgrade();
        self.workspace
            .update(cx, |ws, cx| {
                ws.prompt(
                    "Find in document",
                    "Text *",
                    String::new(),
                    "Find",
                    move |_, input, window, cx| {
                        let rows = passages(&text, input.trim())?;
                        // The reference may have closed while the prompt was open.
                        view.update(cx, |v, cx| v.show_matches(rows, window, cx))
                            .ok();
                        Ok(())
                    },
                    window,
                    cx,
                );
            })
            .ok();
    }

    pub(super) fn document_body(&self, cx: &Context<Self>) -> Div {
        let body = v_flex().gap_2().p_3().text_sm().flex_1().min_h_0();
        match &self.document {
            None => body.child("Reading document…"),
            Some(Err(error)) => body.child(
                div()
                    .text_color(cx.theme().danger)
                    .child(format!("Couldn't preview this file. {error}")),
            ),
            Some(Ok(preview)) => body
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(
                            "Read-only Markdown preview. Formatting may differ from the original.",
                        ),
                )
                .children(
                    preview
                        .page
                        .warnings
                        .iter()
                        .map(|w| div().text_xs().child(w.clone())),
                )
                .child(list(preview.list.clone(), cx.processor(Self::document_row)).size_full()),
        }
    }

    fn document_row(&mut self, row: usize, _: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(Ok(preview)) = &self.document else {
            return div().into_any_element();
        };
        let text = SharedString::from(preview.line(row).unwrap_or_default().to_owned());
        let mut content = SelectableText::new("prose", &text).in_paint_order();
        if let Some(range) = self.matches.highlight(row) {
            content = content
                .highlights([(
                    range.clone(),
                    HighlightStyle {
                        background_color: Some(cx.theme().selection),
                        ..Default::default()
                    },
                )])
                .reveal_range(range);
        }
        div()
            .id(row)
            .w_full()
            .min_h(rems(1.))
            .child(content)
            .into_any_element()
    }
}

fn passages(text: &str, input: &str) -> Result<Vec<search::Hit>, String> {
    let query = Query::new(input, Default::default()).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    for (row, line) in text.split('\n').enumerate() {
        for range in query.find(line) {
            if rows.len() == 1000 {
                return Err("Over 1,000 matches. Try a longer phrase.".into());
            }
            let start = line.ceil_char_boundary(range.start.saturating_sub(40));
            let label = line
                .get(start..)
                .unwrap_or_default()
                .chars()
                .take(120)
                .collect();
            rows.push(search::Hit::Document(row, range, label));
        }
    }
    if rows.is_empty() {
        return Err("No matching passages.".into());
    }
    Ok(rows)
}
