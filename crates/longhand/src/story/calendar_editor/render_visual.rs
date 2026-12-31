//! Rendering the graphical calendar editor: identity, day length, weeks,
//! year/months with quick helpers, leap rules, date-to-date syncing (enforcing
//! equal day length), and collapsible holidays & multi-day festivals.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::CalendarEditor;
use super::visual_build::incompatible_calendar_names;
use crate::sheet::form_row;

impl CalendarEditor {
    pub(super) fn render_visual(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (muted, border, danger) = (theme.muted_foreground, theme.border, theme.danger);
        let ro = self.read_only;
        let is_real_world = self.visual.system.is_real_world();

        let mut content = v_flex()
            .w_full()
            .max_w(px(760.))
            .gap_4()
            .p_4()
            .children(self.visual.form_error.clone().map(|e| div().text_sm().text_color(danger).child(e)))
            .child(self.render_identity_section(cx));

        if is_real_world {
            content = content.child(self.render_real_world_info(cx));
        } else {
            content = content
                .child(self.render_weeks_section(cx))
                .child(self.render_months_section(cx))
                .child(self.render_leap_section(cx))
                .child(self.render_sync_section(cx));
        }

        content = content.child(self.render_holidays_section(cx));

        if ro {
            content = content.child(
                div()
                    .pt_2()
                    .border_t_1()
                    .border_color(border)
                    .text_xs()
                    .text_color(muted)
                    .child("Read-only built-in calendar. Click “Make editable copy” above to customize holidays or settings."),
            );
        }

        div()
            .debug_selector(|| "calendar-visual".into())
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(div().id("calendar-visual").size_full().overflow_y_scrollbar().child(content))
    }

    fn section_card(title: &'static str, cx: &App) -> Div {
        let theme = cx.theme();
        v_flex()
            .gap_2p5()
            .p_3()
            .rounded_md()
            .border_1()
            .border_color(theme.border)
            .child(div().text_xs().font_semibold().text_color(theme.muted_foreground).child(title))
    }

    fn render_identity_section(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let ro = self.read_only;
        let is_real_world = self.visual.system.is_real_world();
        let mut card = Self::section_card("GENERAL & DAY LENGTH", cx);
        if is_real_world {
            card = card.child(
                form_row("Name", cx).flex_wrap()
                    .child(div().pt(px(5.)).text_sm().child(self.visual.name.read(cx).value()))
                    .child(div().pt(px(7.)).pl_2().text_xs().text_color(muted).child("(fixed for built-in calendars)")),
            );
        } else {
            card = card.child(
                crate::sheet::form_row_required("Name", cx).flex_wrap()
                    .child(field().child(Input::new(&self.visual.name).small().disabled(ro))),
            );
        }
        card = card.child(
            form_row("Era label", cx).flex_wrap()
                .child(field()
                    .child(div().max_w(rems(12.)).debug_selector(|| "calendar-era".into())
                        .child(Input::new(&self.visual.epoch_label).small().disabled(ro).aria_label("Era label")))
                    .child(div().text_xs().text_color(muted).child("Shown after the year, for example AC or AH."))),
        );
        if is_real_world {
            card = card.child(
                form_row("Day length", cx).flex_wrap()
                    .child(div().pt(px(5.)).text_sm().child("24 hours"))
                    .child(div().pt(px(7.)).pl_2().text_xs().text_color(muted).child("(fixed for real-world calendars)")),
            );
        } else {
            card = card.child(
                crate::sheet::form_row_required("Day length", cx).flex_wrap()
                    .child(field()
                        .child(h_flex().gap_2()
                            .child(div().w(rems(6.)).flex_none().debug_selector(|| "calendar-hours".into())
                                .child(Input::new(&self.visual.hours_per_day).small().disabled(ro).aria_label("Day length in hours")))
                            .child(div().text_sm().child("hours")))
                        .child(div().text_xs().text_color(muted).child("Calendars must have the same day length to sync."))),
            );
        }
        card
    }

    fn render_real_world_info(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let sys = self.visual.system;
        let synced_names: Vec<String> = self
            .preview
            .as_ref()
            .map(|p| p.calendars.synced_with(&self.id).into_iter().map(|(_, c)| c.name.clone()).collect())
            .unwrap_or_default();
        let sync_note = if synced_names.is_empty() {
            "Automatically synced with Gregorian and any other real-world calendars you add.".to_owned()
        } else {
            format!("Automatically synced with: {}.", synced_names.join(", "))
        };
        Self::section_card("CALENDAR SYSTEM", cx)
            .child(div().text_sm().font_medium().child(format!("{} — {}", sys.default_name(), sys.kind_label())))
            .child(div().text_xs().text_color(muted).child(sys.summary()))
            .child(div().text_xs().text_color(muted).child(sync_note))
    }

    fn render_weeks_section(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let ro = self.read_only;
        let count = self.visual.weekdays.len();
        let summary = match count {
            0 => "No weekdays defined".to_owned(),
            1 => "1 day per week".to_owned(),
            n => format!("{n} days per week"),
        };
        let mut card = Self::section_card("WEEK STRUCTURE", cx).child(
            h_flex()
                .gap_2()
                .items_center()
                .child(div().text_sm().child(summary))
                .child(div().flex_1())
                .when(!ro, |row| {
                    row.child(
                        Button::new("cal-weekday-remove")
                            .outline()
                            .xsmall()
                            .icon(IconName::Minus)
                            .disabled(count == 0)
                            .tooltip("Remove last weekday")
                            .on_click(cx.listener(|this, _, window, cx| this.remove_last_weekday(window, cx))),
                    )
                    .child(
                        Button::new("cal-weekday-add")
                            .outline()
                            .xsmall()
                            .icon(IconName::Plus)
                            .label("Add day")
                            .on_click(cx.listener(|this, _, window, cx| this.add_weekday(window, cx))),
                    )
                }),
        );
        if !self.visual.weekdays.is_empty() {
            let names = h_flex().flex_wrap().gap_1p5().children(
                self.visual.weekdays.iter().enumerate().map(|(i, inp)| {
                    div().w(px(120.)).child(Input::new(inp).small().disabled(ro).aria_label(format!("Weekday {}", i + 1)))
                }),
            );
            card = card.child(names).child(
                form_row("First weekday", cx).flex_wrap()
                    .child(field()
                        .child(div().max_w(rems(12.)).child(Select::new(&self.visual.first_weekday).small().disabled(ro)))
                        .child(div().text_xs().text_color(muted).child("Weekday of year 1, month 1, day 1."))),
            );
        }
        card
    }

    fn render_months_section(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (muted, border) = (theme.muted_foreground, theme.border);
        let ro = self.read_only;
        let total_days: u32 = self
            .visual
            .months
            .iter()
            .filter_map(|m| m.days.read(cx).value().trim().parse::<u32>().ok())
            .sum();
        let count = self.visual.months.len();
        let mut card = Self::section_card("YEAR & MONTHS", cx).child(
            h_flex()
                .gap_2()
                .items_center()
                .child(div().text_sm().font_medium().child(format!("{count} months · {total_days} days per year")))
                .child(div().flex_1())
                .when(!ro, |row| {
                    row.child(
                        Button::new("cal-month-add")
                            .outline()
                            .xsmall()
                            .icon(IconName::Plus)
                            .label("Add month")
                            .on_click(cx.listener(|this, _, window, cx| this.add_month(window, cx))),
                    )
                }),
        );

        if !ro {
            card = card.child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .p_2()
                    .rounded_sm()
                    .bg(theme.secondary.opacity(0.35))
                    .child(div().text_xs().text_color(muted).child("Quick setup:"))
                    .child(div().w(px(58.)).child(Input::new(&self.visual.quick_months).small().aria_label("Months count")))
                    .child(div().text_xs().text_color(muted).child("months ×"))
                    .child(div().w(px(64.)).child(Input::new(&self.visual.quick_days).small().aria_label("Days count")))
                    .child(div().text_xs().text_color(muted).child("days"))
                    .child(
                        Button::new("cal-apply-uniform")
                            .outline()
                            .xsmall()
                            .label("Set uniform")
                            .tooltip("Set N months of D days each")
                            .on_click(cx.listener(|this, _, window, cx| this.apply_uniform_months(window, cx))),
                    )
                    .child(
                        Button::new("cal-split-year")
                            .outline()
                            .xsmall()
                            .label("Split total year")
                            .tooltip("Distribute D total year days evenly across N months")
                            .on_click(cx.listener(|this, _, window, cx| this.split_year_days(window, cx))),
                    ),
            );
        }

        let rows = v_flex().gap_1().children(self.visual.months.iter().enumerate().map(|(i, row)| {
            h_flex()
                .gap_1p5()
                .items_center()
                .child(div().w(px(24.)).text_xs().text_color(muted).child(format!("{}.", i + 1)))
                .child(div().flex_1().min_w_0().child(Input::new(&row.name).small().disabled(ro)))
                .child(div().w(px(72.)).child(Input::new(&row.days).small().disabled(ro)))
                .child(div().w(px(34.)).text_xs().text_color(muted).child("days"))
                .when(!ro, |r| {
                    r.child(
                        Button::new(("cal-month-up", i))
                            .ghost()
                            .xsmall()
                            .icon(IconName::ArrowUp)
                            .disabled(i == 0)
                            .on_click(cx.listener(move |this, _, window, cx| this.move_month(i, i.saturating_sub(1), window, cx))),
                    )
                    .child(
                        Button::new(("cal-month-down", i))
                            .ghost()
                            .xsmall()
                            .icon(IconName::ArrowDown)
                            .disabled(i + 1 >= count)
                            .on_click(cx.listener(move |this, _, window, cx| this.move_month(i, i + 1, window, cx))),
                    )
                    .child(
                        Button::new(("cal-month-del", i))
                            .ghost()
                            .xsmall()
                            .icon(IconName::Delete)
                            .disabled(count <= 1)
                            .on_click(cx.listener(move |this, _, window, cx| this.remove_month(i, window, cx))),
                    )
                })
        }));

        card.child(div().pt_1().border_t_1().border_color(border).child(rows))
    }

    fn render_leap_section(&self, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let ro = self.read_only;
        let mut card = Self::section_card("LEAP YEARS", cx).child(
            Checkbox::new("cal-has-leap")
                .label("Use leap years")
                .checked(self.visual.has_leap)
                .disabled(ro)
                .on_click(cx.listener(|this, checked: &bool, window, cx| {
                    this.visual.has_leap = *checked;
                    this.visual_changed(window, cx);
                })),
        );
        if self.visual.has_leap {
            card = card
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .items_center()
                        .child(div().text_xs().text_color(muted).child("Every"))
                        .child(div().w(px(64.)).child(Input::new(&self.visual.leap_every).small().disabled(ro)))
                        .child(div().text_xs().text_color(muted).child("years, except every"))
                        .child(div().w(px(72.)).child(Input::new(&self.visual.leap_except).small().disabled(ro)))
                        .child(div().text_xs().text_color(muted).child("unless every"))
                        .child(div().w(px(72.)).child(Input::new(&self.visual.leap_but).small().disabled(ro))),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .items_center()
                        .child(div().text_xs().text_color(muted).child("Add"))
                        .child(div().w(px(56.)).child(Input::new(&self.visual.leap_extra_days).small().disabled(ro)))
                        .child(div().text_xs().text_color(muted).child("extra day(s) to"))
                        .child(div().w(px(180.)).child(Select::new(&self.visual.leap_month).small().disabled(ro))),
                );
        }
        card
    }

    fn render_sync_section(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (muted, warning) = (theme.muted_foreground, theme.warning);
        let ro = self.read_only;
        let hours = self.visual.parsed_hours_per_day(cx).unwrap_or(24);
        let incompatible = incompatible_calendar_names(&self.others, &self.id, hours);
        let mut card = Self::section_card("SYNC WITH ANOTHER CALENDAR", cx).child(
            Checkbox::new("cal-has-sync")
                .label("Align a date in this calendar with another calendar")
                .checked(self.visual.has_sync)
                .disabled(ro)
                .on_click(cx.listener(|this, checked: &bool, window, cx| {
                    this.visual.has_sync = *checked;
                    this.visual_changed(window, cx);
                })),
        );
        if self.visual.has_sync {
            card = card
                .child(
                    form_row("Sync with", cx).flex_wrap()
                        .child(field()
                            .child(div().max_w(rems(15.)).child(Select::new(&self.visual.sync_target).small().disabled(ro)))
                            .child(div().text_xs().text_color(muted)
                                .child(format!("Calendars with the same day length ({hours}h) can sync.")))),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .items_center()
                        .child(div().text_xs().text_color(muted).child("Date here:"))
                        .child(div().w(px(130.)).child(Input::new(&self.visual.sync_local_date).small().disabled(ro)))
                        .child(div().text_sm().font_semibold().child("="))
                        .child(div().text_xs().text_color(muted).child("Date there:"))
                        .child(div().w(px(130.)).child(Input::new(&self.visual.sync_other_date).small().disabled(ro))),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child("Use YEAR-MM-DD (e.g. 1-01-01 = 803-03-21, or 1182-01-14 = 2024-03-21)."),
                );
        }
        if !incompatible.is_empty() {
            card = card.child(div().text_xs().text_color(warning).child(format!(
                "Different day length (cannot sync with {hours}-hour days): {}.",
                incompatible.join(", ")
            )));
        }
        card
    }
}

/// Wrap the field under its label before the value loses its usable width.
fn field() -> Div {
    v_flex().gap_1().min_w_0().flex_grow(1.).flex_basis(rems(12.))
}
