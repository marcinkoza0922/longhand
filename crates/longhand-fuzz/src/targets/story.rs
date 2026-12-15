//! `story`: calendars, dates and offsets.

use std::collections::BTreeMap;

use longhand_core::Slug;
use longhand_core::story::calendar::{Calendar, Calendars};
use longhand_core::story::time::{Date, TimeSpec, parse_offset};

use crate::input::{Input, SEPARATOR};

/// Input: a calendar, a date and an offset, separated.
pub fn run(data: &[u8]) {
    let Some(text) = Input::new(data).text() else { return };
    let mut parts = text.split(SEPARATOR);
    let calendar = parts.next().unwrap_or_default();
    let date = parts.next().unwrap_or_default();
    let offset = parts.next().unwrap_or_default();

    let parsed = Date::parse(date).ok();
    if let Some(date) = &parsed {
        assert_eq!(Date::parse(&date.to_string()).as_ref(), Ok(date), "a date reads back as written");
    }
    let mut all = BTreeMap::new();
    if let Ok(calendar) = Calendar::parse(calendar) {
        parse_offset(offset, calendar.seconds_per_day()).ok();
        if let Some(date) = &parsed {
            there_and_back(&calendar, date);
        }
        all.insert(Slug::new("fuzzed").expect("a slug"), calendar);
    }
    let default = all.keys().next().cloned();
    let (calendars, _) = Calendars::new(default.as_ref(), all);
    let gregorian = Slug::new("gregorian").expect("a slug");
    let mut spec = TimeSpec::at(date);
    for calendar in [None, Some(&gregorian)] {
        spec.calendar = calendar.cloned();
        let Ok(span) = spec.resolve(&calendars, None) else { continue };
        assert!(span.start <= span.end, "{date} ends before it starts: {span:?}");
        for shown_in in [None, Some(&gregorian)] {
            calendars.format(&span, shown_in);
            calendars.date_at(span.start, shown_in);
        }
        calendars.gap(span.start, span.end);
        calendars.gap(span.end, 0);
    }
}

/// A date's first second is in the year, month and day it names.
fn there_and_back(calendar: &Calendar, date: &Date) {
    let Ok(span) = calendar.local_span(date) else { return };
    let back = calendar.local_date(span.start);
    let (hour, minute, second) = date.time.unwrap_or((0, 0, None));
    assert_eq!(
        (back.year, back.month, back.day, back.hour, back.minute, back.second),
        (date.year, date.month.unwrap_or(1), date.day.unwrap_or(1), hour, minute, second.unwrap_or(0)),
        "{date} starts at {}, which is another date",
        span.start,
    );
    calendar.weekday(span.start);
}
