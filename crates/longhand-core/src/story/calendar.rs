//! Calendars: `timeline/calendars/<id>.toml`, and the tick line every
//! calendar maps to (`docs/design/file-formats/calendars-and-times.md`).
//!
//! A tick is a second. Tick 0 is the start of 1-01-01 in the default
//! calendar. Each other calendar is placed on the line by its `epoch` (the
//! date in another calendar where its own 1-01-01 falls), or starts at tick
//! 0 without one.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::time::{Date, Precision, Span};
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

    pub fn is_leap(&self, year: i64) -> bool {
        let Some(leap) = &self.leap else { return false };
        let divides = |n: u32| n != 0 && year.rem_euclid(i64::from(n)) == 0;
        divides(leap.every) && !(leap.except_every.is_some_and(divides) && !leap.but_every.is_some_and(divides))
    }

    pub fn days_in_year(&self, year: i64) -> i64 {
        self.common_year_days() + if self.is_leap(year) { self.leap_days() } else { 0 }
    }

    /// Days in a month (1-based) of a year, leap days included.
    pub fn days_in_month(&self, year: i64, month: u32) -> u32 {
        let Some(m) = (month as usize).checked_sub(1).and_then(|i| self.months.get(i)) else { return 0 };
        let leap = self.leap.as_ref().filter(|leap| leap.month == m.name && self.is_leap(year));
        m.days + leap.map_or(0, |leap| leap.extra_days)
    }

    pub fn seconds_per_day(&self) -> i64 {
        i64::from(self.hours_per_day) * 3600
    }

    /// The span of a date in this calendar, in seconds from this
    /// calendar's own 1-01-01: the whole year, month or day, or an
    /// instant. Fails if the month, day or time doesn't exist.
    pub fn local_span(&self, date: &Date) -> Result<Span, String> {
        let year = i128::from(date.year);
        let year_start = self.days_before_year(year);
        let (start_day, end_day) = match date.month {
            None => (year_start, self.days_before_year(year + 1)),
            Some(month) => {
                if month == 0 || month as usize > self.months.len() {
                    let count = counted(self.months.len() as i64, "month");
                    return Err(format!("{} has {count}, so there is no month {month}.", self.name));
                }
                let month_start =
                    year_start + (1..month).map(|m| i128::from(self.days_in_month(date.year, m))).sum::<i128>();
                let month_days = self.days_in_month(date.year, month);
                match date.day {
                    None => (month_start, month_start + i128::from(month_days)),
                    Some(day) => {
                        if day == 0 || day > month_days {
                            let name = &self.months[month as usize - 1].name;
                            let count = counted(i64::from(month_days), "day");
                            return Err(format!("{name} {} has {count}, so there is no day {day}.", date.year));
                        }
                        let day = month_start + i128::from(day) - 1;
                        (day, day + 1)
                    }
                }
            }
        };
        let per_day = i128::from(self.seconds_per_day().max(1));
        let (start, end) = match date.time {
            None => (start_day * per_day, end_day * per_day),
            Some((hour, minute, second)) => {
                let second = second.unwrap_or(0);
                if hour >= self.hours_per_day {
                    return Err(format!(
                        "A day has {} (00 to {:02}), so there is no hour {hour}.",
                        counted(i64::from(self.hours_per_day), "hour"),
                        self.hours_per_day.saturating_sub(1)
                    ));
                }
                if minute >= 60 || second >= 60 {
                    return Err("Minutes and seconds go from 00 to 59.".into());
                }
                let tick = start_day * per_day + i128::from(hour * 3600 + minute * 60 + second);
                (tick, tick)
            }
        };
        let tick = |t: i128| i64::try_from(t).map_err(|_| format!("{date} is too far from the year 1 to place."));
        Ok(Span { start: tick(start)?, end: tick(end)?, precision: date.precision() })
    }

    /// The date at a number of seconds from this calendar's own 1-01-01.
    pub fn local_date(&self, seconds: i64) -> DateTime {
        let per_day = self.seconds_per_day().max(1);
        let days = i128::from(seconds.div_euclid(per_day));
        let rest = seconds.rem_euclid(per_day);
        let year = self.year_of_day(days);
        let year64 = year as i64;
        let mut day_of_year = days - self.days_before_year(year);
        let mut month = 1;
        while (month as usize) < self.months.len() {
            let days = i128::from(self.days_in_month(year64, month));
            if day_of_year < days {
                break;
            }
            day_of_year -= days;
            month += 1;
        }
        DateTime {
            year: year64,
            month,
            day: day_of_year as u32 + 1,
            hour: (rest / 3600) as u32,
            minute: (rest % 3600 / 60) as u32,
            second: (rest % 60) as u32,
        }
    }

    /// The weekday's name at that many seconds from 1-01-01, if the
    /// calendar has weekdays.
    pub fn weekday(&self, seconds: i64) -> Option<&str> {
        if self.weekdays.is_empty() {
            return None;
        }
        let first = self.first_weekday.as_ref().and_then(|f| self.weekdays.iter().position(|w| w == f)).unwrap_or(0);
        let count = self.weekdays.len() as i64;
        let days = seconds.div_euclid(self.seconds_per_day().max(1));
        let index = (days.rem_euclid(count) + first as i64) % count;
        Some(&self.weekdays[index as usize])
    }

    /// The 1-based number of the month with this name.
    pub fn month_number(&self, name: &str) -> Option<u32> {
        self.months.iter().position(|m| m.name == name).map(|i| i as u32 + 1)
    }

    /// The days of a year that isn't a leap year.
    fn common_year_days(&self) -> i64 {
        self.months.iter().map(|m| i64::from(m.days)).sum()
    }

    /// The days a leap year adds (0 if the leap month doesn't exist).
    fn leap_days(&self) -> i64 {
        match &self.leap {
            Some(leap) if self.month_number(&leap.month).is_some() => i64::from(leap.extra_days),
            _ => 0,
        }
    }

    /// The number of leap years in `1..=x`, extended to every `x` by floor
    /// division, so that the leap years in `a..b` number
    /// `leap_years_through(b - 1) - leap_years_through(a - 1)`. Counted in
    /// closed form (inclusion–exclusion over the rule's divisors), so far
    /// years cost no more than near ones.
    fn leap_years_through(&self, x: i128) -> i128 {
        let Some(leap) = self.leap.as_ref().filter(|leap| leap.every > 0) else { return 0 };
        let every = i128::from(leap.every);
        let mut count = x.div_euclid(every);
        if let Some(except) = leap.except_every.filter(|&n| n > 0) {
            let both = lcm(every, i128::from(except));
            count -= x.div_euclid(both);
            if let Some(but) = leap.but_every.filter(|&n| n > 0) {
                count += x.div_euclid(lcm(both, i128::from(but)));
            }
        }
        count
    }

    /// Days from 1-01-01 to the start of a year (negative before year 1).
    fn days_before_year(&self, year: i128) -> i128 {
        (year - 1) * i128::from(self.common_year_days())
            + i128::from(self.leap_days()) * self.leap_years_through(year - 1)
    }

    /// The average length of a year in days, over the leap rule's cycle.
    fn average_year_days(&self) -> f64 {
        let mut leap_share = 0.0;
        if let Some(leap) = self.leap.as_ref().filter(|leap| leap.every > 0) {
            let every = i128::from(leap.every);
            leap_share = 1.0 / every as f64;
            if let Some(except) = leap.except_every.filter(|&n| n > 0) {
                let both = lcm(every, i128::from(except));
                leap_share -= 1.0 / both as f64;
                if let Some(but) = leap.but_every.filter(|&n| n > 0) {
                    leap_share += 1.0 / lcm(both, i128::from(but)) as f64;
                }
            }
        }
        (self.common_year_days() as f64 + self.leap_days() as f64 * leap_share).max(1.0)
    }

    /// The year that day number `day` (0 = 1-01-01) falls in: estimated
    /// from the average year, then corrected by a step or two.
    fn year_of_day(&self, day: i128) -> i128 {
        let mut year = (day as f64 / self.average_year_days()).floor() as i128 + 1;
        while self.days_before_year(year) > day {
            year -= 1;
        }
        while self.days_before_year(year + 1) <= day {
            year += 1;
        }
        year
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

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn lcm(a: i128, b: i128) -> i128 {
    a / gcd(a, b) * b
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
        let mut out = Self::default();
        let mut problems = Vec::new();
        for (id, mut calendar) in calendars {
            calendar.id = Some(id.clone());
            out.calendars.insert(id, calendar);
        }
        match default {
            Some(id) if out.calendars.contains_key(id) => out.default = id.clone(),
            Some(id) => problems.push((
                id.clone(),
                format!(
                    "The default calendar \"{id}\" (in longhand.toml) doesn't exist, so dates are in the \
                     Gregorian calendar. The calendars are: {}.",
                    out.list()
                ),
            )),
            None => {}
        }
        out.offsets = BTreeMap::from([(out.default.clone(), 0)]);
        out.place_by_default_epoch(&mut problems);
        let ids: Vec<Slug> = out.calendars.keys().cloned().collect();
        for id in &ids {
            out.place(id, &mut Vec::new(), &mut problems);
        }
        (out, problems)
    }

    /// The default calendar's `epoch` (where its 1-01-01 falls in another
    /// calendar) places that other calendar, if it has no epoch of its own:
    /// so a project in its own calendar can still say how it lines up with
    /// the Gregorian.
    fn place_by_default_epoch(&mut self, problems: &mut Vec<(Slug, String)>) {
        let default = self.default.clone();
        let Some(epoch) = self.calendars.get(&default).and_then(|c| c.epoch.clone()) else { return };
        let Some(other) = self.calendars.get(&epoch.calendar) else {
            problems.push((
                default,
                format!(
                    "Its epoch is in the calendar \"{}\", which doesn't exist (the calendars are: {}).",
                    epoch.calendar,
                    self.list()
                ),
            ));
            return;
        };
        if epoch.calendar == default || other.epoch.is_some() {
            return;
        }
        let span = Date::parse(&epoch.at).and_then(|date| other.local_span(&date));
        match span {
            Ok(span) => {
                self.offsets.insert(epoch.calendar.clone(), -span.start);
            }
            Err(e) => problems.push((default, format!("Its epoch \"{}\" isn't a date in {}: {e}", epoch.at, other.name))),
        }
    }

    /// Place a calendar on the tick line by its epoch, placing the calendar
    /// that refers to first. `stack` is the calendars being placed, to
    /// find a cycle.
    fn place(&mut self, id: &Slug, stack: &mut Vec<Slug>, problems: &mut Vec<(Slug, String)>) -> i64 {
        if let Some(&offset) = self.offsets.get(id) {
            return offset;
        }
        if let Some(pos) = stack.iter().position(|s| s == id) {
            let cycle = &stack[pos..];
            let path = cycle.iter().chain([id]).map(Slug::as_str).collect::<Vec<_>>().join(" → ");
            for calendar in cycle {
                self.offsets.insert(calendar.clone(), 0);
                problems.push((
                    calendar.clone(),
                    format!("Its epoch goes round in a circle ({path}), so it starts where the default calendar does."),
                ));
            }
            return 0;
        }
        let Some(epoch) = self.calendars.get(id).and_then(|c| c.epoch.clone()) else {
            self.offsets.insert(id.clone(), 0);
            return 0;
        };
        stack.push(id.clone());
        let placed = self.place_epoch(&epoch, stack, problems);
        stack.pop();
        if let Some(&offset) = self.offsets.get(id) {
            // Placed by the cycle it's in.
            return offset;
        }
        let offset = placed.unwrap_or_else(|e| {
            problems.push((id.clone(), format!("{e} So it starts where the default calendar does.")));
            0
        });
        self.offsets.insert(id.clone(), offset);
        offset
    }

    /// The tick an epoch names.
    fn place_epoch(
        &mut self,
        epoch: &EpochAnchor,
        stack: &mut Vec<Slug>,
        problems: &mut Vec<(Slug, String)>,
    ) -> Result<i64, String> {
        let Some(other) = self.calendars.get(&epoch.calendar) else {
            return Err(format!(
                "Its epoch is in the calendar \"{}\", which doesn't exist (the calendars are: {}).",
                epoch.calendar,
                self.list()
            ));
        };
        let date = Date::parse(&epoch.at).map_err(|e| format!("Its epoch: {e}"))?;
        let local = other.local_span(&date).map_err(|e| format!("Its epoch: {e}"))?;
        let base = self.place(&epoch.calendar, stack, problems);
        base.checked_add(local.start).ok_or_else(|| "Its epoch is too far away to place.".to_owned())
    }

    /// The calendars' ids, for messages.
    fn list(&self) -> String {
        self.calendars.keys().map(Slug::as_str).collect::<Vec<_>>().join(", ")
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

    /// A calendar (the default if `None`) and its offset; an error naming
    /// the calendars if there's no such calendar.
    pub(super) fn lookup(&self, calendar: Option<&Slug>) -> Result<(&Calendar, i64), String> {
        let id = calendar.unwrap_or(&self.default);
        let found = self
            .calendars
            .get(id)
            .ok_or_else(|| format!("There is no calendar \"{id}\" (the calendars are: {}).", self.list()))?;
        Ok((found, self.offset(id).unwrap_or(0)))
    }

    /// A calendar to show dates in: the one asked for, or the default.
    fn shown(&self, calendar: Option<&Slug>) -> Shown<'_> {
        let (calendar, offset) = self.lookup(calendar).unwrap_or_else(|_| (self.default_calendar(), 0));
        Shown { calendar, offset }
    }

    /// A date in a calendar (the default if `None`) as a span of ticks.
    pub fn span(&self, date: &str, calendar: Option<&Slug>) -> Result<Span, String> {
        let (found, offset) = self.lookup(calendar)?;
        let local = found.local_span(&Date::parse(date)?)?;
        let tick = |t: i64| t.checked_add(offset).ok_or_else(|| format!("{date} is too far away to place."));
        Ok(Span { start: tick(local.start)?, end: tick(local.end)?, precision: local.precision })
    }

    /// A tick as a date in a calendar (the default if `None`).
    pub fn date_at(&self, tick: i64, calendar: Option<&Slug>) -> DateTime {
        self.shown(calendar).date(tick)
    }

    /// A span as the writer reads it, in a calendar (the default if
    /// `None`), to its precision: "1182 AC", "Thaw 1182 AC",
    /// "14 Thaw 1182 AC", "14 Thaw 1182 AC, 18:00", a range as
    /// "3 – 5 Thaw 1182 AC" or "Thaw – Seedfall 1182 AC".
    ///
    /// A span is shown in the coarsest whole units it covers (no coarser
    /// than its precision), so a month written in another calendar shows
    /// as the days it covers in this one; a span that doesn't start and
    /// end at midnight shows its times of day.
    pub fn format(&self, span: &Span, calendar: Option<&Slug>) -> String {
        let shown = self.shown(calendar);
        if span.is_instant() || span.end < span.start {
            return shown.instant(span.start, span.precision == Precision::Second);
        }
        let units: &[Unit] = match span.precision {
            Precision::Month => &[Unit::Month, Unit::Day],
            Precision::Day => &[Unit::Day],
            _ => &[Unit::Year, Unit::Month, Unit::Day],
        };
        match units.iter().find(|&&unit| shown.starts(span.start, unit) && shown.starts(span.end, unit)) {
            Some(&unit) => shown.range(span.start, span.end, unit),
            None => shown.time_range(span.start, span.end, span.precision == Precision::Second),
        }
    }

    /// The length of a gap between two ticks, in words, for the timeline:
    /// "the same day", "3 hours later", "2 days later", "about 3 months
    /// later", "5 years earlier". Months and years are approximate (the
    /// default calendar's average lengths).
    pub fn gap(&self, from: i64, to: i64) -> String {
        let diff = i128::from(to) - i128::from(from);
        if diff == 0 {
            return "the same day".into();
        }
        let direction = if diff > 0 { "later" } else { "earlier" };
        let seconds = diff.unsigned_abs() as f64;
        if seconds < 60.0 {
            return format!("moments {direction}");
        }
        let calendar = self.default_calendar();
        let day = calendar.seconds_per_day().max(1) as f64;
        let year = calendar.average_year_days() * day;
        let month = year / calendar.months.len().max(1) as f64;
        let count = |n: f64, unit: &str| counted(n.max(1.0) as i64, unit);
        let words = if seconds < 3600.0 {
            count((seconds / 60.0).floor(), "minute")
        } else if seconds < day {
            count((seconds / 3600.0).floor(), "hour")
        } else if seconds < month {
            count((seconds / day).floor(), "day")
        } else if (seconds / month).round() < calendar.months.len() as f64 {
            format!("about {}", count((seconds / month).round(), "month"))
        } else {
            count((seconds / year).round(), "year")
        };
        format!("{words} {direction}")
    }
}

/// A unit a span can be shown in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Year,
    Month,
    Day,
}

/// A calendar placed on the tick line, for showing ticks in it.
struct Shown<'a> {
    calendar: &'a Calendar,
    offset: i64,
}

impl Shown<'_> {
    fn date(&self, tick: i64) -> DateTime {
        self.calendar.local_date(tick.saturating_sub(self.offset))
    }

    /// Whether a tick is the start of a year, month or day.
    fn starts(&self, tick: i64, unit: Unit) -> bool {
        let d = self.date(tick);
        let midnight = d.hour == 0 && d.minute == 0 && d.second == 0;
        match unit {
            Unit::Day => midnight,
            Unit::Month => midnight && d.day == 1,
            Unit::Year => midnight && d.day == 1 && d.month == 1,
        }
    }

    /// "1182 AC", or "1182" for a calendar without an epoch label.
    fn year(&self, year: i64) -> String {
        match self.calendar.epoch_label.as_str() {
            "" => year.to_string(),
            label => format!("{year} {label}"),
        }
    }

    fn month(&self, d: &DateTime) -> &str {
        self.calendar.months.get(d.month as usize - 1).map_or("", |m| m.name.as_str())
    }

    /// "14 Thaw 1182 AC".
    fn day(&self, d: &DateTime) -> String {
        format!("{} {} {}", d.day, self.month(d), self.year(d.year))
    }

    /// "18:00", or "18:00:30" with seconds.
    fn clock(d: &DateTime, seconds: bool) -> String {
        if seconds || d.second != 0 {
            format!("{:02}:{:02}:{:02}", d.hour, d.minute, d.second)
        } else {
            format!("{:02}:{:02}", d.hour, d.minute)
        }
    }

    /// "14 Thaw 1182 AC, 18:00".
    fn instant(&self, tick: i64, seconds: bool) -> String {
        let d = self.date(tick);
        format!("{}, {}", self.day(&d), Self::clock(&d, seconds))
    }

    /// `start..end` in whole units, the parts both ends share written once:
    /// "1181 – 1183 AC", "Harvest 1181 – Thaw 1182 AC", "3 – 5 Thaw 1182 AC".
    fn range(&self, start: i64, end: i64, unit: Unit) -> String {
        let (a, b) = (self.date(start), self.date(end - 1));
        let same_year = a.year == b.year;
        let same_month = same_year && a.month == b.month;
        match unit {
            Unit::Year if same_year => self.year(a.year),
            Unit::Year => format!("{} – {}", a.year, self.year(b.year)),
            Unit::Month if same_month => format!("{} {}", self.month(&a), self.year(a.year)),
            Unit::Month if same_year => format!("{} – {} {}", self.month(&a), self.month(&b), self.year(a.year)),
            Unit::Month => format!("{} {} – {} {}", self.month(&a), a.year, self.month(&b), self.year(b.year)),
            Unit::Day if same_month && a.day == b.day => self.day(&a),
            Unit::Day if same_month => format!("{} – {} {} {}", a.day, b.day, self.month(&a), self.year(a.year)),
            Unit::Day if same_year => {
                format!("{} {} – {} {} {}", a.day, self.month(&a), b.day, self.month(&b), self.year(a.year))
            }
            Unit::Day => format!("{} {} {} – {}", a.day, self.month(&a), a.year, self.day(&b)),
        }
    }

    /// From one time of day to another: "14 Thaw 1182 AC, 18:00 – 21:00",
    /// or with both days if they differ.
    fn time_range(&self, start: i64, end: i64, seconds: bool) -> String {
        let (a, b) = (self.date(start), self.date(end));
        let seconds = seconds || a.second != 0 || b.second != 0;
        let (from, to) = (Self::clock(&a, seconds), Self::clock(&b, seconds));
        if (a.year, a.month, a.day) == (b.year, b.month, b.day) {
            format!("{}, {from} – {to}", self.day(&a))
        } else {
            format!("{}, {from} – {}, {to}", self.day(&a), self.day(&b))
        }
    }
}

#[cfg(test)]
mod tests;
