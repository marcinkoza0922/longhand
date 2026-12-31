//! Persistent choices in panel tabs and view switches. A selected choice
//! stays visible independently of the kit's keyboard focus ring.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{ActiveTheme as _, Selectable as _, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Standalone toolbar switches share the Editing/Suggesting treatment.
pub fn toolbar_toggle(id: &'static str, label: &'static str, active: bool) -> Button {
    let switch = if active { "icons/toggle-right.svg" } else { "icons/toggle-left.svg" };
    Button::new(id)
        .small()
        .outline()
        .label(label)
        .child(component::Icon::empty().path(switch).small())
        .toggled(active)
        .when(active, |b| b.primary())
}

pub fn choice(id: impl Into<ElementId>, label: &'static str, selected: bool, cx: &App) -> Button {
    let theme = cx.theme();
    Button::new(id)
        .xsmall()
        .ghost()
        .label(label)
        .selected(selected)
        .toggled(selected)
        .when(selected, |b| b.bg(theme.list_active).text_color(theme.foreground).font_medium())
}

pub fn tab(id: impl Into<ElementId>, label: &'static str, selected: bool, cx: &App) -> Button {
    choice(id, label, selected, cx)
        .h_full()
        .min_w_0()
        .when(!selected, |b| b.text_color(cx.theme().muted_foreground))
        .when(selected, |b| b.font_semibold())
}

pub fn segments(border: Hsla) -> Div {
    h_flex().p_0p5().gap_0p5().rounded_md().border_1().border_color(border)
}

/// Keep both names visible when neither state has a natural on/off label.
pub fn toggle(
    id: impl Into<ElementId>,
    left: &'static str,
    right: &'static str,
    checked: bool,
    change: impl Fn(&bool, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    use gpui_kit::component::switch::Switch;

    let change = std::rc::Rc::new(change);
    let select_left = change.clone();
    let select_right = change.clone();
    h_flex()
        .id(id)
        .gap_2()
        .child(
            div()
                .id("left")
                .cursor_pointer()
                .child(left)
                .on_click(move |_, window, cx| {
                    if checked {
                        select_left(&false, window, cx);
                    }
                }),
        )
        .child(
            Switch::new("toggle")
                .small()
                .checked(checked)
                .accessibility_label(format!("{right} instead of {left}"))
                .on_click(move |value, window, cx| change(value, window, cx)),
        )
        .child(
            div().id("right").cursor_pointer().child(right).on_click(move |_, window, cx| {
                if !checked {
                    select_right(&true, window, cx);
                }
            }),
        )
}
