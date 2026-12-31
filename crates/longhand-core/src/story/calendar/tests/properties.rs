//! Calendar boundaries and equivalent epoch chains.

use super::*;
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    // docs/spec/story.md#story-001
    #[test]
    fn month_end_round_trips(year in 1i64..=9999, month in 1u32..=12, back in 0u32..=2) {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let last = match month {
            2 => 28 + u32::from(leap),
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        let day = last - back;
        let calendars = gregorian();
        let tick = day_tick(&calendars, &format!("{year}-{month:02}-{day:02}"));
        let actual = calendars.default_calendar().local_date(tick);
        prop_assert_eq!((actual.year, actual.month, actual.day), (year, month, day));
        prop_assert_eq!((actual.hour, actual.minute, actual.second), (0, 0, 0));
        let next = calendars.default_calendar().local_date(tick + DAY);
        if back == 0 {
            prop_assert_eq!(next.day, 1);
        } else {
            prop_assert_eq!(next.day, day + 1);
        }
    }

    #[test]
    fn equivalent_epoch_chains(year in 1..=9000, delta in 1..=100, days in 1u32..=30) {
        let base = format!("{year}-01-01");
        let shifted = format!("{}-01-01", delta + 1);
        let (calendars, problems) = Calendars::new(None, BTreeMap::from([
            (slug("middle"), small(1, days, Some((&base, "gregorian")))),
            (slug("via"), small(1, days, Some((&shifted, "middle")))),
            (slug("direct"), small(1, days, Some((&base, "gregorian")))),
        ]));
        prop_assert!(problems.is_empty(), "{problems:?}");
        let via = calendars.span("1-01-01", Some(&slug("via"))).unwrap();
        let direct = calendars.span(&shifted, Some(&slug("direct"))).unwrap();
        prop_assert_eq!(via, direct);
        prop_assert_eq!(via.start, day_tick(&calendars, &base) + i64::from(delta) * i64::from(days) * DAY);
    }
}
