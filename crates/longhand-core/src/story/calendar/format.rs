//! Showing ticks and spans as the writer reads them, in a calendar's own
//! years, months and days ("3 – 5 Thaw 1182 AC"), and gaps between events
//! ("2 days").

use std::borrow::Cow;

use super::{Calendar, Calendars, DateTime, counted};
use crate::Slug;
use crate::num::LossyFrom;
use crate::story::time::{Precision, Span};

impl Calendars {
    /// A calendar to show dates in: the one asked for, or the default.
    fn shown(&self, calendar: Option<&Slug>) -> Shown<'_> {
        let (calendar, offset) = self.lookup(calendar).unwrap_or_else(|_| (self.default_calendar(), 0));
        Shown { calendar, offset }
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
            Precision::Year | Precision::Minute | Precision::Second | Precision::Range => {
                &[Unit::Year, Unit::Month, Unit::Day]
            }
        };
        match units.iter().find(|&&unit| shown.starts(span.start, unit) && shown.starts(span.end, unit)) {
            Some(&unit) => shown.range(span.start, span.end, unit),
            None => shown.time_range(span.start, span.end, span.precision == Precision::Second),
        }
    }

    /// Format a date (as a whole day) in `calendar`, e.g. `"14 Thaw 1182 AC"`.
    pub fn format_day(&self, tick: i64, calendar: Option<&Slug>) -> String {
        let shown = self.shown(calendar);
        shown.day(&shown.date(tick))
    }

    /// Format only month and day in `calendar`, either `"April 10"` (`month_first`)
    /// or `"10 April"`.
    pub fn format_month_day(&self, tick: i64, calendar: Option<&Slug>, month_first: bool) -> String {
        let shown = self.shown(calendar);
        let d = shown.date(tick);
        let month = shown.month(&d);
        if month_first { format!("{month} {}", d.day) } else { format!("{} {month}", d.day) }
    }

    /// The weekday name at `tick` in `calendar` (or the default).
    pub fn weekday_at(&self, tick: i64, calendar: Option<&Slug>) -> Option<&str> {
        let shown = self.shown(calendar);
        shown.calendar.weekday(tick.saturating_sub(shown.offset))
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
        let seconds = f64::lossy_from(diff.unsigned_abs());
        if seconds < 60.0 {
            return format!("moments {direction}");
        }
        let calendar = self.default_calendar();
        let day = f64::lossy_from(calendar.seconds_per_day().max(1));
        let year = calendar.average_year_days() * day;
        let months = usize::try_from(calendar.max_months()).unwrap_or(12).max(1);
        let month = year / f64::lossy_from(months);
        let count = |n: f64, unit: &str| counted(i64::lossy_from(n.max(1.0)), unit);
        let words = if seconds < 3600.0 {
            count((seconds / 60.0).floor(), "minute")
        } else if seconds < day {
            count((seconds / 3600.0).floor(), "hour")
        } else if seconds < month {
            count((seconds / day).floor(), "day")
        } else if (seconds / month).round() < f64::lossy_from(months) {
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
        self.calendar.format_year(year)
    }

    fn month(&self, d: &DateTime) -> Cow<'_, str> {
        self.calendar.month_name(d.year, d.month)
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
