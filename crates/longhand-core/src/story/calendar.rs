//! Calendars: `timeline/calendars/<id>.toml`, and the tick line every
//! calendar maps to (`docs/design.md` §3, "Calendars").
//!
//! A tick is a second. Tick 0 is the start of 1-01-01 in the default
//! calendar. Each other calendar is placed on the line by its `epoch` (the
//! date in another calendar where its own 1-01-01 falls), or starts at tick
//! 0 without one.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::time::{Date, Span};
use crate::Slug;

pub const CALENDARS_DIR: &str = "timeline/calendars";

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
        // Placeholder until the real one: no checks beyond serde's.
        toml::from_str(text).map_err(|e| e.to_string())
    }

    /// Check what serde can't: at least one month, no month without days,
    /// hours per day above 0, the leap month and first weekday exist,
    /// leap divisors above 0, the epoch's date parses.
    pub fn validate(&self) -> Result<(), String> {
        todo!("milestone 6: Calendar::validate")
    }

    pub fn is_leap(&self, year: i64) -> bool {
        let _ = year;
        todo!("milestone 6: Calendar::is_leap")
    }

    pub fn days_in_year(&self, year: i64) -> i64 {
        let _ = year;
        todo!("milestone 6: Calendar::days_in_year")
    }

    /// Days in a month (1-based) of a year, leap days included.
    pub fn days_in_month(&self, year: i64, month: u32) -> u32 {
        let _ = (year, month);
        todo!("milestone 6: Calendar::days_in_month")
    }

    pub fn seconds_per_day(&self) -> i64 {
        i64::from(self.hours_per_day) * 3600
    }

    /// The span of a date in this calendar, in seconds from this
    /// calendar's own 1-01-01: the whole year, month or day, or an
    /// instant. Fails if the month, day or time doesn't exist.
    pub fn local_span(&self, date: &Date) -> Result<Span, String> {
        let _ = date;
        todo!("milestone 6: Calendar::local_span")
    }

    /// The date at a number of seconds from this calendar's own 1-01-01.
    pub fn local_date(&self, seconds: i64) -> DateTime {
        let _ = seconds;
        todo!("milestone 6: Calendar::local_date")
    }

    /// The weekday's name at that many seconds from 1-01-01, if the
    /// calendar has weekdays.
    pub fn weekday(&self, seconds: i64) -> Option<&str> {
        let _ = seconds;
        todo!("milestone 6: Calendar::weekday")
    }
}

/// Every calendar of a project, placed on the tick line.
#[derive(Debug, Clone)]
pub struct Calendars {
    default: Slug,
    calendars: BTreeMap<Slug, Calendar>,
    /// The tick of each calendar's 1-01-01.
    offsets: BTreeMap<Slug, i64>,
}

impl Default for Calendars {
    /// Only the built-in Gregorian calendar, which is the default.
    fn default() -> Self {
        let id = Slug::new(GREGORIAN).expect("a valid id");
        let mut calendar: Calendar = toml::from_str(GREGORIAN_TOML).expect("the built-in calendar parses");
        calendar.id = Some(id.clone());
        Self {
            default: id.clone(),
            calendars: BTreeMap::from([(id.clone(), calendar)]),
            offsets: BTreeMap::from([(id, 0)]),
        }
    }
}

impl Calendars {
    /// The project's calendars (`gregorian` is added unless the project has
    /// its own), with `default` as the default calendar (`gregorian` if
    /// `None` or if it doesn't exist; that is a problem). Returns the
    /// problems found placing them on the tick line (a bad `epoch`, a
    /// cycle), as `(calendar, message)`; such a calendar starts at tick 0.
    pub fn new(default: Option<&Slug>, calendars: BTreeMap<Slug, Calendar>) -> (Self, Vec<(Slug, String)>) {
        // Placeholder until the real one (epochs, problems): every
        // calendar at tick 0.
        let mut out = Self::default();
        for (id, mut calendar) in calendars {
            calendar.id = Some(id.clone());
            out.offsets.insert(id.clone(), 0);
            out.calendars.insert(id, calendar);
        }
        if let Some(default) = default.filter(|d| out.calendars.contains_key(*d)) {
            out.default = default.clone();
        }
        (out, Vec::new())
    }

    pub fn default_id(&self) -> &Slug {
        &self.default
    }

    pub fn default_calendar(&self) -> &Calendar {
        &self.calendars[&self.default]
    }

    pub fn get(&self, id: &Slug) -> Option<&Calendar> {
        self.calendars.get(id)
    }

    /// By id, the default first.
    pub fn iter(&self) -> impl Iterator<Item = (&Slug, &Calendar)> {
        let default = self.calendars.get_key_value(&self.default);
        default.into_iter().chain(self.calendars.iter().filter(|(id, _)| **id != self.default))
    }

    /// The tick of a calendar's 1-01-01.
    pub fn offset(&self, id: &Slug) -> Option<i64> {
        self.offsets.get(id).copied()
    }

    /// A date in a calendar (the default if `None`) as a span of ticks.
    pub fn span(&self, date: &str, calendar: Option<&Slug>) -> Result<Span, String> {
        let _ = (date, calendar);
        todo!("milestone 6: Calendars::span")
    }

    /// A tick as a date in a calendar (the default if `None`).
    pub fn date_at(&self, tick: i64, calendar: Option<&Slug>) -> DateTime {
        let _ = (tick, calendar);
        todo!("milestone 6: Calendars::date_at")
    }

    /// A span as the writer reads it, in a calendar (the default if
    /// `None`), to its precision: "1182 AC", "Thaw 1182 AC",
    /// "14 Thaw 1182 AC", "14 Thaw 1182 AC, 18:00", a range as
    /// "3 – 5 Thaw 1182 AC" or "Thaw – Seedfall 1182 AC".
    pub fn format(&self, span: &Span, calendar: Option<&Slug>) -> String {
        let _ = (span, calendar);
        todo!("milestone 6: Calendars::format")
    }

    /// The length of a gap between two ticks, in words, for the timeline:
    /// "the same day", "3 hours later", "2 days later", "about 3 months
    /// later", "5 years earlier". Months and years are approximate (the
    /// default calendar's average lengths).
    pub fn gap(&self, from: i64, to: i64) -> String {
        let _ = (from, to);
        todo!("milestone 6: Calendars::gap")
    }
}
