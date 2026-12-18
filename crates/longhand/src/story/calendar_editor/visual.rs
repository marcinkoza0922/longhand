//! State and editing operations for the graphical calendar editor: identity,
//! day length, weeks, months, leap rule, date-to-date syncing (enforcing equal
//! day length), and holidays / multi-day festivals.

use std::collections::BTreeMap;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::select::SelectEvent;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::calendar::{Calendar, CalendarSystem, Holiday, Month};

use super::CalendarEditor;
use super::visual_build::compatible_calendar_choices;
use crate::sheet::{Choice, ChoiceState, choice_state};

pub(super) struct MonthRow {
    pub name: Entity<InputState>,
    pub days: Entity<InputState>,
    pub extra: toml::Table,
}

pub(super) struct VisualState {
    pub system: CalendarSystem,
    pub extra: toml::Table,
    pub leap_extra: toml::Table,
    pub name: Entity<InputState>,
    pub epoch_label: Entity<InputState>,
    pub hours_per_day: Entity<InputState>,
    pub weekdays: Vec<Entity<InputState>>,
    pub first_weekday: Entity<ChoiceState>,
    pub months: Vec<MonthRow>,
    pub quick_months: Entity<InputState>,
    pub quick_days: Entity<InputState>,
    pub has_leap: bool,
    pub leap_every: Entity<InputState>,
    pub leap_except: Entity<InputState>,
    pub leap_but: Entity<InputState>,
    pub leap_extra_days: Entity<InputState>,
    pub leap_month: Entity<ChoiceState>,
    pub has_sync: bool,
    pub sync_target: Entity<ChoiceState>,
    pub sync_local_date: Entity<InputState>,
    pub sync_other_date: Entity<InputState>,
    pub holidays: Vec<Holiday>,
    pub hide_builtin_holidays: bool,
    pub holidays_expanded: bool,
    pub new_holiday_name: Entity<InputState>,
    pub new_holiday_year: Entity<InputState>,
    pub new_holiday_month: Entity<ChoiceState>,
    pub new_holiday_day: Entity<InputState>,
    pub new_holiday_days: Entity<InputState>,
    pub new_holiday_note: Entity<InputState>,
    pub holiday_error: Option<String>,
    pub form_error: Option<String>,
    pub _subscriptions: Vec<Subscription>,
}

impl VisualState {
    pub fn from_calendar(
        calendar: &Calendar,
        others: &BTreeMap<Slug, Calendar>,
        self_id: &Slug,
        window: &mut Window,
        cx: &mut Context<CalendarEditor>,
    ) -> Self {
        let mut subs = Vec::new();
        let mk = |val: String, ph: &'static str, subs: &mut Vec<Subscription>, w: &mut Window, cx: &mut Context<CalendarEditor>| {
            let input = cx.new(|cx| InputState::new(w, cx).placeholder(ph).default_value(val));
            subs.push(cx.subscribe_in(&input, w, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.visual_changed(window, cx);
                }
            }));
            input
        };
        let mk_local = |val: String, ph: &'static str, subs: &mut Vec<Subscription>, w: &mut Window, cx: &mut Context<CalendarEditor>| {
            let input = cx.new(|cx| InputState::new(w, cx).placeholder(ph).default_value(val));
            subs.push(cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.visual.holiday_error = None;
                    cx.notify();
                }
            }));
            input
        };

        let system = calendar.effective_system();
        let name = mk(calendar.name.clone(), "Calendar name", &mut subs, window, cx);
        let epoch_label = mk(calendar.epoch_label.clone(), "None (e.g. AC, CE)", &mut subs, window, cx);
        let hours_per_day = mk(calendar.hours_per_day.to_string(), "24", &mut subs, window, cx);

        let weekdays: Vec<Entity<InputState>> = calendar
            .weekdays
            .iter()
            .map(|w| mk(w.clone(), "Weekday", &mut subs, window, cx))
            .collect();
        let first_weekday = choice_state(
            weekday_choices(&calendar.weekdays),
            calendar.first_weekday.clone().or_else(|| calendar.weekdays.first().cloned()),
            window,
            cx,
        );
        subs.push(cx.subscribe_in(&first_weekday, window, |this, _, _: &SelectEvent<Vec<Choice>>, window, cx| {
            this.visual_changed(window, cx);
        }));

        let months: Vec<MonthRow> = calendar
            .months
            .iter()
            .map(|m| MonthRow {
                name: mk(m.name.clone(), "Month name", &mut subs, window, cx),
                days: mk(m.days.to_string(), "30", &mut subs, window, cx),
                extra: m.extra.clone(),
            })
            .collect();
        let default_m_count = calendar.months.len().max(1);
        let default_m_days = calendar.months.first().map_or(30, |m| m.days);
        let quick_months = mk_local(default_m_count.to_string(), "12", &mut subs, window, cx);
        let quick_days = mk_local(default_m_days.to_string(), "30", &mut subs, window, cx);

        let (has_leap, leap_every_v, leap_except_v, leap_but_v, leap_extra_days_v, leap_month_v, leap_extra) =
            match &calendar.leap {
                Some(l) => (
                    true,
                    l.every.to_string(),
                    l.except_every.map_or_else(String::new, |n| n.to_string()),
                    l.but_every.map_or_else(String::new, |n| n.to_string()),
                    l.extra_days.to_string(),
                    Some(l.month.clone()),
                    l.extra.clone(),
                ),
                None => (
                    false,
                    "4".into(),
                    String::new(),
                    String::new(),
                    "1".into(),
                    calendar.months.last().map(|m| m.name.clone()),
                    toml::Table::new(),
                ),
            };
        let leap_every = mk(leap_every_v, "4", &mut subs, window, cx);
        let leap_except = mk(leap_except_v, "None", &mut subs, window, cx);
        let leap_but = mk(leap_but_v, "None", &mut subs, window, cx);
        let leap_extra_days = mk(leap_extra_days_v, "1", &mut subs, window, cx);
        let leap_month = choice_state(month_name_choices(&calendar.months), leap_month_v, window, cx);
        subs.push(cx.subscribe_in(&leap_month, window, |this, _, _: &SelectEvent<Vec<Choice>>, window, cx| {
            this.visual_changed(window, cx);
        }));

        let sync_choices = compatible_calendar_choices(others, self_id, calendar.hours_per_day);
        let (has_sync, sync_target_v, sync_local_v, sync_other_v) = match &calendar.epoch {
            Some(ep) => (
                true,
                Some(ep.calendar.to_string()),
                ep.date.clone().unwrap_or_else(|| "1-01-01".into()),
                ep.at.clone(),
            ),
            None => (
                false,
                sync_choices.first().and_then(|c| c.value.clone()),
                "1-01-01".into(),
                "1-01-01".into(),
            ),
        };
        let sync_target = choice_state(sync_choices, sync_target_v, window, cx);
        subs.push(cx.subscribe_in(&sync_target, window, |this, _, _: &SelectEvent<Vec<Choice>>, window, cx| {
            this.visual_changed(window, cx);
        }));
        let sync_local_date = mk(sync_local_v, "1-01-01", &mut subs, window, cx);
        let sync_other_date = mk(sync_other_v, "2024-01-01", &mut subs, window, cx);

        let holiday_month_choices = holiday_month_choices(calendar);
        let new_holiday_name = mk_local(String::new(), "Festival or holiday name", &mut subs, window, cx);
        let new_holiday_year = mk_local(String::new(), "Every year", &mut subs, window, cx);
        let new_holiday_month = choice_state(holiday_month_choices, Some("1".into()), window, cx);
        let new_holiday_day = mk_local("1".into(), "1", &mut subs, window, cx);
        let new_holiday_days = mk_local("1".into(), "1", &mut subs, window, cx);
        let new_holiday_note = mk_local(String::new(), "Optional note or lore", &mut subs, window, cx);

        Self {
            system,
            extra: calendar.extra.clone(),
            leap_extra,
            name,
            epoch_label,
            hours_per_day,
            weekdays,
            first_weekday,
            months,
            quick_months,
            quick_days,
            has_leap,
            leap_every,
            leap_except,
            leap_but,
            leap_extra_days,
            leap_month,
            has_sync,
            sync_target,
            sync_local_date,
            sync_other_date,
            holidays: calendar.holidays.clone(),
            hide_builtin_holidays: calendar.hide_builtin_holidays,
            // Slightly out of sight by default on real-world presets; open on fictional ones if they already have holidays.
            holidays_expanded: !system.is_real_world() && !calendar.holidays.is_empty(),
            new_holiday_name,
            new_holiday_year,
            new_holiday_month,
            new_holiday_day,
            new_holiday_days,
            new_holiday_note,
            holiday_error: None,
            form_error: None,
            _subscriptions: subs,
        }
    }

    pub fn parsed_hours_per_day(&self, cx: &App) -> Option<u32> {
        self.hours_per_day.read(cx).value().trim().parse::<u32>().ok().filter(|&h| h > 0)
    }

    pub fn refresh_selects(
        &mut self,
        others: &BTreeMap<Slug, Calendar>,
        self_id: &Slug,
        window: &mut Window,
        cx: &mut App,
    ) {
        let wd_names: Vec<String> = self.weekdays.iter().map(|w| w.read(cx).value().trim().to_owned()).collect();
        let cur_wd = self.first_weekday.read(cx).selected_value().cloned().flatten();
        let keep_wd = cur_wd.filter(|w| wd_names.contains(w)).or_else(|| wd_names.first().cloned());
        self.first_weekday.update(cx, |s, cx| {
            s.set_items(weekday_choices(&wd_names), window, cx);
            s.set_selected_value(&keep_wd, window, cx);
        });

        let month_objs: Vec<Month> = self
            .months
            .iter()
            .map(|r| Month { name: r.name.read(cx).value().trim().to_owned(), days: 30, extra: toml::Table::new() })
            .collect();
        let cur_lm = self.leap_month.read(cx).selected_value().cloned().flatten();
        let keep_lm = cur_lm
            .filter(|m| month_objs.iter().any(|o| &o.name == m))
            .or_else(|| month_objs.last().map(|o| o.name.clone()));
        self.leap_month.update(cx, |s, cx| {
            s.set_items(month_name_choices(&month_objs), window, cx);
            s.set_selected_value(&keep_lm, window, cx);
        });

        let hours = self.parsed_hours_per_day(cx).unwrap_or(24);
        let compat = compatible_calendar_choices(others, self_id, hours);
        let cur_target = self.sync_target.read(cx).selected_value().cloned().flatten();
        let keep_target = cur_target
            .filter(|id| compat.iter().any(|c| c.value.as_deref() == Some(id.as_str())))
            .or_else(|| compat.first().and_then(|c| c.value.clone()));
        self.sync_target.update(cx, |s, cx| {
            s.set_items(compat, window, cx);
            s.set_selected_value(&keep_target, window, cx);
        });

        if self.system == CalendarSystem::Custom {
            let h_choices: Vec<Choice> = (1u32..)
                .zip(&month_objs)
                .map(|(n, m)| Choice::new(format!("{n}. {}", m.name), Some(n.to_string())))
                .collect();
            let cur_hm = self.new_holiday_month.read(cx).selected_value().cloned().flatten();
            let keep_hm = cur_hm
                .filter(|v| h_choices.iter().any(|c| c.value.as_deref() == Some(v.as_str())))
                .or_else(|| Some("1".into()));
            self.new_holiday_month.update(cx, |s, cx| {
                s.set_items(h_choices, window, cx);
                s.set_selected_value(&keep_hm, window, cx);
            });
        }
    }

    pub fn make_month_row(
        name: String,
        days: u32,
        window: &mut Window,
        cx: &mut Context<CalendarEditor>,
    ) -> (MonthRow, Vec<Subscription>) {
        let mut subs = Vec::new();
        let n = cx.new(|cx| InputState::new(window, cx).placeholder("Month name").default_value(name));
        let d = cx.new(|cx| InputState::new(window, cx).placeholder("30").default_value(days.to_string()));
        for inp in [&n, &d] {
            subs.push(cx.subscribe_in(inp, window, |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.visual_changed(window, cx);
                }
            }));
        }
        (MonthRow { name: n, days: d, extra: toml::Table::new() }, subs)
    }

    pub fn make_weekday_input(
        name: String,
        window: &mut Window,
        cx: &mut Context<CalendarEditor>,
    ) -> (Entity<InputState>, Subscription) {
        let inp = cx.new(|cx| InputState::new(window, cx).placeholder("Weekday").default_value(name));
        let sub = cx.subscribe_in(&inp, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Change) {
                this.visual_changed(window, cx);
            }
        });
        (inp, sub)
    }
}

fn weekday_choices(weekdays: &[String]) -> Vec<Choice> {
    weekdays.iter().map(|w| Choice::new(w.clone(), Some(w.clone()))).collect()
}

fn month_name_choices(months: &[Month]) -> Vec<Choice> {
    months.iter().map(|m| Choice::new(m.name.clone(), Some(m.name.clone()))).collect()
}

fn holiday_month_choices(calendar: &Calendar) -> Vec<Choice> {
    let sample = super::preview::default_sample_year(calendar.effective_system());
    calendar
        .months_of_year(sample)
        .into_iter()
        .enumerate()
        .map(|(i, (name, _))| {
            let n = i + 1;
            Choice::new(format!("{n}. {name}"), Some(n.to_string()))
        })
        .collect()
}
