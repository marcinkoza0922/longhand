//! Drawing the date panel: the way to say when, its fields, and the date it
//! comes to.

use gpui_kit::component::input::Input;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::date::DateFields;
use super::{CONTEXT, DatePanel, Problem, Way};
use crate::sheet::{form_row, form_row_required, tab_moves_focus};

impl DatePanel {
    fn render_ways(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let radios = Way::ALL.map(|way| Radio::new(SharedString::from(format!("date-{way:?}"))).label(way.label()));
        RadioGroup::horizontal("date-way")
            .selected_index(Way::ALL.iter().position(|way| *way == self.way))
            .children(radios)
            .on_click(cx.listener(|this, ix: &usize, window, cx| {
                if let Some(way) = Way::ALL.get(*ix) {
                    this.set_way(*way, cx);
                    this.focus_first(window, cx);
                }
            }))
    }

    fn render_date(&self, label: &'static str, fields: &DateFields, cx: &App) -> Div {
        let era = self.calendar(cx).epoch_label.clone();
        let year = match era.is_empty() {
            true => "Year".to_owned(),
            false => format!("Year ({era})"),
        };
        let select = |state, name: &'static str, width| {
            Select::new(state).small().menu_width(px(width)).accessibility_label(name)
        };
        form_row(label, cx).child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .child(small_field(year, true, 90., Input::new(&fields.year).small().aria_label("Year"), cx))
                .child(small_field("Month", false, 150., select(&fields.month, "Month", 150.), cx))
                .child(small_field("Day", false, 90., select(&fields.day, "Day", 90.), cx))
                .child(small_field("Hour", false, 80., Input::new(&fields.hour).small().aria_label("Hour"), cx)),
        )
    }

    fn render_relative(&self, cx: &mut Context<Self>) -> Div {
        let way = RadioGroup::horizontal("date-after")
            .pt(px(4.))
            .selected_index(Some(usize::from(!self.after)))
            .child(Radio::new("date-after-it").label("After"))
            .child(Radio::new("date-before-it").label("Before"))
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.after = *ix == 0;
                cx.notify();
            }));
        let place = Select::new(&self.place)
            .small()
            .placeholder("An event or a scene")
            .search_placeholder("Find an event or a scene")
            .accessibility_label("The event or the scene");
        let amounts = self
            .offset
            .fields()
            .map(|(name, input)| small_field(name, false, 70., Input::new(input).small().aria_label(name), cx));
        let amounts: Vec<Div> = amounts.collect();
        v_flex()
            .gap_3()
            .child(form_row("It is", cx).child(way))
            .child(form_row_required("This", cx).child(div().flex_1().min_w_0().child(place)))
            .child(form_row("By", cx).child(h_flex().gap_2().children(amounts)))
    }

    /// What the fields come to, or what's missing (once the writer tries to
    /// save) or wrong, followed quietly by synced calendar equivalents and any
    /// holiday on that date.
    fn render_shown(&self, cx: &App) -> Div {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let (color, text) = match self.shown(cx) {
            Ok(date) => (theme.foreground, date),
            Err(Problem::Missing(what)) if self.tried => (theme.danger, what.to_owned()),
            Err(Problem::Missing(_)) => (muted, String::new()),
            Err(Problem::Wrong(why)) => (theme.danger, why),
        };
        let notes = self.context_notes(cx);
        v_flex()
            .gap_1()
            .child(div().debug_selector(|| "date-shown".into()).min_h(px(20.)).text_sm().text_color(color).child(text))
            .children(notes.into_iter().map(|n| div().text_xs().text_color(muted).child(n)))
    }
}

/// A short field with its name over it, marking required fields with `*`.
fn small_field(name: impl Into<SharedString>, required: bool, width: f32, control: impl IntoElement, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .w(px(width))
        .flex_none()
        .gap_0p5()
        .child(
            h_flex()
                .gap_0p5()
                .text_xs()
                .child(div().text_color(theme.muted_foreground).child(name.into()))
                .when(required, |row| row.child(div().text_color(theme.danger).child("*"))),
        )
        .child(control)
}

impl Render for DatePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let calendar = self.calendar.as_ref().filter(|_| self.way != Way::Relative).map(|select| {
            let select = Select::new(select).small().menu_width(px(250.)).accessibility_label("Calendar");
            form_row("Calendar", cx).child(div().w(px(250.)).child(select))
        });
        let ways = (!self.only_date).then(|| self.render_ways(cx).into_any_element());
        let fields = match self.way {
            Way::On => self.render_date("Date", &self.from, cx),
            Way::Between => {
                let (from, to) = (self.render_date("From", &self.from, cx), self.render_date("To", &self.to, cx));
                v_flex().gap_3().child(from).child(to)
            }
            Way::Relative => self.render_relative(cx),
        };
        tab_moves_focus(v_flex())
            .id("date-panel")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_help))
            // As tall as the tallest way, so the dialog doesn't jump.
            .min_h(px(if self.only_date { 140. } else { 220. }))
            .gap_3()
            .children(ways)
            .children(calendar)
            .child(fields)
            .child(div().flex_1())
            .child(self.render_shown(cx))
    }
}
