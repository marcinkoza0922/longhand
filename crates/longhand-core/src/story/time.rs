//! Times as written in records and resolved on the tick line
//! (`docs/design/file-formats/calendars-and-times.md`, "Times").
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
        let text = text.trim();
        if text.is_empty() {
            return Err(format!("The date is empty. {DATE_SHAPES}"));
        }
        let wrong = |what: &str| format!("\"{text}\" isn't a date: {what}. {DATE_SHAPES}");
        let (date, time) = match text.split_once('T') {
            Some((date, time)) => (date, Some(time)),
            None => (text, None),
        };
        let (negative, date) = match date.strip_prefix('-') {
            Some(date) => (true, date),
            None => (false, date),
        };
        let mut parts = date.split('-');
        let year = parts.next().unwrap_or_default();
        if year.is_empty() || !year.bytes().all(|b| b.is_ascii_digit()) {
            return Err(wrong("it doesn't start with a year"));
        }
        let year: i64 = year.parse().map_err(|_| wrong("the year is too large"))?;
        let year = if negative { -year } else { year };
        let mut counted = |name: &str| -> Result<Option<u32>, String> {
            let Some(part) = parts.next() else { return Ok(None) };
            match field(part) {
                None => Err(wrong(&format!("the {name} should be a number of one or two digits"))),
                Some(0) => Err(wrong(&format!("{name}s count from 1, so there is no {name} 0"))),
                Some(n) => Ok(Some(n)),
            }
        };
        let month = counted("month")?;
        let day = counted("day")?;
        if parts.next().is_some() {
            return Err(wrong("it has too many parts"));
        }
        let time = match time {
            None => None,
            Some(_) if day.is_none() => return Err(wrong("a time of day needs a day before it")),
            Some(time) => Some(parse_clock(time).map_err(|what| wrong(&what))?),
        };
        Ok(Self { year, month, day, time })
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

/// How dates are written, for error messages.
const DATE_SHAPES: &str = "Write a date as YEAR, YEAR-MM, YEAR-MM-DD, YEAR-MM-DDTHH:MM or YEAR-MM-DDTHH:MM:SS, \
                           such as 1182-03-14T18:00.";

/// One or two digits.
fn field(text: &str) -> Option<u32> {
    (matches!(text.len(), 1 | 2) && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok())?
}

/// `HH:MM` or `HH:MM:SS`. Hours are up to the calendar; minutes and
/// seconds are always 00 to 59.
pub(super) fn parse_clock(text: &str) -> Result<(u32, u32, Option<u32>), String> {
    let shape = || "the time of day should be HH:MM or HH:MM:SS".to_owned();
    let fields: Vec<u32> = text.split(':').map(field).collect::<Option<_>>().ok_or_else(shape)?;
    let (hour, minute, second) = match *fields.as_slice() {
        [hour, minute] => (hour, minute, None),
        [hour, minute, second] => (hour, minute, Some(second)),
        _ => return Err(shape()),
    };
    if minute >= 60 || second.is_some_and(|s| s >= 60) {
        return Err("minutes and seconds go from 00 to 59".to_owned());
    }
    Ok((hour, minute, second))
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
        let ways =
            [self.at.is_some(), self.from.is_some() || self.to.is_some(), self.after.is_some(), self.before.is_some()];
        match ways.iter().filter(|&&way| way).count() {
            0 => {
                return Err("A time needs one of at, from and to, after or before, such as at = \"1182-03-14\".".into());
            }
            1 => {}
            _ => return Err("A time takes only one of at, from and to, after and before.".into()),
        }
        match (&self.from, &self.to) {
            (Some(_), None) => {
                return Err("from needs a to: the time runs from the start of from to the end of to.".into());
            }
            (None, Some(_)) => {
                return Err("to needs a from: the time runs from the start of from to the end of to.".into());
            }
            _ => {}
        }
        for (key, date) in [("at", &self.at), ("from", &self.from), ("to", &self.to)] {
            if let Some(date) = date {
                Date::parse(date.as_str()).map_err(|e| format!("{key}: {e}"))?;
            }
        }
        for (key, relative) in [("after", &self.after), ("before", &self.before)] {
            let Some(relative) = relative else { continue };
            match (&relative.event, &relative.scene) {
                (Some(_), Some(_)) => {
                    return Err(format!("{key} names both an event and a scene; a time is relative to one of them."));
                }
                (None, None) => {
                    return Err(format!(
                        "{key} needs the event or scene it's relative to, such as {key} = {{ event = \"the-wedding\", offset = \"2d\" }}."
                    ));
                }
                _ => {}
            }
            if let Some(offset) = &relative.offset {
                parse_offset(offset, 86_400).map_err(|e| format!("{key}: {e}"))?;
            }
        }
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
        self.check()?;
        let calendar = self.calendar.as_ref();
        if let Some(at) = &self.at {
            return calendars.span(at.as_str(), calendar);
        }
        if let (Some(from), Some(to)) = (&self.from, &self.to) {
            let start = calendars.span(from.as_str(), calendar)?;
            let end = calendars.span(to.as_str(), calendar)?;
            if end.end < start.start {
                return Err(format!("It ends ({}) before it starts ({}).", to.as_str(), from.as_str()));
            }
            return Ok(Span { start: start.start, end: end.end, precision: Precision::Range });
        }
        let (relative, sign) = match (&self.after, &self.before) {
            (Some(after), _) => (after, 1),
            (None, Some(before)) => (before, -1),
            (None, None) => unreachable!("check() requires a way of giving the time"),
        };
        let Some(referenced) = referenced else {
            let reference = self.reference().expect("check() requires a reference");
            return Err(format!("It's relative to {reference}, which has no time."));
        };
        let per_day = calendars.lookup(calendar)?.0.seconds_per_day();
        let offset = match &relative.offset {
            Some(offset) => parse_offset(offset, per_day)? * sign,
            None => 0,
        };
        let moved = |tick: i64| tick.checked_add(offset).ok_or_else(|| "It's too far away to place.".to_owned());
        Ok(Span { start: moved(referenced.start)?, end: moved(referenced.end)?, precision: referenced.precision })
    }
}

impl fmt::Display for TimeRef {
    /// `the event "the-wedding"`, for messages.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Event(id) => write!(f, "the event \"{id}\""),
            Self::Scene(id) => write!(f, "the scene \"{id}\""),
        }
    }
}

/// Parse an offset (`2d`, `1d 6h`, `90m`, `1w`) into ticks, a day being
/// `seconds_per_day`.
pub fn parse_offset(text: &str, seconds_per_day: i64) -> Result<i64, String> {
    let text = text.trim();
    let wrong = || {
        format!(
            "\"{text}\" isn't an offset. Write one or more amounts with units w (weeks), d (days), h (hours), \
             m (minutes) or s (seconds), such as 2d or 1d 6h."
        )
    };
    let too_large = || format!("The offset \"{text}\" is too large.");
    if text.is_empty() {
        return Err(wrong());
    }
    let mut rest = text;
    let mut total: i64 = 0;
    while !rest.is_empty() {
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let Some((number, after)) = rest.split_at_checked(digits).filter(|_| digits > 0) else {
            return Err(wrong());
        };
        let amount: i64 = number.parse().map_err(|_| too_large())?;
        let mut after = after.chars();
        let unit = match after.next() {
            Some('w') => seconds_per_day.checked_mul(7).ok_or_else(too_large)?,
            Some('d') => seconds_per_day,
            Some('h') => 3600,
            Some('m') => 60,
            Some('s') => 1,
            _ => return Err(wrong()),
        };
        total = amount.checked_mul(unit).and_then(|n| total.checked_add(n)).ok_or_else(too_large)?;
        rest = after.as_str().trim_start();
    }
    Ok(total)
}

#[cfg(test)]
mod tests;
