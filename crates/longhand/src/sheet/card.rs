//! Shared visual primitives for Codex entity dossier cards: card containers,
//! tinted section headers with count pills, and aligned key–value row dividers.

use gpui_kit::component::input::{IndentInline, OutdentInline};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Maximum width of the full-pane dossier content column.
pub(super) const DOSSIER_MAX_WIDTH: f32 = 960.;

/// Shared left-column width across Attributes, Facts, Knowledge, Distances,
/// and Other fields so every structured card aligns along one vertical rail.
pub(super) const KEY_COL_WIDTH: f32 = 136.;

/// Width of the label column in standalone forms.
pub(crate) const LABEL_WIDTH: f32 = 128.;

/// Active document zoom factor for Codex entries (`1.0` at 100%).
pub(super) fn zoom(cx: &App) -> f32 {
    crate::zoom::Zoom::get(cx).factor()
}

/// Pixel dimension scaled by the active document zoom.
pub(super) fn zpx(base: f32, cx: &App) -> Pixels {
    px(base * zoom(cx))
}

/// Scaled micro text (10px at 100% zoom) for compact badges and count pills.
pub(super) fn text_micro(cx: &App) -> Pixels {
    zpx(10., cx)
}

/// Scaled small metadata/label text (12px at 100% zoom).
pub(super) fn text_xs(cx: &App) -> Pixels {
    zpx(12., cx)
}

/// Scaled body/value text (14px at 100% zoom).
pub(super) fn text_sm(cx: &App) -> Pixels {
    zpx(14., cx)
}

/// Scaled dossier heading text (24px at 100% zoom).
pub(super) fn text_title(cx: &App) -> Pixels {
    zpx(24., cx)
}

/// Hairline horizontal divider between rows inside a dossier card.
pub(super) fn row_divider(cx: &App) -> Hsla {
    cx.theme().border.opacity(0.55)
}

/// A bordered section card on the dossier canvas.
pub(super) fn section_card(cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .w_full()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.background)
        .overflow_hidden()
}

/// Count pill displayed beside a section heading.
pub(super) fn count_pill(text: impl Into<SharedString>, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex_none()
        .px_1p5()
        .py(px(1.))
        .rounded(px(999.))
        .bg(theme.muted)
        .text_size(text_micro(cx))
        .font_medium()
        .text_color(theme.muted_foreground)
        .child(text.into())
}

/// Tinted header strip at the top of a dossier card.
pub(super) fn section_header(
    title: impl Into<SharedString>,
    count: Option<usize>,
    right: Option<AnyElement>,
    has_body: bool,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    h_flex()
        .w_full()
        .min_h(zpx(32., cx))
        .px_3()
        .py_1()
        .gap_2()
        .items_center()
        .justify_between()
        .bg(theme.group_box)
        .when(has_body, |el| el.border_b_1().border_color(theme.border.opacity(0.85)))
        .child(
            h_flex()
                .items_center()
                .gap_2()
                .min_w_0()
                .child(div().text_size(text_xs(cx)).font_semibold().text_color(theme.foreground).truncate().child(title.into()))
                .children(count.map(|n| count_pill(n.to_string(), cx))),
        )
        .children(right.map(|el| div().flex_none().child(el)))
}

/// A form row: a label column, then whatever the caller adds.
pub(crate) fn form_row(label: impl Into<SharedString>, cx: &App) -> Div {
    h_flex().items_start().gap_3().child(
        div()
            .w(px(LABEL_WIDTH))
            .flex_none()
            .pt(px(5.))
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .truncate()
            .child(label.into()),
    )
}

/// A form row for a required field, marking its label with an asterisk.
pub(crate) fn form_row_required(label: impl Into<SharedString>, cx: &App) -> Div {
    let theme = cx.theme();
    h_flex().items_start().gap_3().child(
        h_flex()
            .w(px(LABEL_WIDTH))
            .flex_none()
            .pt(px(5.))
            .gap_0p5()
            .text_sm()
            .child(div().text_color(theme.muted_foreground).truncate().child(label.into()))
            .child(div().flex_none().text_color(theme.danger).child("*")),
    )
}

/// Tab and Shift-Tab move focus within a form, also out of a multi-line
/// field (which would otherwise indent).
pub(crate) fn tab_moves_focus<E: InteractiveElement>(element: E) -> E {
    element
        .capture_action(|_: &IndentInline, window, cx| {
            window.focus_next(cx);
            cx.stop_propagation();
        })
        .capture_action(|_: &OutdentInline, window, cx| {
            window.focus_prev(cx);
            cx.stop_propagation();
        })
}
