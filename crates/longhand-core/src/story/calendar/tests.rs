//! Tests for calendars: parsing, checking and converting dates.

use std::collections::BTreeMap;

use super::*;
use crate::story::time::{Precision, Span};

const DAY: i64 = 86_400;

/// The sample project's calendar: 12 months, 365 days, a leap day in
/// Deepwinter every 4 years, its 1-01-01 on Gregorian 803-03-21.
const CALDER: &str = include_str!("../../../sample/codex/calendars/calder.toml");

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn gregorian() -> Calendars {
    Calendars::default()
}

fn calder() -> Calendar {
    Calendar::parse(CALDER).unwrap()
}

/// Calder as the default calendar (as in the sample project).
fn calder_default() -> Calendars {
    let (calendars, problems) = Calendars::new(Some(&slug("calder")), BTreeMap::from([(slug("calder"), calder())]));
    assert_eq!(problems, []);
    calendars
}

/// A small calendar: `months` months of `days` days, no leap years, with
/// an optional epoch.
fn small(months: u32, days: u32, epoch: Option<(&str, &str)>) -> Calendar {
    let mut text = String::from("name = \"Small\"\n");
    if let Some((at, calendar)) = epoch {
        text += &format!("epoch = {{ at = \"{at}\", calendar = \"{calendar}\" }}\n");
    }
    for m in 1..=months {
        text += &format!("[[month]]\nname = \"M{m}\"\ndays = {days}\n");
    }
    Calendar::parse(&text).unwrap()
}

fn day_tick(calendars: &Calendars, date: &str) -> i64 {
    calendars.span(date, None).unwrap().start
}

// ---- Gregorian ------------------------------------------------------------

#[test]
fn gregorian_against_real_dates() {
    let calendars = gregorian();
    let cal = calendars.default_calendar();
    assert_eq!(day_tick(&calendars, "1-01-01"), 0);
    assert_eq!(cal.weekday(0), Some("Monday"));
    let epoch = day_tick(&calendars, "1970-01-01");
    assert_eq!(epoch, 719_162 * DAY);
    assert_eq!(cal.weekday(epoch), Some("Thursday"));
    assert_eq!(cal.weekday(day_tick(&calendars, "2000-03-01")), Some("Wednesday"));
    assert_eq!(cal.weekday(day_tick(&calendars, "2026-12-14") + 23 * 3600), Some("Monday"));
    assert_eq!(day_tick(&calendars, "2000-01-01") - day_tick(&calendars, "1969-07-20"), 11_122 * DAY);
}

#[test]
fn gregorian_leap_years() {
    let cal = gregorian().default_calendar().clone();
    for (year, leap) in [(2000, true), (1900, false), (2024, true), (2023, false), (2100, false), (2400, true)] {
        assert_eq!(cal.is_leap(year), leap, "{year}");
        assert_eq!(cal.days_in_year(year), if leap { 366 } else { 365 });
    }
    assert_eq!(cal.days_in_month(2000, 2), 29);
    assert_eq!(cal.days_in_month(1900, 2), 28);
    assert_eq!(cal.days_in_month(1900, 1), 31);
    assert_eq!(cal.days_in_month(1900, 13), 0);
    let calendars = gregorian();
    assert!(calendars.span("2000-02-29", None).is_ok());
    assert_eq!(calendars.span("1900-02-29", None).unwrap_err(), "February 1900 has 28 days, so there is no day 29.");
}

#[test]
fn year_zero_and_negative_years() {
    let calendars = gregorian();
    let cal = calendars.default_calendar();
    // Year 0 (1 BC) and -4 are leap years; -100 isn't, -400 is.
    assert!(cal.is_leap(0) && cal.is_leap(-4) && !cal.is_leap(-100) && cal.is_leap(-400) && !cal.is_leap(-1));
    assert_eq!(calendars.span("0", None).unwrap(), Span { start: -366 * DAY, end: 0, precision: Precision::Year });
    assert_eq!(calendars.span("-1", None).unwrap().start, -(366 + 365) * DAY);
    assert_eq!(calendars.span("0-12-31", None).unwrap().end, 0);
    assert_eq!(cal.local_date(-1), DateTime { year: 0, month: 12, day: 31, hour: 23, minute: 59, second: 59 });
    assert_eq!(cal.weekday(-1), Some("Sunday"));
    // 400 Gregorian years are always 146097 days.
    let span = calendars.span("-400", None).unwrap().start - calendars.span("-800", None).unwrap().start;
    assert_eq!(span, 146_097 * DAY);
}

#[test]
fn dates_round_trip_through_ticks() {
    let calendars = gregorian();
    let cal = calendars.default_calendar();
    let mut tick = -1_000 * 366 * DAY;
    while tick < 3_000 * 366 * DAY {
        let d = cal.local_date(tick);
        let date = Date {
            year: d.year,
            month: Some(d.month),
            day: Some(d.day),
            time: Some((d.hour, d.minute, Some(d.second))),
        };
        assert_eq!(cal.local_span(&date).unwrap().start, tick, "{date}");
        tick += 7 * DAY + 3_607;
    }
}

#[test]
fn far_years_are_computed_in_closed_form() {
    let calendars = gregorian();
    let cal = calendars.default_calendar();
    for year in [1_000_000_000i64, -1_000_000_000, 290_000_000_000] {
        let span = cal.local_span(&Date { year, month: Some(3), day: Some(1), time: None }).unwrap();
        assert_eq!(cal.local_date(span.start), DateTime { year, month: 3, day: 1, hour: 0, minute: 0, second: 0 });
    }
    // Beyond what a tick can hold.
    assert!(calendars.span("999999999999999", None).unwrap_err().contains("too far"));
}

#[test]
fn local_span_checks_the_date_exists() {
    let calendars = gregorian();
    let errors = |date: &str| calendars.span(date, None).unwrap_err();
    assert_eq!(errors("2001-13"), "Gregorian has 12 months, so there is no month 13.");
    assert_eq!(errors("2001-04-31"), "April 2001 has 30 days, so there is no day 31.");
    assert_eq!(errors("2001-04-30T24:00"), "A day has 24 hours (00 to 23), so there is no hour 24.");
    let d = calendars.span("2001-04-30T23:59:59", None).unwrap();
    assert!(d.is_instant());
    assert_eq!(d.precision, Precision::Second);
    let march = calendars.span("2001-03", None).unwrap();
    assert_eq!((march.end - march.start) / DAY, 31);
    assert_eq!(march.precision, Precision::Month);
    let day = calendars.span("2001-03-14", None).unwrap();
    assert_eq!(day.end - day.start, DAY);
}

// ---- Parsing and validation -----------------------------------------------

#[test]
fn the_sample_calendar_parses() {
    let cal = calder();
    assert_eq!(cal.months.len(), 12);
    assert_eq!(cal.days_in_year(1182), 365);
    assert_eq!(cal.days_in_year(1184), 366);
    assert_eq!(cal.days_in_month(1184, 12), 36);
    assert_eq!(cal.month_number("Seedfall"), Some(2));
    assert!(GREGORIAN_TOML.parse::<toml::Table>().is_ok());
    assert!(Calendar::parse(GREGORIAN_TOML).is_ok());
}

#[test]
fn validate_explains_what_is_wrong() {
    let with = |extra: &str| Calendar::parse(&format!("{extra}\n[[month]]\nname = \"Thaw\"\ndays = 30\n")).unwrap_err();
    assert!(with("name = \"\"").contains("no name"));
    assert_eq!(with("name = \"C\"\nhours_per_day = 0"), "hours_per_day is 0; a day needs at least 1 hour.");
    assert_eq!(
        with("name = \"C\"\nweekdays = [\"A\", \"B\"]\nfirst_weekday = \"C\""),
        "first_weekday \"C\" isn't one of the weekdays (A, B)."
    );
    assert!(with("name = \"C\"\nfirst_weekday = \"C\"").contains("no weekdays"));
    assert!(with("name = \"C\"\nweekdays = [\"A\", \"A\"]").contains("Two weekdays are called \"A\""));
    assert_eq!(
        with("name = \"C\"\nepoch = { at = \"1182-x\", calendar = \"gregorian\" }"),
        "The epoch's date: \"1182-x\" isn't a date: the month should be a number of one or two digits. \
         Write a date as YEAR, YEAR-MM, YEAR-MM-DD, YEAR-MM-DDTHH:MM or YEAR-MM-DDTHH:MM:SS, such as 1182-03-14T18:00."
    );
    let leap = |rule: &str| with(&format!("name = \"C\"\n[leap]\n{rule}"));
    assert_eq!(leap("every = 4\nmonth = \"Frost\""), "The leap month \"Frost\" isn't one of the months (Thaw).");
    assert_eq!(leap("every = 0\nmonth = \"Thaw\""), "In [leap], every is 0; it needs to be 1 or more.");
    assert!(leap("every = 4\nbut_every = 400\nmonth = \"Thaw\"").contains("but_every needs except_every"));

    assert_eq!(
        Calendar::parse("name = \"C\"\nmonth = []").unwrap_err(),
        "The calendar has no months: add a [[month]] with a name and its number of days."
    );
    assert_eq!(
        Calendar::parse("name = \"C\"\n[[month]]\nname = \"A\"\ndays = 0").unwrap_err(),
        "The month \"A\" has 0 days; a month needs at least 1."
    );
    assert!(
        Calendar::parse("name = \"C\"\n[[month]]\nname = \"A\"\ndays = 3\n[[month]]\nname = \"A\"\ndays = 3")
            .unwrap_err()
            .contains("Two months are called \"A\"")
    );
    // Serde's own errors (a missing key) come through.
    assert!(Calendar::parse("[[month]]\nname = \"A\"\ndays = 3").unwrap_err().contains("name"));
}

#[test]
fn leap_rule_without_the_gregorian_shape() {
    // Every 3rd year, except every 5th, but every 2nd: lcm cases.
    let text = "name = \"Odd\"\n[[month]]\nname = \"A\"\ndays = 10\n[leap]\nevery = 3\nexcept_every = 5\nbut_every = 2\nmonth = \"A\"\nextra_days = 2\n";
    let cal = Calendar::parse(text).unwrap();
    let leap = |y: i64| y % 3 == 0 && !(y % 5 == 0 && y % 2 != 0);
    let mut start = 0i64;
    for year in 1..200 {
        assert_eq!(cal.is_leap(year), leap(year), "{year}");
        let span = cal.local_span(&Date { year, month: None, day: None, time: None }).unwrap();
        assert_eq!(span.start, start * DAY, "{year}");
        start += cal.days_in_year(year);
    }
    let mut end = 0i64;
    for year in (-200..=0).rev() {
        end -= cal.days_in_year(year);
        assert_eq!(cal.local_span(&Date { year, month: None, day: None, time: None }).unwrap().start, end * DAY);
    }
}

// ---- Weekdays -------------------------------------------------------------

#[test]
fn weekdays_start_from_first_weekday() {
    let cal = calder();
    let names: Vec<_> = (0..6).map(|d| cal.weekday(d * DAY).unwrap()).collect();
    assert_eq!(names, ["Tideday", "Midweek", "Marketday", "Restday", "Firstday", "Tideday"]);
    assert_eq!(cal.weekday(-DAY), Some("Firstday"));
    assert_eq!(small(1, 10, None).weekday(0), None);
}

// ---- Placing calendars on the tick line ----------------------------------

#[test]
fn an_epoch_places_a_calendar_in_another() {
    let (calendars, problems) = Calendars::new(None, BTreeMap::from([(slug("calder"), calder())]));
    assert_eq!(problems, []);
    assert_eq!(calendars.default_id().as_str(), GREGORIAN);
    assert_eq!(calendars.offset(&slug("calder")), Some(293_003 * DAY));
    let calder_start = calendars.span("1-01-01", Some(&slug("calder"))).unwrap();
    assert_eq!(calder_start, calendars.span("803-03-21", None).unwrap());
    assert_eq!(calendars.format(&calder_start, None), "21 March 803");
    assert_eq!(calendars.format(&calder_start, Some(&slug("calder"))), "1 Thaw 1 AC");
    let d = calendars.date_at(calder_start.start, Some(&slug("calder")));
    assert_eq!((d.year, d.month, d.day), (1, 1, 1));
    // The order of iteration: the default first.
    let ids: Vec<_> = calendars.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["gregorian", "calder"]);
}

#[test]
fn the_default_calendars_epoch_places_the_calendar_it_names() {
    // Calder is the default and says its 1-01-01 is 21 March 803: the
    // Gregorian is placed by it, the other way round.
    let calendars = calder_default();
    assert_eq!(calendars.offset(&slug("calder")), Some(0));
    assert_eq!(calendars.offset(&slug("gregorian")), Some(-293_003 * DAY));
    assert_eq!(calendars.span("1-01-01", None).unwrap().start, 0);
    let arrival = calendars.span("1182-01-14", None).unwrap();
    let (gregorian, _) = Calendars::new(None, BTreeMap::from([(slug("calder"), calder())]));
    let same_day = gregorian.span("1182-01-14", Some(&slug("calder"))).unwrap();
    assert_eq!(calendars.format(&arrival, Some(&slug("gregorian"))), gregorian.format(&same_day, None));
    // A calendar with an epoch of its own keeps it: the default's doesn't
    // override it.
    let other = small(10, 30, Some(("5", "gregorian")));
    let (calendars, problems) = Calendars::new(
        Some(&slug("small")),
        BTreeMap::from([(slug("small"), small(10, 30, Some(("1", "other")))), (slug("other"), other)]),
    );
    assert_eq!(problems, []);
    assert_eq!(calendars.offset(&slug("small")), Some(0));
}

#[test]
fn epochs_chain_through_other_calendars() {
    // a's 1-01-01 is b's 3-01-01; b's 1-01-01 is Gregorian 10-01-01.
    let calendars = BTreeMap::from([
        (slug("a"), small(1, 10, Some(("3-01-01", "b")))),
        (slug("b"), small(2, 5, Some(("10-01-01", "gregorian")))),
    ]);
    let (calendars, problems) = Calendars::new(None, calendars);
    assert_eq!(problems, []);
    let b = calendars.span("10-01-01", None).unwrap().start;
    assert_eq!(calendars.offset(&slug("b")), Some(b));
    assert_eq!(calendars.offset(&slug("a")), Some(b + 2 * 10 * DAY));
}

#[test]
fn an_epoch_cycle_is_a_problem() {
    let calendars = BTreeMap::from([
        (slug("a"), small(1, 10, Some(("3", "b")))),
        (slug("b"), small(1, 10, Some(("2", "a")))),
        (slug("c"), small(1, 10, Some(("2", "a")))),
        (slug("d"), small(1, 10, Some(("2", "d")))),
    ]);
    let (calendars, problems) = Calendars::new(None, calendars);
    let ids: Vec<_> = problems.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["a", "b", "d"]);
    assert!(problems[0].1.contains("(a → b → a)"), "{}", problems[0].1);
    assert!(problems[2].1.contains("(d → d)"));
    assert_eq!(calendars.offset(&slug("a")), Some(0));
    assert_eq!(calendars.offset(&slug("b")), Some(0));
    // c is placed through a, which starts at 0.
    assert_eq!(calendars.offset(&slug("c")), Some(10 * DAY));
}

#[test]
fn a_bad_epoch_is_a_problem() {
    let calendars = BTreeMap::from([
        (slug("a"), small(1, 10, Some(("3", "nowhere")))),
        (slug("b"), small(1, 10, Some(("3-02", "gregorian")))),
        (slug("c"), small(1, 10, Some(("3-14", "gregorian")))),
    ]);
    let (calendars, problems) = Calendars::new(None, calendars);
    assert_eq!(problems.len(), 2);
    assert_eq!(
        problems[0].1,
        "Its epoch is in the calendar \"nowhere\", which doesn't exist (the calendars are: a, b, c, gregorian). \
         So it starts where the default calendar does."
    );
    assert_eq!(problems[1].0.as_str(), "c");
    assert!(problems[1].1.contains("no month 14"));
    assert_eq!(calendars.offset(&slug("a")), Some(0));
    assert_eq!(calendars.offset(&slug("b")), Some(calendars.span("3-02", None).unwrap().start));
}

#[test]
fn a_missing_default_falls_back_to_gregorian() {
    let (calendars, problems) = Calendars::new(Some(&slug("calder")), BTreeMap::new());
    assert_eq!(calendars.default_id().as_str(), "gregorian");
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].0.as_str(), "calder");
    assert!(problems[0].1.contains("doesn't exist"));
}

#[test]
fn a_project_gregorian_replaces_the_built_in_one() {
    let (calendars, _) = Calendars::new(None, BTreeMap::from([(slug("gregorian"), small(1, 10, None))]));
    assert_eq!(calendars.default_calendar().name, "Small");
    assert_eq!(calendars.iter().count(), 1);
}

#[test]
fn span_names_an_unknown_calendar() {
    let calendars = calder_default();
    assert_eq!(
        calendars.span("1182", Some(&slug("julian"))).unwrap_err(),
        "There is no calendar \"julian\" (the calendars are: calder, gregorian)."
    );
}

// ---- Formatting -----------------------------------------------------------

/// A time in the sample's calendar, formatted in it.
fn shown(calendars: &Calendars, from: &str, to: Option<&str>) -> String {
    let span = match to {
        None => calendars.span(from, None).unwrap(),
        Some(to) => calendars.span(from, None).unwrap().hull(&calendars.span(to, None).unwrap()),
    };
    calendars.format(&span, None)
}

#[test]
fn format_each_precision() {
    let c = calder_default();
    assert_eq!(shown(&c, "1182", None), "1182 AC");
    assert_eq!(shown(&c, "1182-01", None), "Thaw 1182 AC");
    assert_eq!(shown(&c, "1182-02", None), "Seedfall 1182 AC");
    assert_eq!(shown(&c, "1182-01-14", None), "14 Thaw 1182 AC");
    assert_eq!(shown(&c, "1182-01-14T18:00", None), "14 Thaw 1182 AC, 18:00");
    assert_eq!(shown(&c, "1182-01-14T18:00:30", None), "14 Thaw 1182 AC, 18:00:30");
    assert_eq!(shown(&c, "1182-01-14T18:00:00", None), "14 Thaw 1182 AC, 18:00:00");
    assert_eq!(shown(&c, "0", None), "0 AC");
    assert_eq!(shown(&c, "-12-03", None), "Greenmonth -12 AC");
    let g = gregorian();
    assert_eq!(shown(&g, "1182", None), "1182");
    assert_eq!(shown(&g, "1182-03-14", None), "14 March 1182");
}

#[test]
fn format_ranges_collapse_shared_parts() {
    let c = calder_default();
    assert_eq!(shown(&c, "1182-01-03", Some("1182-01-05")), "3 – 5 Thaw 1182 AC");
    assert_eq!(shown(&c, "1182-01-28", Some("1182-02-02")), "28 Thaw – 2 Seedfall 1182 AC");
    assert_eq!(shown(&c, "1181-12-35", Some("1182-01-02")), "35 Deepwinter 1181 – 2 Thaw 1182 AC");
    assert_eq!(shown(&c, "1182-01", Some("1182-02")), "Thaw – Seedfall 1182 AC");
    assert_eq!(shown(&c, "1181-08", Some("1182-01")), "Harvest 1181 – Thaw 1182 AC");
    assert_eq!(shown(&c, "1181", Some("1183")), "1181 – 1183 AC");
    // A range covering a whole year is that year.
    assert_eq!(shown(&c, "1182-01", Some("1182-12")), "1182 AC");
    assert_eq!(shown(&c, "1182-01-14T18:00", Some("1182-01-14T21:00")), "14 Thaw 1182 AC, 18:00 – 21:00");
    assert_eq!(
        shown(&c, "1182-01-14T18:00", Some("1182-01-16T10:00")),
        "14 Thaw 1182 AC, 18:00 – 16 Thaw 1182 AC, 10:00"
    );
    // A day and a time: the day's start is shown as a time.
    assert_eq!(
        shown(&c, "1182-01-14", Some("1182-01-15T21:00:15")),
        "14 Thaw 1182 AC, 00:00:00 – 15 Thaw 1182 AC, 21:00:15"
    );
    // A time within the day: the day.
    assert_eq!(shown(&c, "1182-01-14", Some("1182-01-14T21:00")), "14 Thaw 1182 AC");
    // Hull of two identical instants is the instant.
    assert_eq!(shown(&c, "1182-01-14T18:00", Some("1182-01-14T18:00")), "14 Thaw 1182 AC, 18:00");
}

#[test]
fn format_in_another_calendar_shows_what_it_covers() {
    let (calendars, _) = Calendars::new(None, BTreeMap::from([(slug("calder"), calder())]));
    let calder = slug("calder");
    // Gregorian March 803 in the Calder Reckoning, whose year 0 is a leap year.
    let march = calendars.span("803-03", None).unwrap();
    assert_eq!(calendars.format(&march, Some(&calder)), "17 Deepwinter 0 – 11 Thaw 1 AC");
    // A Calder day is a Gregorian day.
    let day = calendars.span("1-01-11", Some(&calder)).unwrap();
    assert_eq!(calendars.format(&day, None), "31 March 803");
    // An unknown calendar shows in the default.
    assert_eq!(calendars.format(&day, Some(&slug("nowhere"))), "31 March 803");
}

#[test]
fn format_a_shifted_span() {
    let c = calder_default();
    let day = c.span("1182-01-14", None).unwrap();
    assert_eq!(c.format(&day.shifted(DAY), None), "15 Thaw 1182 AC");
    assert_eq!(c.format(&day.shifted(3 * 3600), None), "14 Thaw 1182 AC, 03:00 – 15 Thaw 1182 AC, 03:00");
}

// ---- Gaps -----------------------------------------------------------------

#[test]
fn gaps_in_words() {
    let c = gregorian();
    let gap = |seconds: i64| c.gap(1_000_000, 1_000_000 + seconds);
    assert_eq!(gap(0), "the same day");
    assert_eq!(gap(30), "moments later");
    assert_eq!(gap(-30), "moments earlier");
    assert_eq!(gap(60), "1 minute later");
    assert_eq!(gap(45 * 60), "45 minutes later");
    assert_eq!(gap(3600), "1 hour later");
    assert_eq!(gap(3 * 3600 + 1800), "3 hours later");
    assert_eq!(gap(DAY), "1 day later");
    assert_eq!(gap(2 * DAY + 3600), "2 days later");
    assert_eq!(gap(-2 * DAY), "2 days earlier");
    assert_eq!(gap(91 * DAY), "about 3 months later");
    assert_eq!(gap(35 * DAY), "about 1 month later");
    assert_eq!(gap(360 * DAY), "1 year later");
    assert_eq!(gap(-5 * 365 * DAY), "5 years earlier");
    assert_eq!(gap(25 * 366 * DAY), "25 years later");
}

mod properties;
