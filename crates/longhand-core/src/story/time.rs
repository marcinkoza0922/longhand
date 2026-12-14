//! Times as written in records and resolved on the tick line
//! (`docs/design.md` §3, "Times").
//!
//! A [`TimeSpec`] is what a file says (`at`, `from`/`to`, `after`/`before`,
//! `calendar`, `label`), kept as written so it round-trips; a [`Span`] is
//! where it falls on the tick line once resolved.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize};

use super::calendar::Calendars;
use crate::Slug;

/// How finely a time is known: the unit its date names, or a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Precision {
    Year,
    Month,
    Day,
    Minute,
    Second,
    /// `from`/`to`.
    Range,
}

/// A date as written: `Y`, `Y-MM`, `Y-MM-DD`, `Y-MM-DDTHH:MM` or
/// `Y-MM-DDTHH:MM:SS`, `Y` being one or more digits with an optional `-`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub year: i64,
    pub month: Option<u32>,
    pub day: Option<u32>,
    /// Hour, minute, and second if given.
    pub time: Option<(u32, u32, Option<u32>)>,
}

impl Date {
    /// Parse a date; the error says which part is wrong. Only the shape is
    /// checked here: whether month 13 exists is up to the calendar.
    pub fn parse(text: &str) -> Result<Self, String> {
        let _ = text;
        todo!("milestone 6: Date::parse")
    }

    /// The unit the date names.
    pub fn precision(&self) -> Precision {
        match (self.month, self.day, self.time) {
            (None, ..) => Precision::Year,
            (Some(_), None, _) => Precision::Month,
            (Some(_), Some(_), None) => Precision::Day,
            (.., Some((_, _, None))) => Precision::Minute,
            (.., Some((_, _, Some(_)))) => Precision::Second,
        }
    }
}

impl fmt::Display for Date {
    /// The canonical form, which [`Date::parse`] reads back:
    /// `1182-03-14T18:00`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.year)?;
        if let Some(month) = self.month {
            write!(f, "-{month:02}")?;
        }
        if let Some(day) = self.day {
            write!(f, "-{day:02}")?;
        }
        if let Some((hour, minute, second)) = self.time {
            write!(f, "T{hour:02}:{minute:02}")?;
            if let Some(second) = second {
                write!(f, ":{second:02}")?;
            }
        }
        Ok(())
    }
}

/// A resolved time: ticks `[start, end)`; an instant has `start == end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: i64,
    pub end: i64,
    pub precision: Precision,
}

impl Span {
    pub fn instant(tick: i64, precision: Precision) -> Self {
        Self { start: tick, end: tick, precision }
    }

    pub fn is_instant(&self) -> bool {
        self.start == self.end
    }

    /// The smallest span covering both (precision `Range` unless equal).
    pub fn hull(&self, other: &Span) -> Span {
        if self == other {
            return *self;
        }
        Span { start: self.start.min(other.start), end: self.end.max(other.end), precision: Precision::Range }
    }

    /// Moved by `ticks`, keeping its length and precision.
    pub fn shifted(&self, ticks: i64) -> Span {
        Span { start: self.start + ticks, end: self.end + ticks, precision: self.precision }
    }
}

/// A date in a file: a string, or a bare year as a number (`at = 1182`,
/// `at: 1182` in YAML). Kept as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct DateText(pub String);

impl<'de> Deserialize<'de> for DateText {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Text(String),
            Year(i64),
        }
        Ok(match Raw::deserialize(deserializer)? {
            Raw::Text(text) => DateText(text),
            Raw::Year(year) => DateText(year.to_string()),
        })
    }
}

impl DateText {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A time as a record states it. Exactly one of `at`, `from` and `to`
/// (together), `after` or `before` is set ([`TimeSpec::check`]).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TimeSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<DateText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<DateText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<DateText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Relative>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Relative>,
    /// The calendar of `at`, `from` and `to`; the default if absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar: Option<Slug>,
    /// Shown instead of the dates ("spring of 1182").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Keys this version doesn't know, kept so they survive a save. (JSON
    /// values, so the same type reads from TOML and YAML.)
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// `after`/`before = { event = "the-wedding", offset = "2d" }`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Relative {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<Slug>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<Slug>,
    /// `<n><unit>…` with units `w`, `d`, `h`, `m`, `s`; none means 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<String>,
}

/// What a relative time is relative to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeRef {
    Event(Slug),
    Scene(Slug),
}

impl TimeSpec {
    /// An exact or fuzzy date, `at = "<date>"`.
    pub fn at(date: impl Into<String>) -> Self {
        Self { at: Some(DateText(date.into())), ..Self::default() }
    }

    /// Check the shape: exactly one way of giving the time, dates that
    /// parse, an offset that parses, a relative time naming exactly one of
    /// `event` and `scene`. References and calendars aren't checked here.
    pub fn check(&self) -> Result<(), String> {
        // Placeholder until the real one.
        Ok(())
    }

    /// What `after`/`before` refers to, if it's relative.
    pub fn reference(&self) -> Option<TimeRef> {
        let rel = self.after.as_ref().or(self.before.as_ref())?;
        match (&rel.event, &rel.scene) {
            (Some(event), _) => Some(TimeRef::Event(event.clone())),
            (None, Some(scene)) => Some(TimeRef::Scene(scene.clone())),
            (None, None) => None,
        }
    }

    /// Resolve a time. `referenced` is the resolved span of
    /// [`Self::reference`], for a relative time; it's not used otherwise.
    /// Fails, in words, on a bad shape, an unknown calendar, a date the
    /// calendar doesn't have, or a missing reference.
    pub fn resolve(&self, calendars: &Calendars, referenced: Option<&Span>) -> Result<Span, String> {
        let _ = (calendars, referenced);
        todo!("milestone 6: TimeSpec::resolve")
    }
}

/// Parse an offset (`2d`, `1d 6h`, `90m`, `1w`) into ticks, a day being
/// `seconds_per_day`.
pub fn parse_offset(text: &str, seconds_per_day: i64) -> Result<i64, String> {
    let _ = (text, seconds_per_day);
    todo!("milestone 6: parse_offset")
}
