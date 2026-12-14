//! Tests for story times: parsing and resolving.
use super::*;
use crate::story::calendar::Calendar;

const DAY: i64 = 86_400;
const SHAPES: &str = "Write a date as YEAR, YEAR-MM, YEAR-MM-DD, YEAR-MM-DDTHH:MM or YEAR-MM-DDTHH:MM:SS, \
                      such as 1182-03-14T18:00.";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn spec(toml: &str) -> TimeSpec {
    toml::from_str(toml).unwrap()
}

/// Gregorian, plus `short` (one month of 10 days of 20 hours, starting at
/// tick 0).
fn calendars() -> Calendars {
    let short =
        Calendar::parse("name = \"Short\"\nhours_per_day = 20\n[[month]]\nname = \"Only\"\ndays = 10\n").unwrap();
    Calendars::new(None, BTreeMap::from([(slug("short"), short)])).0
}

fn date(year: i64, month: Option<u32>, day: Option<u32>, time: Option<(u32, u32, Option<u32>)>) -> Date {
    Date { year, month, day, time }
}

// ---- Dates ----------------------------------------------------------------

#[test]
fn dates_parse_in_every_shape() {
    assert_eq!(Date::parse("1182").unwrap(), date(1182, None, None, None));
    assert_eq!(Date::parse("0").unwrap(), date(0, None, None, None));
    assert_eq!(Date::parse("-44").unwrap(), date(-44, None, None, None));
    assert_eq!(Date::parse("-44-03-15").unwrap(), date(-44, Some(3), Some(15), None));
    assert_eq!(Date::parse("1182-03").unwrap(), date(1182, Some(3), None, None));
    assert_eq!(Date::parse("1182-3-4").unwrap(), date(1182, Some(3), Some(4), None));
    assert_eq!(Date::parse(" 1182-03-14T18:00 ").unwrap(), date(1182, Some(3), Some(14), Some((18, 0, None))));
    assert_eq!(Date::parse("1182-03-14T18:00:30").unwrap(), date(1182, Some(3), Some(14), Some((18, 0, Some(30)))));
    // Month 13 and hour 30 are up to the calendar.
    assert_eq!(Date::parse("1182-13-40T30:00").unwrap(), date(1182, Some(13), Some(40), Some((30, 0, None))));
}

#[test]
fn dates_display_as_they_parse() {
    for text in ["1182", "-44", "0", "1182-03", "1182-03-14", "1182-03-14T18:00", "1182-03-14T18:00:30"] {
        assert_eq!(Date::parse(text).unwrap().to_string(), text);
    }
    assert_eq!(Date::parse("1182-3-4T6:05").unwrap().to_string(), "1182-03-04T06:05");
}

#[test]
fn dates_have_the_precision_of_their_unit() {
    let precision = |text: &str| Date::parse(text).unwrap().precision();
    assert_eq!(precision("1182"), Precision::Year);
    assert_eq!(precision("1182-03"), Precision::Month);
    assert_eq!(precision("1182-03-14"), Precision::Day);
    assert_eq!(precision("1182-03-14T18:00"), Precision::Minute);
    assert_eq!(precision("1182-03-14T18:00:00"), Precision::Second);
}

#[test]
fn bad_dates_say_what_is_wrong() {
    let error = |text: &str| Date::parse(text).unwrap_err();
    let wrong = |text: &str, what: &str| format!("\"{text}\" isn't a date: {what}. {SHAPES}");
    assert_eq!(error(""), format!("The date is empty. {SHAPES}"));
    assert_eq!(error("spring"), wrong("spring", "it doesn't start with a year"));
    assert_eq!(error("--5"), wrong("--5", "it doesn't start with a year"));
    assert_eq!(error("1182-x"), wrong("1182-x", "the month should be a number of one or two digits"));
    assert_eq!(error("1182-003"), wrong("1182-003", "the month should be a number of one or two digits"));
    assert_eq!(error("1182-00"), wrong("1182-00", "months count from 1, so there is no month 0"));
    assert_eq!(error("1182-03-0"), wrong("1182-03-0", "days count from 1, so there is no day 0"));
    assert_eq!(error("1182-03-14-2"), wrong("1182-03-14-2", "it has too many parts"));
    assert_eq!(error("1182-03T18:00"), wrong("1182-03T18:00", "a time of day needs a day before it"));
    assert_eq!(error("1182-03-14T18"), wrong("1182-03-14T18", "the time of day should be HH:MM or HH:MM:SS"));
    assert_eq!(error("1182-03-14T18:60"), wrong("1182-03-14T18:60", "minutes and seconds go from 00 to 59"));
    assert_eq!(error("1182-03-14T18:00:60"), wrong("1182-03-14T18:00:60", "minutes and seconds go from 00 to 59"));
    assert_eq!(error("1182-03-14 18:00"), wrong("1182-03-14 18:00", "the day should be a number of one or two digits"));
    assert_eq!(error("99999999999999999999"), wrong("99999999999999999999", "the year is too large"));
}

// ---- Offsets --------------------------------------------------------------

#[test]
fn offsets_parse() {
    assert_eq!(parse_offset("1w", DAY), Ok(7 * DAY));
    assert_eq!(parse_offset("2d", DAY), Ok(2 * DAY));
    assert_eq!(parse_offset("1d 6h", DAY), Ok(DAY + 6 * 3600));
    assert_eq!(parse_offset("1d6h30m", DAY), Ok(DAY + 6 * 3600 + 1800));
    assert_eq!(parse_offset("90m", DAY), Ok(5400));
    assert_eq!(parse_offset("30s", DAY), Ok(30));
    assert_eq!(parse_offset("0d", DAY), Ok(0));
    assert_eq!(parse_offset(" 2d ", DAY), Ok(2 * DAY));
    // A day is the calendar's.
    assert_eq!(parse_offset("1w 1d", 20 * 3600), Ok(8 * 20 * 3600));
}

#[test]
fn garbage_offsets_are_refused() {
    for text in ["", " ", "d", "2", "2x", "-2d", "2 d", "1.5d", "2D", "two days", "2d,3h"] {
        let error = parse_offset(text, DAY).unwrap_err();
        assert!(error.contains("isn't an offset") && error.contains("such as 2d or 1d 6h"), "{text}: {error}");
    }
    assert!(parse_offset("99999999999999999999d", DAY).unwrap_err().contains("too large"));
    assert!(parse_offset("999999999999999w", DAY).unwrap_err().contains("too large"));
}

// ---- Checking a time ------------------------------------------------------

#[test]
fn check_accepts_each_way_of_giving_a_time() {
    for toml in [
        "at = \"1182-03-14\"",
        "at = 1182",
        "from = \"1182-03\"\nto = \"1182-05\"\nlabel = \"spring\"",
        "after = { event = \"the-wedding\", offset = \"2d\" }",
        "before = { scene = \"the-letter\" }",
        "at = \"1182\"\ncalendar = \"nowhere\"",
    ] {
        assert_eq!(spec(toml).check(), Ok(()), "{toml}");
    }
}

#[test]
fn check_refuses_bad_shapes() {
    let error = |toml: &str| spec(toml).check().unwrap_err();
    assert!(error("label = \"spring\"").starts_with("A time needs one of at, from and to, after or before"));
    assert_eq!(
        error("at = \"1182\"\nfrom = \"1182\"\nto = \"1183\""),
        "A time takes only one of at, from and to, after and before."
    );
    assert_eq!(
        error("at = \"1182\"\nafter = { event = \"e\" }"),
        "A time takes only one of at, from and to, after and before."
    );
    assert!(error("from = \"1182\"").starts_with("from needs a to"));
    assert!(error("to = \"1182\"").starts_with("to needs a from"));
    assert!(error("at = \"x\"").starts_with("at: \"x\" isn't a date"));
    assert!(error("from = \"1182\"\nto = \"1182-0\"").starts_with("to: \"1182-0\" isn't a date"));
    assert_eq!(
        error("after = { event = \"e\", scene = \"s\" }"),
        "after names both an event and a scene; a time is relative to one of them."
    );
    assert!(error("before = { offset = \"2d\" }").starts_with("before needs the event or scene it's relative to"));
    assert!(error("after = { event = \"e\", offset = \"soon\" }").starts_with("after: \"soon\" isn't an offset"));
}

#[test]
fn unknown_keys_survive() {
    let spec = spec("at = \"1182\"\nmood = \"grim\"");
    assert_eq!(spec.extra["mood"], "grim");
    assert!(toml::to_string(&spec).unwrap().contains("mood = \"grim\""));
}

// ---- Resolving ------------------------------------------------------------

#[test]
fn at_resolves_to_its_unit() {
    let calendars = calendars();
    let span = spec("at = \"1970-01-01\"").resolve(&calendars, None).unwrap();
    assert_eq!(span, Span { start: 719_162 * DAY, end: 719_163 * DAY, precision: Precision::Day });
    let instant = spec("at = \"1970-01-01T06:30\"").resolve(&calendars, None).unwrap();
    assert_eq!(instant, Span::instant(719_162 * DAY + 6 * 3600 + 1800, Precision::Minute));
    let year = spec("at = 1970").resolve(&calendars, None).unwrap();
    assert_eq!(year.precision, Precision::Year);
    // The label is only shown.
    let labelled = spec("at = \"1970-01-01\"\nlabel = \"new year's day\"").resolve(&calendars, None).unwrap();
    assert_eq!(labelled, span);
}

#[test]
fn at_in_another_calendar() {
    let calendars = calendars();
    let span = spec("at = \"1-01-02\"\ncalendar = \"short\"").resolve(&calendars, None).unwrap();
    assert_eq!(span, Span { start: 20 * 3600, end: 40 * 3600, precision: Precision::Day });
    assert_eq!(
        spec("at = \"1\"\ncalendar = \"nowhere\"").resolve(&calendars, None).unwrap_err(),
        "There is no calendar \"nowhere\" (the calendars are: gregorian, short)."
    );
    assert_eq!(
        spec("at = \"1-02\"\ncalendar = \"short\"").resolve(&calendars, None).unwrap_err(),
        "Short has 1 month, so there is no month 2."
    );
}

#[test]
fn from_to_runs_from_the_start_of_one_to_the_end_of_the_other() {
    let calendars = calendars();
    let spring = spec("from = \"1182-03\"\nto = \"1182-05\"").resolve(&calendars, None).unwrap();
    assert_eq!(spring.start, calendars.span("1182-03-01", None).unwrap().start);
    assert_eq!(spring.end, calendars.span("1182-06-01", None).unwrap().start);
    assert_eq!(spring.precision, Precision::Range);
    // Overlapping is fine; so is a range of instants.
    let overlap = spec("from = \"1182\"\nto = \"1182-03\"").resolve(&calendars, None).unwrap();
    assert_eq!(overlap.end, spring.start + 31 * DAY);
    let evening = spec("from = \"1182-03-14T18:00\"\nto = \"1182-03-14T21:00\"").resolve(&calendars, None).unwrap();
    assert_eq!(evening.end - evening.start, 3 * 3600);
    assert_eq!(
        spec("from = \"1182-05\"\nto = \"1182-03\"").resolve(&calendars, None).unwrap_err(),
        "It ends (1182-03) before it starts (1182-05)."
    );
}

#[test]
fn relative_times_shift_the_referenced_span() {
    let calendars = calendars();
    let wedding = calendars.span("1181-09-01", None).unwrap();
    let after =
        spec("after = { event = \"the-wedding\", offset = \"2d\" }").resolve(&calendars, Some(&wedding)).unwrap();
    assert_eq!(after, calendars.span("1181-09-03", None).unwrap());
    let before =
        spec("before = { event = \"the-wedding\", offset = \"1w\" }").resolve(&calendars, Some(&wedding)).unwrap();
    assert_eq!(before, calendars.span("1181-08-25", None).unwrap());
    let same = spec("after = { scene = \"s\" }").resolve(&calendars, Some(&wedding)).unwrap();
    assert_eq!(same, wedding);
    // A range stays a range of the same length.
    let range = Span { start: 0, end: 10 * DAY, precision: Precision::Range };
    let moved = spec("after = { scene = \"s\", offset = \"1d 6h\" }").resolve(&calendars, Some(&range)).unwrap();
    assert_eq!(moved, Span { start: DAY + 6 * 3600, end: 11 * DAY + 6 * 3600, precision: Precision::Range });
    // A day is the spec's calendar's.
    let short =
        spec("after = { event = \"e\", offset = \"1d\" }\ncalendar = \"short\"").resolve(&calendars, Some(&range));
    assert_eq!(short.unwrap().start, 20 * 3600);
}

#[test]
fn a_relative_time_needs_its_reference() {
    let calendars = calendars();
    assert_eq!(
        spec("after = { event = \"the-wedding\" }").resolve(&calendars, None).unwrap_err(),
        "It's relative to the event \"the-wedding\", which has no time."
    );
    assert_eq!(
        spec("before = { scene = \"s\", offset = \"1d\" }\ncalendar = \"nowhere\"")
            .resolve(&calendars, Some(&Span::instant(0, Precision::Minute)))
            .unwrap_err(),
        "There is no calendar \"nowhere\" (the calendars are: gregorian, short)."
    );
}

#[test]
fn reference_names_the_event_or_scene() {
    assert_eq!(spec("after = { event = \"e\" }").reference(), Some(TimeRef::Event(slug("e"))));
    assert_eq!(spec("before = { scene = \"s\" }").reference(), Some(TimeRef::Scene(slug("s"))));
    assert_eq!(spec("at = 1").reference(), None);
    assert_eq!(TimeRef::Scene(slug("s")).to_string(), "the scene \"s\"");
}

#[test]
fn times_read_from_yaml_too() {
    let spec: TimeSpec = serde_saphyr::from_str("after: { event: the-audience-held, offset: 1d }").unwrap();
    assert_eq!(spec.reference(), Some(TimeRef::Event(slug("the-audience-held"))));
    let spec: TimeSpec = serde_saphyr::from_str("at: 1182").unwrap();
    assert_eq!(spec.at.unwrap().as_str(), "1182");
}
