//! Pieces of the story views' headers: the row itself, and chips that choose
//! a mode, grouped under a label with the key that cycles them.

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// The colors chips are drawn in.
#[derive(Clone, Copy)]
pub struct ChipColors {
    pub fg: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub hover: Hsla,
    pub selected: Hsla,
}

impl ChipColors {
    pub fn of(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
            muted: theme.muted_foreground,
            border: theme.border,
            hover: theme.list_hover,
            selected: theme.list_active,
        }
    }
}

/// A labelled group of chips, with the key that cycles through them.
pub fn segmented(
    label: &'static str,
    key: Option<Kbd>,
    chips: impl IntoIterator<Item = AnyElement>,
    c: ChipColors,
) -> AnyElement {
    h_flex()
        .flex_none()
        .gap_1()
        .child(div().text_xs().text_color(c.muted).child(label))
        .child(h_flex().p(px(2.)).gap(px(2.)).rounded_md().border_1().border_color(c.border).children(chips))
        .children(key.map(|key| key.outline()))
        .into_any_element()
}

/// A chip: `active` is the mode in use; a chip that isn't `enabled` is
/// dimmed.
pub fn chip(
    id: impl Into<ElementId>,
    label: &'static str,
    active: bool,
    enabled: bool,
    c: ChipColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_2()
        .h(px(20.))
        .flex()
        .items_center()
        .rounded_sm()
        .text_xs()
        .cursor_pointer()
        .text_color(if active && enabled { c.fg } else { c.muted })
        .when(active, |this| this.bg(c.selected).font_medium())
        .when(!active, |this| this.hover(|s| s.bg(c.hover)))
        .when(!enabled, |this| this.opacity(0.6))
        .child(label)
}

/// How tall every view's header is.
pub const HEADER_H: f32 = 36.;

/// The header row every view starts with: the view dropdown
/// (`super::switcher::view_title`), then the view's own controls.
pub fn header(cx: &App) -> Div {
    h_flex()
        .flex_none()
        .h(px(HEADER_H))
        .w_full()
        .px_3()
        .gap_3()
        .border_b_1()
        .border_color(cx.theme().border)
}
