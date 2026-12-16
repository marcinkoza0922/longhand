//! Calendars: `codex/calendars/<id>.toml`, and the tick line every
//! calendar maps to (`docs/design/file-formats/calendars-and-times.md`).
//!
//! A tick is a second. Tick 0 is the start of 1-01-01 in the default
//! calendar. Each other calendar is placed on the line by its `epoch` (the
//! date in another calendar where its own 1-01-01 falls), or starts at tick
//! 0 without one.

use serde::{Deserialize, Serialize};

use super::time::Date;
use crate::Slug;

pub const CALENDARS_DIR: &str = "codex/calendars";

/// The id of the built-in calendar.
pub const GREGORIAN: &str = "gregorian";

/// The built-in Gregorian calendar's file.
pub const GREGORIAN_TOML: &str = include_str!("../defaults/calendars/gregorian.toml");

/// A calendar file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Calendar {
    /// Taken from the file name; not stored in the file.
    #[serde(skip)]
    pub id: Option<Slug>,
    pub name: String,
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
    /// Where this calendar's 1-01-01 falls in another calendar. Ignored
    /// for the default calendar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epoch: Option<EpochAnchor>,
    #[serde(rename = "month")]
    pub months: Vec<Month>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leap: Option<LeapRule>,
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

/// `epoch = { at = "1-03-21", calendar = "gregorian" }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EpochAnchor {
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

    /// Check what serde can't: at least one month, no month without days,
    /// hours per day above 0, the leap month and first weekday exist,
    /// leap divisors above 0, the epoch's date parses.
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("The calendar has no name: add name = \"…\".".into());
        }
        if self.months.is_empty() {
            return Err("The calendar has no months: add a [[month]] with a name and its number of days.".into());
        }
        distinct_names("Month", "months", self.months.iter().map(|m| m.name.as_str()))?;
        if let Some(month) = self.months.iter().find(|m| m.days == 0) {
            return Err(format!("The month \"{}\" has 0 days; a month needs at least 1.", month.name));
        }
        if self.hours_per_day == 0 {
            return Err("hours_per_day is 0; a day needs at least 1 hour.".into());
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
        if let Some(epoch) = &self.epoch {
            Date::parse(&epoch.at).map_err(|e| format!("The epoch's date: {e}"))?;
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
mod reading;

pub use calendars::Calendars;
pub use reading::WrittenDate;

#[cfg(test)]
mod tests;
