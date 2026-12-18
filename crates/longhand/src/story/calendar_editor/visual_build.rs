//! Building a validated [`Calendar`] from the graphical editor controls,
//! adding holidays, and filtering compatible sync target calendars by day length.

use std::collections::BTreeMap;

use gpui_kit::component::input::InputState;
use gpui_kit::*;
use longhand_core::Slug;
use longhand_core::story::calendar::{Calendar, EpochAnchor, Holiday, LeapRule, Month};
use longhand_core::story::time::Date;

use super::visual::VisualState;
use crate::sheet::Choice;

impl VisualState {
    /// Build a validated [`Calendar`] from the current graphical controls.
    pub fn build_calendar(&self, id: &Slug, cx: &App) -> Result<Calendar, String> {
        let name = if self.system.is_real_world() {
            self.system.default_name().to_owned()
        } else {
            let name = self.name.read(cx).value().trim().to_owned();
            if name.is_empty() {
                return Err("Give the calendar a name.".into());
            }
            name
        };
        let epoch_label = self.epoch_label.read(cx).value().trim().to_owned();
        let hours_per_day = if self.system.is_real_world() {
            24
        } else {
            self.hours_per_day
                .read(cx)
                .value()
                .trim()
                .parse::<u32>()
                .map_err(|_| "Day length must be a positive whole number of hours.".to_owned())?
        };
        let (weekdays, first_weekday, months, leap, epoch) = if self.system.is_real_world() {
            (Vec::new(), None, Vec::new(), None, None)
        } else {
            let weekdays: Vec<String> = self.weekdays.iter().map(|w| w.read(cx).value().trim().to_owned()).collect();
            let first_weekday = (!weekdays.is_empty())
                .then(|| self.first_weekday.read(cx).selected_value().cloned().flatten())
                .flatten();
            let mut months = Vec::with_capacity(self.months.len());
            for (i, row) in self.months.iter().enumerate() {
                let m_name = row.name.read(cx).value().trim().to_owned();
                let m_days: u32 = row
                    .days
                    .read(cx)
                    .value()
                    .trim()
                    .parse()
                    .map_err(|_| format!("Month {} needs a whole number of days.", i + 1))?;
                months.push(Month { name: m_name, days: m_days, extra: row.extra.clone() });
            }
            let leap = if self.has_leap {
                let every: u32 = self
                    .leap_every
                    .read(cx)
                    .value()
                    .trim()
                    .parse()
                    .map_err(|_| "Leap interval (“every N years”) must be a positive number.".to_owned())?;
                let opt_num = |input: &Entity<InputState>, label: &str| -> Result<Option<u32>, String> {
                    let s = input.read(cx).value().trim().to_owned();
                    if s.is_empty() {
                        Ok(None)
                    } else {
                        s.parse::<u32>().map(Some).map_err(|_| format!("Leap “{label}” must be a whole number."))
                    }
                };
                let except_every = opt_num(&self.leap_except, "except every")?;
                let but_every = opt_num(&self.leap_but, "unless every")?;
                let extra_days: u32 = self
                    .leap_extra_days
                    .read(cx)
                    .value()
                    .trim()
                    .parse()
                    .map_err(|_| "Leap extra days must be a whole number.".to_owned())?;
                let month = self
                    .leap_month
                    .read(cx)
                    .selected_value()
                    .cloned()
                    .flatten()
                    .or_else(|| months.last().map(|m| m.name.clone()))
                    .unwrap_or_default();
                Some(LeapRule { every, except_every, but_every, month, extra_days, extra: self.leap_extra.clone() })
            } else {
                None
            };
            let epoch = if self.has_sync {
                let target_str = self
                    .sync_target
                    .read(cx)
                    .selected_value()
                    .cloned()
                    .flatten()
                    .ok_or_else(|| {
                        "No other calendar with the same day length is available to sync with.".to_owned()
                    })?;
                let calendar = Slug::new(target_str).map_err(|e| e.to_string())?;
                let local_str = self.sync_local_date.read(cx).value().trim().to_owned();
                let other_str = self.sync_other_date.read(cx).value().trim().to_owned();
                Date::parse(&other_str).map_err(|e| format!("Target calendar date: {e}"))?;
                let date = if local_str.is_empty() || local_str == "1-01-01" {
                    None
                } else {
                    Date::parse(&local_str).map_err(|e| format!("Local calendar date: {e}"))?;
                    Some(local_str)
                };
                Some(EpochAnchor { date, at: other_str, calendar })
            } else {
                None
            };
            (weekdays, first_weekday, months, leap, epoch)
        };

        let calendar = Calendar {
            id: Some(id.clone()),
            name,
            system: self.system,
            epoch_label,
            hours_per_day,
            weekdays,
            first_weekday,
            epoch,
            months,
            leap,
            holidays: self.holidays.clone(),
            hide_builtin_holidays: self.hide_builtin_holidays,
            extra: self.extra.clone(),
        };
        calendar.validate()?;
        Ok(calendar)
    }

    /// Parse the inline "Add important date / festival" form and append to `self.holidays`.
    pub fn try_add_holiday(&mut self, window: &mut Window, cx: &mut App) -> Result<(), String> {
        let name = self.new_holiday_name.read(cx).value().trim().to_owned();
        if name.is_empty() {
            return Err("Give the holiday or festival a name.".into());
        }
        let year_str = self.new_holiday_year.read(cx).value().trim().to_owned();
        let year = if year_str.is_empty() {
            None
        } else {
            Some(year_str.parse::<i64>().map_err(|_| "Year must be a number (or blank for every year).".to_owned())?)
        };
        let month: u32 = self
            .new_holiday_month
            .read(cx)
            .selected_value()
            .cloned()
            .flatten()
            .and_then(|s| s.parse().ok())
            .unwrap_or(1);
        let day: u32 = self
            .new_holiday_day
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|&d| d >= 1)
            .ok_or_else(|| "Start day must be 1 or more.".to_owned())?;
        let days: u32 = self
            .new_holiday_days
            .read(cx)
            .value()
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|&d| d >= 1)
            .ok_or_else(|| "Duration must be at least 1 day.".to_owned())?;
        let note = self.new_holiday_note.read(cx).value().trim().to_owned();
        self.holidays.push(Holiday { name, year, month, day, days, note });
        self.holiday_error = None;
        self.new_holiday_name.update(cx, |s, cx| s.set_value("", window, cx));
        self.new_holiday_year.update(cx, |s, cx| s.set_value("", window, cx));
        self.new_holiday_day.update(cx, |s, cx| s.set_value("1", window, cx));
        self.new_holiday_days.update(cx, |s, cx| s.set_value("1", window, cx));
        self.new_holiday_note.update(cx, |s, cx| s.set_value("", window, cx));
        Ok(())
    }
}

/// Other calendars in the project (including built-in Gregorian) that share
/// `hours_per_day`, so they can legally sync with this calendar.
pub(super) fn compatible_calendar_choices(
    others: &BTreeMap<Slug, Calendar>,
    self_id: &Slug,
    hours_per_day: u32,
) -> Vec<Choice> {
    let mut choices = Vec::new();
    let gregorian_slug = Slug::new(longhand_core::story::calendar::GREGORIAN).expect("valid");
    let has_own_gregorian = others.contains_key(&gregorian_slug) || self_id == &gregorian_slug;
    if !has_own_gregorian && hours_per_day == 24 {
        choices.push(Choice::new("Gregorian (24h)", Some("gregorian".into())));
    }
    for (id, cal) in others {
        if id != self_id && cal.hours_per_day == hours_per_day {
            choices.push(Choice::new(format!("{} ({}h)", cal.name, cal.hours_per_day), Some(id.to_string())));
        }
    }
    choices
}

/// Other calendars that CANNOT sync because their day length differs.
pub(super) fn incompatible_calendar_names(
    others: &BTreeMap<Slug, Calendar>,
    self_id: &Slug,
    hours_per_day: u32,
) -> Vec<String> {
    let mut names = Vec::new();
    let gregorian_slug = Slug::new(longhand_core::story::calendar::GREGORIAN).expect("valid");
    let has_own_gregorian = others.contains_key(&gregorian_slug) || self_id == &gregorian_slug;
    if !has_own_gregorian && hours_per_day != 24 {
        names.push("Gregorian (24h)".to_owned());
    }
    for (id, cal) in others {
        if id != self_id && cal.hours_per_day != hours_per_day {
            names.push(format!("{} ({}h)", cal.name, cal.hours_per_day));
        }
    }
    names
}
