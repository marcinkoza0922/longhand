//! Calendars: `codex/calendars/<id>.toml`, real-world calendar systems,
//! holidays/festivals, and the tick line every synced calendar maps to
//! (`docs/design/file-formats/calendars-and-times.md`).
//!
//! A tick is a second. Tick 0 is the start of 1-01-01 in the default
//! calendar. Real-world calendars (Gregorian, Julian, Chinese, Hebrew,
//! Islamic, Persian, French Republican) synchronize automatically via
//! universal Rata Die day counts. Fictional calendars synchronize with one
//! another (or with real-world calendars) by mapping a date in one calendar
//! to a date in another — provided both calendars share the same day length.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::time::Date;
use crate::Slug;

pub const CALENDARS_DIR: &str = "codex/calendars";

/// The id of the built-in calendar.
pub const GREGORIAN: &str = "gregorian";

/// The built-in Gregorian calendar's file.
pub const GREGORIAN_TOML: &str = include_str!("../defaults/calendars/gregorian.toml");

fn is_default_system(system: &CalendarSystem) -> bool {
    *system == CalendarSystem::Custom
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// A calendar file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Calendar {
    /// Taken from the file name; not stored in the file.
    #[serde(skip)]
    pub id: Option<Slug>,
    pub name: String,
    /// Built-in real-world calendar system, or `custom` (default) for fictional calendars.
    #[serde(default, skip_serializing_if = "is_default_system")]
    pub system: CalendarSystem,
    /// Written after the year: "1182 AC".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub epoch_label: String,
    #[serde(default = "default_hours_per_day")]
    pub hours_per_day: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weekdays: Vec<String>,
    /// The weekday of 1-01-01; the first weekday if absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_weekday: Option<String>,
    /// Date alignment mapping a date in this calendar (default `1-01-01`) to
    /// `at` in another calendar with the same day length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epoch: Option<EpochAnchor>,
    #[serde(default, rename = "month", skip_serializing_if = "Vec::is_empty")]
    pub months: Vec<Month>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leap: Option<LeapRule>,
    /// Important dates, holidays, and multi-day festivals in this calendar.
    #[serde(default, rename = "holiday", skip_serializing_if = "Vec::is_empty")]
    pub holidays: Vec<Holiday>,
    /// For real-world calendar presets: hide the curated built-in holidays.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_builtin_holidays: bool,
    #[serde(flatten)]
    pub extra: toml::Table,
}

fn default_hours_per_day() -> u32 {
    24
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Month {
    pub name: String,
    pub days: u32,
    #[serde(flatten)]
    pub extra: toml::Table,
}

/// `[leap]`: a year is a leap year if divisible by `every`, unless
/// divisible by `except_every`, unless divisible by `but_every`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeapRule {
    pub every: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub except_every: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub but_every: Option<u32>,
    /// The month that gets the extra days.
    pub month: String,
    #[serde(default = "one")]
    pub extra_days: u32,
    #[serde(flatten)]
    pub extra: toml::Table,
}

fn one() -> u32 {
    1
}

/// `epoch = { at = "1-03-21", calendar = "gregorian" }`
/// or `epoch = { date = "1182-01-14", at = "2024-03-21", calendar = "gregorian" }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EpochAnchor {
    /// The date in THIS calendar that aligns with `at` in `calendar`.
    /// Defaults to `"1-01-01"` when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    pub at: String,
    pub calendar: Slug,
}

/// A point in a calendar, broken down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    pub year: i64,
    /// 1-based.
    pub month: u32,
    /// 1-based.
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Calendar {
    /// Parse and check a calendar file's text. The error says what's wrong
    /// in words for the writer (or an agent).
    pub fn parse(text: &str) -> Result<Self, String> {
        let calendar: Self = toml::from_str(text).map_err(|e| e.to_string().trim_end().to_owned())?;
        calendar.validate()?;
        Ok(calendar)
    }

    /// The effective calendar system: explicit `system`, or `Gregorian` for the
    /// built-in `gregorian.toml` (which omits `system` for backward compatibility).
    pub fn effective_system(&self) -> CalendarSystem {
        if self.system != CalendarSystem::Custom {
            return self.system;
        }
        if self.is_builtin_gregorian() {
            CalendarSystem::Gregorian
        } else {
            CalendarSystem::Custom
        }
    }

    /// True if this calendar matches the built-in Gregorian definition.
    pub(super) fn is_builtin_gregorian(&self) -> bool {
        self.id.as_ref().map(Slug::as_str) == Some(GREGORIAN)
            && self.hours_per_day == 24
            && self.months.len() == 12
            && self.months.first().is_some_and(|m| m.name == "January" && m.days == 31)
            && self.months.get(1).is_some_and(|m| m.name == "February" && m.days == 28)
            && self.leap.as_ref().is_some_and(|l| {
                l.every == 4 && l.except_every == Some(100) && l.but_every == Some(400) && l.extra_days == 1
            })
    }

    pub fn is_real_world(&self) -> bool {
        self.effective_system().is_real_world()
    }

    /// Rata Die of `1-01-01` for real-world calendars; `None` for fictional ones.
    pub fn origin_rd(&self) -> Option<i64> {
        self.effective_system().origin_rd()
    }

    /// Number of months in `year`.
    pub fn month_count(&self, year: i64) -> u32 {
        let sys = self.effective_system();
        if sys == CalendarSystem::Custom {
            u32::try_from(self.months.len()).unwrap_or(u32::MAX)
        } else {
            sys.month_count(year)
        }
    }

    /// Maximum number of months any year in this calendar can have.
    pub fn max_months(&self) -> u32 {
        let sys = self.effective_system();
        if sys == CalendarSystem::Custom {
            u32::try_from(self.months.len()).unwrap_or(u32::MAX)
        } else {
            sys.max_months()
        }
    }

    /// Name of the 1-based `month` in `year`.
    pub fn month_name(&self, year: i64, month: u32) -> Cow<'_, str> {
        let sys = self.effective_system();
        if sys == CalendarSystem::Custom {
            self.month(month).map_or(Cow::Borrowed(""), |m| Cow::Borrowed(m.name.as_str()))
        } else {
            sys.month_name(year, month)
        }
    }

    /// Every `(month_name, days)` in `year`.
    pub fn months_of_year(&self, year: i64) -> Vec<(String, u32)> {
        let count = self.month_count(year);
        (1..=count)
            .map(|m| (self.month_name(year, m).into_owned(), self.days_in_month(year, m)))
            .collect()
    }

    /// Weekday names for this calendar.
    pub fn effective_weekdays(&self) -> Vec<&str> {
        if !self.weekdays.is_empty() {
            return self.weekdays.iter().map(String::as_str).collect();
        }
        self.effective_system().weekdays().to_vec()
    }

    /// Format a year with this calendar's `epoch_label` (e.g. `"1182 AC"` or `"1182"`).
    pub fn format_year(&self, year: i64) -> String {
        match self.epoch_label.as_str() {
            "" => year.to_string(),
            label => format!("{year} {label}"),
        }
    }

    /// Optional extra information about `year` (e.g. Chinese sexagenary cycle
    /// and zodiac animal).
    pub fn year_subtitle(&self, year: i64) -> Option<String> {
        self.effective_system().year_subtitle(year)
    }

    /// Check what serde can't: at least one month (for custom calendars), no
    /// month without days, hours per day above 0 (and 24 for real-world
    /// systems), the leap month and first weekday exist, leap divisors above
    /// 0, epoch dates parse, and holidays are valid.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("The calendar has no name: add name = \"…\".".into());
        }
        if self.hours_per_day == 0 {
            return Err("hours_per_day is 0; a day needs at least 1 hour.".into());
        }
        if self.system.is_real_world() {
            if self.name != self.system.default_name() {
                return Err(format!(
                    "The built-in {} calendar can't be renamed (keep name = \"{}\").",
                    self.system.default_name(),
                    self.system.default_name()
                ));
            }
            if self.hours_per_day != 24 {
                return Err(format!(
                    "{} is a real-world calendar and must have 24 hours per day (not {}).",
                    self.system.default_name(),
                    self.hours_per_day
                ));
            }
        } else {
            if self.months.is_empty() {
                return Err("The calendar has no months: add a [[month]] with a name and its number of days.".into());
            }
            distinct_names("Month", "months", self.months.iter().map(|m| m.name.as_str()))?;
            if let Some(month) = self.months.iter().find(|m| m.days == 0) {
                return Err(format!("The month \"{}\" has 0 days; a month needs at least 1.", month.name));
            }
            distinct_names("Weekday", "weekdays", self.weekdays.iter().map(String::as_str))?;
            if let Some(first) = &self.first_weekday {
                if self.weekdays.is_empty() {
                    return Err(format!(
                        "first_weekday is \"{first}\", but the calendar has no weekdays: add weekdays = [\"…\", …] \
                         or remove first_weekday."
                    ));
                }
                if !self.weekdays.contains(first) {
                    return Err(format!(
                        "first_weekday \"{first}\" isn't one of the weekdays ({}).",
                        self.weekdays.join(", ")
                    ));
                }
            }
            if let Some(leap) = &self.leap {
                for (key, value) in
                    [("every", Some(leap.every)), ("except_every", leap.except_every), ("but_every", leap.but_every)]
                {
                    if value == Some(0) {
                        return Err(format!("In [leap], {key} is 0; it needs to be 1 or more."));
                    }
                }
                if leap.but_every.is_some() && leap.except_every.is_none() {
                    return Err("In [leap], but_every needs except_every: it brings back some of the years \
                                except_every leaves out."
                        .into());
                }
                if self.month_number(&leap.month).is_none() {
                    return Err(format!(
                        "The leap month \"{}\" isn't one of the months ({}).",
                        leap.month,
                        self.months.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", ")
                    ));
                }
            }
        }
        if let Some(epoch) = &self.epoch {
            if let Some(from) = &epoch.date {
                Date::parse(from).map_err(|e| format!("The epoch's local date: {e}"))?;
            }
            Date::parse(&epoch.at).map_err(|e| format!("The epoch's date: {e}"))?;
        }
        let max_months = self.max_months();
        for (i, holiday) in self.holidays.iter().enumerate() {
            if holiday.name.trim().is_empty() {
                return Err(format!("Holiday {} has no name.", i + 1));
            }
            if holiday.month == 0 || holiday.month > max_months {
                return Err(format!(
                    "Holiday \"{}\" has month {}, which isn't between 1 and {max_months}.",
                    holiday.name, holiday.month
                ));
            }
            if holiday.day == 0 {
                return Err(format!("Holiday \"{}\" has day 0; days count from 1.", holiday.name));
            }
            if holiday.days == 0 {
                return Err(format!("Holiday \"{}\" has 0 days; duration must be at least 1.", holiday.name));
            }
        }
        Ok(())
    }
}

/// Names must be there and differ: "Month 3 has no name", "Two months are
/// called …".
fn distinct_names<'a>(what: &str, plural: &str, names: impl Iterator<Item = &'a str>) -> Result<(), String> {
    let mut seen = Vec::new();
    for (i, name) in names.enumerate() {
        if name.trim().is_empty() {
            return Err(format!("{what} {} has no name.", i + 1));
        }
        if seen.contains(&name) {
            return Err(format!("Two {plural} are called \"{name}\"; each needs its own name."));
        }
        seen.push(name);
    }
    Ok(())
}

/// "1 day", "3 days".
fn counted(n: i64, unit: &str) -> String {
    if n == 1 { format!("1 {unit}") } else { format!("{n} {unit}s") }
}

mod calendars;
mod days;
mod format;
pub mod holidays;
mod reading;
mod serialize;
pub mod systems;

pub use calendars::Calendars;
pub use holidays::{Holiday, ResolvedHoliday};
pub use reading::WrittenDate;
pub use systems::CalendarSystem;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_systems;
