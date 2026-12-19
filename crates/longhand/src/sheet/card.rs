//! Shared visual primitives for Codex entity dossier cards: card containers,
//! tinted section headers with count pills, and aligned key–value row dividers.

use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Maximum width of the full-pane dossier content column.
pub(super) const DOSSIER_MAX_WIDTH: f32 = 960.;

/// Shared left-column width across Attributes, Facts, Knowledge, Distances,
/// and Other fields so every structured card aligns along one vertical rail.
pub(super) const KEY_COL_WIDTH: f32 = 136.;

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
        .text_size(px(10.))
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
        .min_h(px(32.))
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
                .child(div().text_xs().font_semibold().text_color(theme.foreground).truncate().child(title.into()))
                .children(count.map(|n| count_pill(n.to_string(), cx))),
        )
        .children(right.map(|el| div().flex_none().child(el)))
}
