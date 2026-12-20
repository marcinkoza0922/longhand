//! Spelling and grammar issues in the open document, built live from its
//! prose editor and rendered inside the unified Review tab.

use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::*;
use longhand_core::language::DiagnosticKind;

use super::{Colors, DiagnosticItem};
use crate::editor::SceneEditor;

/// Build Review rows from the open editor's current diagnostics.
pub(super) fn items(editor: &Option<Entity<SceneEditor>>, cx: &App) -> Vec<DiagnosticItem> {
    let Some(editor) = editor else { return Vec::new() };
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
            if start >= counted {
                line += text.get(counted..start).map_or(0, |s| s.matches('\n').count());
                counted = start;
            }
            let flagged = text.get(d.range.clone()).unwrap_or_default();
            let flagged = crate::editor::annotations::excerpt(flagged, 40);
            DiagnosticItem {
                key: format!("{index}:{line}:{}", d.range.start),
                index,
                line,
                kind: kind_label(d.kind).to_owned(),
                message: d.message.clone(),
                flagged,
            }
        })
        .collect()
}

pub(super) fn row(d: &DiagnosticItem, c: Colors) -> AnyElement {
    v_flex()
        .w_full()
        .child(
            h_flex()
                .w_full()
                .gap_1p5()
                .text_sm()
                .child(div().flex_1().min_w_0().truncate().font_medium().child(format!("“{}”", d.flagged)))
                .child(div().flex_none().text_xs().text_color(c.muted).child(format!("Line {}", d.line))),
        )
        .child(
            div()
                .w_full()
                .text_xs()
                .text_color(c.muted)
                .truncate()
                .child(format!("{} — {}", d.kind, d.message)),
        )
        .into_any_element()
}

pub(super) fn detail(d: &DiagnosticItem, c: Colors) -> AnyElement {
    v_flex()
        .px_3()
        .py_2()
        .gap_2()
        .child(div().text_xs().text_color(c.muted).child(format!("{} · Line {}", d.kind, d.line)))
        .child(div().text_sm().italic().child(format!("“{}”", d.flagged)))
        .child(div().text_sm().child(d.message.clone()))
        .child(div().text_xs().text_color(c.muted).child("Press Enter or click to jump to this issue in the editor."))
        .into_any_element()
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
