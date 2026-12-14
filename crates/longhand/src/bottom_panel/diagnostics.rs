//! The Diagnostics tab: the open document's spelling and grammar issues,
//! read live from its prose editor.

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::h_flex;
use gpui_kit::*;
use longhand_core::language::DiagnosticKind;

use super::{BottomPanel, Colors, empty, list_row};

impl BottomPanel {
    /// The open document's diagnostics as rows.
    pub(super) fn diagnostic_rows(&self, cx: &App) -> Vec<DiagnosticRow> {
        let Some(editor) = &self.editor else { return Vec::new() };
        let editor = editor.read(cx);
        let text = editor.text(cx);
        let mut line = 1;
        let mut counted = 0;
        editor
            .diagnostics()
            .iter()
            .enumerate()
            .map(|(index, d)| {
                let start = d.range.start.min(text.len());
                // Diagnostics are sorted by start, so count on from the last.
                if start >= counted {
                    line += text.get(counted..start).map_or(0, |s| s.matches('\n').count());
                    counted = start;
                }
                let flagged = text.get(d.range.clone()).unwrap_or_default();
                DiagnosticRow {
                    index,
                    line,
                    kind: d.kind,
                    message: d.message.clone(),
                    flagged: crate::editor::annotations::excerpt(flagged, 40),
                }
            })
            .collect()
    }

    pub(super) fn render_diagnostics(&mut self, rows: Vec<DiagnosticRow>, focused: bool, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        if self.editor.is_none() {
            return empty("Open a scene or a story-bible entry to see its spelling and grammar issues.", c);
        }
        if rows.is_empty() {
            return empty("No spelling or grammar issues in this document.", c);
        }
        let selected = self.diagnostics_selected.min(rows.len() - 1);
        let items: Vec<AnyElement> = rows
            .into_iter()
            .map(|row| {
                let ix = row.index;
                list_row(("diagnostic-row", ix), ix == selected, focused, c)
                    .debug_selector(move || format!("diagnostic-row-{ix}"))
                    .child(
                        h_flex()
                            .w_full()
                            .gap_3()
                            .text_sm()
                            .child(div().flex_none().w(px(56.)).text_xs().text_color(c.muted).child(format!("Line {}", row.line)))
                            .child(div().flex_none().w(px(76.)).text_xs().text_color(c.muted).child(kind_label(row.kind)))
                            .child(div().flex_1().min_w_0().truncate().child(row.message))
                            .child(div().flex_none().max_w(px(200.)).truncate().text_color(c.muted).child(format!("“{}”", row.flagged))),
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.diagnostics_selected = ix;
                        this.activate(window, cx);
                    }))
                    .into_any_element()
            })
            .collect();
        div()
            .id("diagnostics-list")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.list_scroll)
            .children(items)
            .vertical_scrollbar(&self.list_scroll)
            .into_any_element()
    }
}

/// A diagnostic as the Diagnostics tab lists it.
pub(super) struct DiagnosticRow {
    /// Its index among the editor's diagnostics.
    index: usize,
    /// 1-based line in the document's prose.
    line: usize,
    kind: DiagnosticKind,
    message: String,
    flagged: String,
}

fn kind_label(kind: DiagnosticKind) -> &'static str {
    match kind {
        DiagnosticKind::Spelling => "Spelling",
        DiagnosticKind::Grammar => "Grammar",
        DiagnosticKind::Punctuation => "Punctuation",
        DiagnosticKind::Style => "Style",
        DiagnosticKind::Other => "Other",
    }
}

