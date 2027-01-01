//! What a timeline row shows of its entry: the date, the title with its
//! badges (out of sequence, stale, unresolved), and a scene's chapter.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, StyledExt as _, h_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::Colors;
use super::model::{Entry, Shift};

/// The date as displayed; undated or unresolved, said so.
pub(super) fn date_cell(entry: &Entry, c: Colors) -> AnyElement {
    match (&entry.date, &entry.unresolved) {
        (Some(date), _) => div()
            .id("date")
            .text_sm()
            .truncate()
            .child(date.clone())
            .when_some(entry.date_detail.clone(), |this, detail| {
                this.italic().tooltip(move |window, cx| Tooltip::new(detail.clone()).build(window, cx))
            })
            .into_any_element(),
        (None, Some(_)) => h_flex()
            .gap_1()
            .text_xs()
            .text_color(c.warning)
            .child(Icon::new(IconName::TriangleAlert).xsmall())
            .child("Unresolved")
            .into_any_element(),
        (None, None) => div().text_sm().text_color(c.muted).child("—").into_any_element(),
    }
}

/// Kind, title, whether it's told out of sequence (if `shift`), and
/// what's wrong with it.
pub(super) fn title_cell(entry: &Entry, shift: bool, c: Colors) -> Div {
    let icon = if entry.is_document() { IconName::FileText } else { IconName::Calendar };
    h_flex()
        .min_w_0()
        .gap_1p5()
        .child(Icon::new(icon).xsmall().text_color(c.muted).flex_none())
        .child(
            div()
                .flex_initial()
                .min_w_0()
                .truncate()
                .text_sm()
                .when(entry.is_document(), |this| this.font_medium())
                .child(entry.title.clone()),
        )
        .when(shift, |this| this.child(shift_badge(entry, c)))
        .when(entry.stale, |this| {
            this.child(
                h_flex()
                    .flex_none()
                    .gap_0p5()
                    .px_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(c.warning.opacity(0.6))
                    .text_xs()
                    .text_color(c.warning)
                    .child(Icon::new(IconName::CircleAlert).xsmall())
                    .child("stale"),
            )
        })
        .when_some(entry.unresolved.clone(), |this, why| {
            let tip = why.clone();
            this.child(
                div()
                    .id("why")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(c.warning)
                    .child(why)
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)),
            )
        })
}

/// A scene's chapter and number (the chapter's title on hover).
pub(super) fn place_cell(entry: &Entry, c: Colors) -> Stateful<Div> {
    let cell = div().id("place").flex_none().text_xs().text_color(c.muted).truncate();
    match (&entry.place, entry.is_document()) {
        (Some(place), _) => {
            let full = format!("{} {} ({}), scene {}", place.level, place.chapter, place.chapter_title, place.scene);
            cell.child(place.short()).tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
        }
        (None, true) => cell.child("unplaced"),
        (None, false) => cell,
    }
}

fn shift_badge(entry: &Entry, c: Colors) -> AnyElement {
    let Some(shift) = entry.shift else { return div().into_any_element() };
    let icon = match shift {
        Shift::Flashback => IconName::Undo2,
        Shift::FlashForward => IconName::Redo2,
    };
    h_flex()
        .flex_none()
        .gap_1()
        .px_1()
        .rounded_sm()
        .bg(c.background.opacity(0.75))
        .border_1()
        .border_color(c.shift.opacity(0.65))
        .text_xs()
        .text_color(c.shift)
        .child(Icon::new(icon).xsmall())
        .child(shift.label())
        .into_any_element()
}
