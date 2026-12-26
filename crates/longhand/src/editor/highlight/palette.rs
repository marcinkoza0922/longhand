//! The toolbar color menu and the swatch dialog used by both views.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex};
use gpui_base::Selectable as _;
use gpui_kit::*;
use longhand_core::annotation::HighlightColor;

use super::{Pen, ink, pen};
use crate::editor::draft::{SWATCHES};
use crate::editor::toolbar::swatch_item;

#[derive(Clone, PartialEq, Action)]
#[action(namespace = scene_editor, no_json, no_register)]
pub(crate) struct SetHighlightColor(pub HighlightColor);

pub(crate) fn label(color: HighlightColor) -> String {
    let value = color.name();
    SWATCHES
        .iter()
        .find(|(_, hex)| *hex == value)
        .map_or(value, |(label, _)| (*label).into())
}

pub(crate) fn remember(color: HighlightColor, cx: &mut App) {
    cx.set_global(Pen(color));
}

fn colors() -> impl Iterator<Item = HighlightColor> {
    std::iter::once(HighlightColor::Gold).chain(
        SWATCHES.iter().filter(|(name, _)| *name != "Gold").filter_map(|(_, hex)| HighlightColor::from_hex(hex))
    )
}

pub(super) fn menu(menu: PopupMenu, current: HighlightColor, cx: &App) -> PopupMenu {
    colors().fold(menu.scrollable(true).max_h(px(340.)), |menu, color| {
        menu.item(swatch_item(&label(color), ink(color, cx.theme()))
            .checked(color == current)
            .action(Box::new(SetHighlightColor(color))))
    })
}

pub(crate) fn choose(
    current: Option<HighlightColor>,
    window: &mut Window,
    cx: &mut App,
    apply: impl Fn(HighlightColor, &mut App) + 'static,
) {
    let current = current.unwrap_or_else(|| pen(cx));
    let apply = std::rc::Rc::new(apply);
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog.title("Highlight color").w(px(430.)).child(
            h_flex().flex_wrap().gap_1().children(colors().map(|color| {
                let apply = apply.clone();
                Button::new(SharedString::from(color.name()))
                    .small().ghost().selected(current == color)
                    .debug_selector(move || format!("picker-{}", label(color)))
                    .label(label(color))
                    .child(div().size_3().rounded_sm().bg(ink(color, cx.theme())))
                    .on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        apply(color, cx);
                    })
            }))
        )
    });
}
