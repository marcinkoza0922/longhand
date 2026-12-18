//! Tests for real-world calendar systems (Gregorian, Julian, Chinese, Hebrew,
//! Islamic, Persian, French Republican), built-in & custom holidays/festivals,
//! date-to-date calendar syncing, and the same-day-length rule.

use std::collections::BTreeMap;

use super::*;
use crate::story::time::Date;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

fn preset(system: CalendarSystem) -> Calendar {
    Calendar::parse(&system.toml_template(system.default_name())).unwrap()
}

fn synced_all() -> Calendars {
    let map: BTreeMap<Slug, Calendar> = CalendarSystem::REAL_WORLD
        .into_iter()
        .filter(|s| *s != CalendarSystem::Gregorian)
        .map(|s| (slug(s.slug()), preset(s)))
        .collect();
    let (calendars, problems) = Calendars::new(None, map);
    assert_eq!(problems, [], "all real-world calendars should sync cleanly");
    calendars
}

fn conv(calendars: &Calendars, from: &str, date: &str, to: &str) -> (i64, u32, u32) {
    let d = Date::parse(date).unwrap();
    let dt = calendars.convert_date(&d, &slug(from), &slug(to)).unwrap();
    (dt.year, dt.month, dt.day)
}

#[test]
fn julian_syncs_with_gregorian() {
    let c = synced_all();
    assert!(c.are_synced(&slug("julian"), &slug("gregorian")));
    // Day Gregorian reform took effect: 5 Oct 1582 (Julian) == 15 Oct 1582 (Gregorian).
    assert_eq!(conv(&c, "julian", "1582-10-05", "gregorian"), (1582, 10, 15));
    assert_eq!(conv(&c, "gregorian", "1582-10-15", "julian"), (1582, 10, 5));
    // 1918 reform (13 days apart).
    assert_eq!(conv(&c, "julian", "1918-02-01", "gregorian"), (1918, 2, 14));
    assert_eq!(conv(&c, "gregorian", "2024-01-14", "julian"), (2024, 1, 1));
    // Round-trip across medieval and modern years.
    let cal = c.get(&slug("julian")).unwrap();
    for year in [1, 325, 1066, 1453, 1582, 1918, 2024] {
        let span = cal.local_span(&Date { year, month: Some(2), day: Some(28), time: None }).unwrap();
        let dt = cal.local_date(span.start);
        assert_eq!((dt.year, dt.month, dt.day), (year, 2, 28));
    }
}

#[test]
fn hebrew_syncs_with_gregorian_and_handles_leap_years() {
    let c = synced_all();
    assert!(c.are_synced(&slug("hebrew"), &slug("gregorian")));
    // 1 Tishrei 5785 (Rosh Hashanah) = 3 Oct 2024.
    assert_eq!(conv(&c, "hebrew", "5785-01-01", "gregorian"), (2024, 10, 3));
    assert_eq!(conv(&c, "gregorian", "2024-10-03", "hebrew"), (5785, 1, 1));
    // 1 Tishrei 5784 (leap year, 13 months) = 16 Sep 2023.
    assert_eq!(conv(&c, "hebrew", "5784-01-01", "gregorian"), (2023, 9, 16));
    let hebrew = c.get(&slug("hebrew")).unwrap();
    assert!(hebrew.is_leap(5784));
    assert_eq!(hebrew.month_count(5784), 13);
    assert_eq!(hebrew.month_name(5784, 6), "Adar I");
    assert_eq!(hebrew.month_name(5784, 7), "Adar II");
    assert_eq!(hebrew.month_name(5784, 8), "Nisan");
    // 15 Nisan 5784 (Passover, month 8 in leap year) = 23 Apr 2024.
    assert_eq!(conv(&c, "hebrew", "5784-08-15", "gregorian"), (2024, 4, 23));
    // 5785 is common (12 months): Adar is month 6, Nisan is month 7.
    assert!(!hebrew.is_leap(5785));
    assert_eq!(hebrew.month_count(5785), 12);
    assert_eq!(hebrew.month_name(5785, 6), "Adar");
    assert_eq!(hebrew.month_name(5785, 7), "Nisan");
}

#[test]
fn islamic_syncs_with_gregorian_and_julian() {
    let c = synced_all();
    // 1 Muharram 1 AH = 16 July 622 (Julian) = 19 July 622 (proleptic Gregorian).
    assert_eq!(conv(&c, "islamic", "1-01-01", "julian"), (622, 7, 16));
    assert_eq!(conv(&c, "islamic", "1-01-01", "gregorian"), (622, 7, 19));
    assert_eq!(conv(&c, "gregorian", "622-07-19", "islamic"), (1, 1, 1));
    // 1 Muharram 1446 AH = 8 July 2024 (Civil Friday-epoch tabular Islamic calendar, D&R).
    assert_eq!(conv(&c, "islamic", "1446-01-01", "gregorian"), (2024, 7, 8));
}

#[test]
fn chinese_syncs_with_gregorian_and_medieval_dates() {
    let c = synced_all();
    assert!(c.are_synced(&slug("chinese"), &slug("gregorian")));
    // Known Chinese New Year dates.
    assert_eq!(conv(&c, "chinese", "2024-01-01", "gregorian"), (2024, 2, 10));
    assert_eq!(conv(&c, "gregorian", "2024-02-10", "chinese"), (2024, 1, 1));
    assert_eq!(conv(&c, "chinese", "2025-01-01", "gregorian"), (2025, 1, 29));
    assert_eq!(conv(&c, "chinese", "2023-01-01", "gregorian"), (2023, 1, 22));
    assert_eq!(conv(&c, "chinese", "2020-01-01", "gregorian"), (2020, 1, 25));
    assert_eq!(conv(&c, "chinese", "2000-01-01", "gregorian"), (2000, 2, 5));

    let chinese = c.get(&slug("chinese")).unwrap();
    assert_eq!(chinese.year_subtitle(2024).as_deref(), Some("Jia-Chen · Wood Dragon"));
    assert!(chinese.is_leap(2025), "2025 has a leap 6th month");
    assert!(chinese.months_of_year(2025).iter().any(|(name, _)| name == "Leap 6th Month"));
    assert!(chinese.is_leap(2023), "2023 has a leap 2nd month");
    assert!(chinese.months_of_year(2023).iter().any(|(name, _)| name == "Leap 2nd Month"));

    // Medieval China (e.g. Song Dynasty 1000 CE): Chinese as default calendar still syncs with Gregorian & Julian.
    let (medieval, problems) = Calendars::new(
        Some(&slug("chinese")),
        BTreeMap::from([
            (slug("chinese"), preset(CalendarSystem::Chinese)),
            (slug("julian"), preset(CalendarSystem::Julian)),
        ]),
    );
    assert_eq!(problems, []);
    let greg = conv(&medieval, "chinese", "1000-08-15", "gregorian");
    assert_eq!(conv(&medieval, "gregorian", &format!("{}-{:02}-{:02}", greg.0, greg.1, greg.2), "chinese"), (1000, 8, 15));
    // Mid-Autumn Festival falls on 15th day of regular 8th month in year 1000!
    let span = medieval.span("1000-08-15", Some(&slug("chinese"))).unwrap();
    let holidays = medieval.holidays_at(span.start, Some(&slug("chinese")));
    assert!(holidays.iter().any(|h| h.name.contains("Mid-Autumn")), "{holidays:?}");
}

#[test]
fn persian_and_french_republican_sync_with_gregorian() {
    let c = synced_all();
    // 1 Farvardin 1403 SH = 20 March 2024; 1 Farvardin 1405 SH = 21 March 2026 (Birashk 2820-yr cycle).
    assert_eq!(conv(&c, "persian", "1403-01-01", "gregorian"), (2024, 3, 20));
    assert_eq!(conv(&c, "persian", "1404-01-01", "gregorian"), (2025, 3, 20));
    assert_eq!(conv(&c, "persian", "1405-01-01", "gregorian"), (2026, 3, 21));
    assert_eq!(conv(&c, "gregorian", "2024-03-20", "persian"), (1403, 1, 1));

    // 1 Vendémiaire Year 1 = 22 Sep 1792; 18 Brumaire Year 8 = 9 Nov 1799.
    assert_eq!(conv(&c, "french-republican", "1-01-01", "gregorian"), (1792, 9, 22));
    assert_eq!(conv(&c, "french-republican", "8-02-18", "gregorian"), (1799, 11, 9));
    assert_eq!(conv(&c, "gregorian", "1799-11-09", "french-republican"), (8, 2, 18));
    let span = c.span("8-02-18", Some(&slug("french-republican"))).unwrap();
    assert_eq!(c.weekday_at(span.start, Some(&slug("french-republican"))), Some("Octidi"));
}

#[test]
fn custom_holidays_support_multi_day_festivals_across_boundaries() {
    let text = r#"
name = "Harbour"
hours_per_day = 24

[[month]]
name = "Thaw"
days = 30

[[month]]
name = "Bloom"
days = 30

[[holiday]]
name = "Seven-Day Lantern Festival"
month = 1
day = 28
days = 7
note = "Harbour fires lit from late Thaw into Bloom."
"#;
    let cal = Calendar::parse(text).unwrap();
    let (c, problems) = Calendars::new(Some(&slug("harbour")), BTreeMap::from([(slug("harbour"), cal.clone())]));
    assert_eq!(problems, []);

    // Day 28 of Thaw through day 4 of Bloom are all covered (28, 29, 30, 1, 2, 3, 4 = 7 days).
    for d in ["1182-01-28", "1182-01-30", "1182-02-01", "1182-02-04"] {
        let span = c.span(d, None).unwrap();
        let hits = c.holidays_at(span.start, None);
        assert_eq!(hits.len(), 1, "{d}: {hits:?}");
        assert_eq!(hits[0].name, "Seven-Day Lantern Festival");
        assert_eq!(hits[0].date_label(&cal, false), "28 Thaw – 4 Bloom");
    }
    // Day 27 of Thaw and day 5 of Bloom are outside.
    for d in ["1182-01-27", "1182-02-05"] {
        let span = c.span(d, None).unwrap();
        assert!(c.holidays_at(span.start, None).is_empty(), "{d}");
    }
    // Round-trip serialization preserves holidays cleanly.
    let reparsed = Calendar::parse(&cal.to_toml_string()).unwrap();
    assert_eq!(reparsed.holidays, cal.holidays);
}

#[test]
fn syncing_maps_arbitrary_dates_and_enforces_same_day_length() {
    let imperial = Calendar::parse(
        "name = \"Imperial\"\nhours_per_day = 30\n[[month]]\nname = \"First\"\ndays = 20\n[[month]]\nname = \"Second\"\ndays = 20\n",
    )
    .unwrap();
    let elvish = Calendar::parse(
        "name = \"Elvish\"\nhours_per_day = 30\nepoch = { date = \"100-02-05\", at = \"500-01-10\", calendar = \"imperial\" }\n\
         [[month]]\nname = \"Leaf\"\ndays = 10\n[[month]]\nname = \"Star\"\ndays = 10\n",
    )
    .unwrap();
    let (c, problems) = Calendars::new(
        Some(&slug("imperial")),
        BTreeMap::from([(slug("imperial"), imperial.clone()), (slug("elvish"), elvish)]),
    );
    assert_eq!(problems, []);
    assert!(c.are_synced(&slug("imperial"), &slug("elvish")));
    assert!(!c.are_synced(&slug("imperial"), &slug("gregorian")), "30h cannot sync with 24h Gregorian");
    assert_eq!(conv(&c, "elvish", "100-02-05", "imperial"), (500, 1, 10));
    assert_eq!(conv(&c, "imperial", "500-01-10", "elvish"), (100, 2, 5));
    // One day later in both calendars.
    assert_eq!(conv(&c, "elvish", "100-02-06", "imperial"), (500, 1, 11));

    // Trying to sync a 28-hour calendar with a 30-hour calendar is rejected!
    let mismatched = Calendar::parse(
        "name = \"Mismatched\"\nhours_per_day = 28\nepoch = { date = \"1-01-01\", at = \"500-01-10\", calendar = \"imperial\" }\n\
         [[month]]\nname = \"Only\"\ndays = 10\n",
    )
    .unwrap();
    let (c2, problems2) = Calendars::new(
        Some(&slug("imperial")),
        BTreeMap::from([(slug("imperial"), imperial), (slug("mismatched"), mismatched)]),
    );
    assert_eq!(problems2.len(), 1);
    assert!(problems2[0].1.contains("same day length"), "{}", problems2[0].1);
    assert!(!c2.are_synced(&slug("imperial"), &slug("mismatched")));
}

#[test]
fn builtin_real_world_calendars_cannot_be_renamed() {
    for sys in CalendarSystem::REAL_WORLD {
        let valid = sys.toml_template(sys.default_name());
        assert!(Calendar::parse(&valid).is_ok(), "{sys:?} should parse with its default name");
        let renamed = sys.toml_template("My Custom Name");
        let err = Calendar::parse(&renamed).unwrap_err();
        assert!(err.contains("can't be renamed"), "{sys:?}: {err}");
    }
}
