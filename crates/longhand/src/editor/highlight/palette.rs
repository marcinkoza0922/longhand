//! The toolbar color menu and the custom color dialog used by both views.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::dialog::{DialogAction, DialogClose, DialogFooter};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::annotation::HighlightColor;

use super::{ChooseHighlightColor, Pen, ink, pen};
use crate::editor::draft::{SWATCHES, Screen, palette_colors};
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
    if let HighlightColor::Rgb(_) = color {
        Screen::remember_color(color.name(), cx);
    }
}

pub(super) fn menu(menu: PopupMenu, current: HighlightColor, cx: &App) -> PopupMenu {
    let automatic = HighlightColor::default();
    let mut menu = menu.scrollable(true).max_h(px(340.)).menu_with_check(
        "Automatic",
        current == automatic,
        Box::new(SetHighlightColor(automatic)),
    );
    for (name, hex) in palette_colors(cx) {
        if let Some(color) = HighlightColor::from_hex(&hex) {
            menu = menu.item(
                swatch_item(&name, ink(color, cx.theme()))
                    .checked(color == current)
                    .action(Box::new(SetHighlightColor(color))),
            );
        }
    }
    menu.separator().menu("Custom color…", Box::new(ChooseHighlightColor))
}

fn parse(value: &str) -> Option<HighlightColor> {
    if value.eq_ignore_ascii_case("automatic") {
        return Some(HighlightColor::default());
    }
    let hex = SWATCHES
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(value))
        .map_or(value, |(_, hex)| *hex);
    HighlightColor::from_hex(hex)
}

pub(crate) fn choose(
    current: Option<HighlightColor>,
    window: &mut Window,
    cx: &mut App,
    apply: impl Fn(HighlightColor, &mut App) + 'static,
) {
    let current = current.unwrap_or_else(|| pen(cx));
    let initial = match current {
        HighlightColor::Gold => "Automatic".to_owned(),
        HighlightColor::Rgb(_) => current.name(),
        HighlightColor::Green | HighlightColor::Blue | HighlightColor::Pink | HighlightColor::Red => {
            format!("#{:06X}", u32::from(ink(current, cx.theme()).to_rgb()) >> 8)
        }
    };
    let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
    let first = Cell::new(true);
    let invalid = Rc::new(Cell::new(false));
    let apply = Rc::new(apply);
    window.open_dialog(cx, move |dialog, window, cx| {
        if first.replace(false) {
            input.update(cx, |i, cx| {
                i.focus(window, cx);
                i.select_all(window, cx);
            });
        }
        let choice = |name: String, value: String| {
            let field = input.clone();
            let invalid = invalid.clone();
            Button::new(SharedString::from(format!("pen-{value}")))
                .small()
                .ghost()
                .label(name)
                .when_some(HighlightColor::from_hex(&value), |b, c| {
                    b.child(div().size_3().rounded_sm().bg(ink(c, cx.theme())))
                })
                .on_click(move |_, w, cx| {
                    invalid.set(false);
                    field.update(cx, |i, cx| {
                        i.set_value(value.clone(), w, cx);
                        i.focus(w, cx);
                        i.select_all(w, cx);
                    });
                })
        };
        let body = v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_2()
                    .child("Color")
                    .child(div().flex_1().min_w_0().child(Input::new(&input).small()))
                    .child(choice("Automatic".into(), "Automatic".into())),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_1()
                    .children(palette_colors(cx).into_iter().map(|(n, v)| choice(n, v))),
            )
            .when(invalid.get(), |body| {
                body.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child("Choose a swatch or enter a color like #244989."),
                )
            });
        let (field, invalid, apply) = (input.clone(), invalid.clone(), apply.clone());
        dialog
            .title("Highlight color")
            .w(px(430.))
            .child(body)
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().trigger(|b| b.label("Cancel")))
                    .child(DialogAction::new().child(Button::new("use-pen").primary().label("Apply"))),
            )
            .on_ok(move |_, window, cx| {
                let Some(color) = parse(field.read(cx).value().trim()) else {
                    invalid.set(true);
                    window.refresh();
                    return false;
                };
                apply(color, cx);
                true
            })
    });
}
