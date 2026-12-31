//! Rendering the collapsible Important Dates & Holidays section of the
//! graphical calendar editor: built-in holidays (with synced Gregorian dates
//! on non-Gregorian real-world calendars), custom annual/one-time dates and
//! multi-day festivals, and the inline add form.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::Input;
use gpui_kit::component::select::Select;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::CalendarSystem;

use super::CalendarEditor;

impl CalendarEditor {
    pub(super) fn render_holidays_section(&self, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let (muted, border, danger) = (theme.muted_foreground, theme.border, theme.danger);
        let ro = self.read_only;
        let sample_year = self
            .converter
            .parsed_year(cx)
            .unwrap_or_else(|| super::preview::default_sample_year(self.visual.system));
        let (builtin_holidays, cal_opt, calendars_opt) = match &self.preview {
            Ok(p) => {
                let cal = p.calendars.get(&self.id);
                let list = cal.map(|c| c.holidays_in_year(sample_year)).unwrap_or_default();
                let builtins: Vec<_> = list.into_iter().filter(|h| h.is_builtin).collect();
                (builtins, cal.cloned(), Some(p.calendars.clone()))
            }
            Err(_) => (Vec::new(), None, None),
        };
        let total_count = builtin_holidays.len() + self.visual.holidays.len();
        let expanded = self.visual.holidays_expanded;
        let chevron = if expanded { IconName::ChevronDown } else { IconName::ChevronRight };
        let header_label = if total_count == 0 {
            "Important dates & holidays".to_owned()
        } else {
            format!("Important dates & holidays ({total_count})")
        };

        let toggle = h_flex()
            .id("cal-holidays-toggle")
            .gap_1p5()
            .items_center()
            .cursor_pointer()
            .child(Icon::new(chevron).xsmall().text_color(muted))
            .child(div().text_xs().font_semibold().text_color(muted).child(header_label.to_uppercase()))
            .child(div().flex_1())
            .child(div().text_xs().text_color(muted).child(if expanded { "Hide" } else { "Show" }))
            .on_click(cx.listener(|this, _, _, cx| {
                this.visual.holidays_expanded = !this.visual.holidays_expanded;
                cx.notify();
            }));

        let mut card = v_flex().gap_2p5().p_3().rounded_md().border_1().border_color(border).child(toggle);
        if !expanded {
            return card;
        }

        let has_list_below = !self.visual.holidays.is_empty() || self.visual.system.is_real_world();
        if !ro {
            let req = |text: &'static str| {
                h_flex()
                    .gap_0p5()
                    .child(div().text_xs().text_color(muted).child(text))
                    .child(div().text_xs().text_color(danger).child("*"))
            };
            let form = v_flex()
                .gap_2()
                .when(has_list_below, |f| f.pb_2().border_b_1().border_color(border))
                .child(div().text_xs().font_semibold().text_color(muted).child("ADD IMPORTANT DATE OR FESTIVAL"))
                .child(
                    h_flex()
                        .gap_2()
                        .items_end()
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(req("Name"))
                                .child(Input::new(&self.visual.new_holiday_name).small()),
                        )
                        .child(
                            v_flex()
                                .w(px(110.))
                                .gap_0p5()
                                .child(div().text_xs().text_color(muted).child("Year"))
                                .child(Input::new(&self.visual.new_holiday_year).small()),
                        ),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .items_center()
                        .child(div().w(px(160.)).child(Select::new(&self.visual.new_holiday_month).small()))
                        .child(h_flex().gap_2().child(req("Day"))
                            .child(div().w_16().child(Input::new(&self.visual.new_holiday_day).small())))
                        .child(h_flex().gap_2().child(req("Length (days)"))
                            .child(div().w_16().child(Input::new(&self.visual.new_holiday_days).small()))),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .child(div().flex_1().min_w_0().child(Input::new(&self.visual.new_holiday_note).small()))
                        .child(
                            Button::new("cal-holiday-add")
                                .outline()
                                .small()
                                .icon(IconName::Plus)
                                .label("Add")
                                .on_click(cx.listener(|this, _, window, cx| this.add_holiday(window, cx))),
                        ),
                )
                .children(self.visual.holiday_error.clone().map(|e| div().text_xs().text_color(danger).child(e)));
            card = card.child(form);
        }

        // Custom / fictional important dates & festivals.
        if !self.visual.holidays.is_empty() {
            let mut list = v_flex().gap_1p5();
            for (i, h) in self.visual.holidays.iter().enumerate() {
                let when = match (&cal_opt, h.year) {
                    (Some(cal), Some(y)) => {
                        let m = cal.month_name(y, h.month);
                        format!("{} {m} {y}", h.day)
                    }
                    (Some(cal), None) => {
                        let m = cal.month_name(sample_year, h.month);
                        format!("{} {m} (annual)", h.day)
                    }
                    (None, Some(y)) => format!("{y}-{:02}-{:02}", h.month, h.day),
                    (None, None) => format!("Month {}, Day {} (annual)", h.month, h.day),
                };
                let span_label = if h.days > 1 { format!("{when} · {} days", h.days) } else { when };
                list = list.child(
                    h_flex()
                        .gap_2()
                        .items_start()
                        .py_1()
                        .border_b_1()
                        .border_color(border.opacity(0.5))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_baseline()
                                        .child(div().text_sm().font_medium().child(h.name.clone()))
                                        .child(div().text_xs().text_color(muted).child(span_label)),
                                )
                                .children(
                                    (!h.note.is_empty())
                                        .then(|| div().text_xs().text_color(muted).child(h.note.clone())),
                                ),
                        )
                        .when(!ro, |r| {
                            r.child(
                                Button::new(("cal-holiday-del", i))
                                    .ghost()
                                    .xsmall()
                                    .icon(IconName::Delete)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.remove_holiday(i, window, cx)
                                    })),
                            )
                        }),
                );
            }
            if self.visual.system.is_real_world() {
                card = card.child(
                    div().text_xs().font_semibold().text_color(muted).child("CUSTOM DATES & FESTIVALS"),
                );
            }
            card = card.child(list);
        }

        // Built-in holidays for real-world calendar presets (with synced Gregorian dates).
        if self.visual.system.is_real_world() {
            if !ro {
                card = card.child(
                    Checkbox::new("cal-hide-builtin-holidays")
                        .label("Hide built-in holidays")
                        .checked(self.visual.hide_builtin_holidays)
                        .on_click(cx.listener(|this, checked: &bool, window, cx| {
                            this.visual.hide_builtin_holidays = *checked;
                            this.visual_changed(window, cx);
                        })),
                );
            }
            if !builtin_holidays.is_empty() {
                let greg_id = Slug::new(longhand_core::story::calendar::GREGORIAN).expect("valid");
                let show_greg = self.visual.system != CalendarSystem::Gregorian;
                let mut list = v_flex().gap_1p5();
                for h in &builtin_holidays {
                    let date_lbl = cal_opt
                        .as_ref()
                        .map_or_else(|| format!("{}-{}", h.start.1, h.start.2), |c| h.date_label(c, false));
                    let greg_lbl = if show_greg
                        && let (Some(cals), Some(cal)) = (&calendars_opt, &cal_opt)
                        && cals.are_synced(&self.id, &greg_id)
                    {
                        let off = cals.offset(&self.id).unwrap_or(0);
                        let per_day = cal.seconds_per_day();
                        let start_tick = off + h.start_day * per_day;
                        if h.days > 1 {
                            let end_tick = off + (h.end_day - 1) * per_day;
                            Some(format!(
                                "{} – {} (Gregorian)",
                                cals.format_day(start_tick, Some(&greg_id)),
                                cals.format_day(end_tick, Some(&greg_id))
                            ))
                        } else {
                            Some(format!("{} (Gregorian)", cals.format_day(start_tick, Some(&greg_id))))
                        }
                    } else {
                        None
                    };
                    let mut meta = date_lbl;
                    if h.days > 1 {
                        meta = format!("{meta} · {} days", h.days);
                    }
                    list = list.child(
                        v_flex()
                            .gap_0p5()
                            .py_1()
                            .border_b_1()
                            .border_color(border.opacity(0.5))
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_baseline()
                                    .child(div().text_sm().font_medium().child(h.name.clone()))
                                    .child(div().text_xs().text_color(muted).child(meta))
                                    .children(
                                        greg_lbl.map(|g| div().text_xs().text_color(muted).child(format!("· {g}"))),
                                    ),
                            )
                            .children(
                                (!h.note.is_empty()).then(|| div().text_xs().text_color(muted).child(h.note.clone())),
                            ),
                    );
                }
                card = card
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(muted)
                            .child(format!("BUILT-IN HOLIDAYS ({sample_year})")),
                    )
                    .child(list);
            }
        }

        card
    }
}
