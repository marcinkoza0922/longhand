//! Gregorian and Julian solar calendars: exact Rata Die (RD) conversions,
//! Easter computus, and curated historical/civil holidays.
//!
//! Rata Die `RD = 1` is proleptic Gregorian `0001-01-01` (Monday).
//! Proleptic Julian `0001-01-01` is `RD = -1` (Saturday).

use super::super::Calendar;
use super::super::holidays::{ResolvedHoliday, resolve_holiday};
use crate::num::LossyFrom;

pub const GREGORIAN_ORIGIN_RD: i64 = 1;
pub const JULIAN_ORIGIN_RD: i64 = -1;

pub const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

pub const MONTHS: [(&str, u32); 12] = [
    ("January", 31),
    ("February", 28),
    ("March", 31),
    ("April", 30),
    ("May", 31),
    ("June", 30),
    ("July", 31),
    ("August", 31),
    ("September", 30),
    ("October", 31),
    ("November", 30),
    ("December", 31),
];

pub fn gregorian_is_leap(year: i64) -> bool {
    year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0)
}

pub fn julian_is_leap(year: i64) -> bool {
    year.rem_euclid(4) == 0
}

pub fn days_in_month(is_leap: bool, month: u32) -> u32 {
    match month {
        2 if is_leap => 29,
        _ => usize::try_from(month.wrapping_sub(1)).ok().and_then(|i| MONTHS.get(i)).map_or(0, |(_, d)| *d),
    }
}

pub fn gregorian_to_rd(year: i64, month: u32, day: u32) -> i128 {
    let y = i128::from(year) - 1;
    let m = i128::from(month);
    let d = i128::from(day);
    let correction = if month <= 2 {
        0
    } else if gregorian_is_leap(year) {
        -1
    } else {
        -2
    };
    365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) + (367 * m - 362).div_euclid(12) + correction + d
}

pub fn rd_to_gregorian(rd: i128) -> (i64, u32, u32) {
    let d0 = rd - 1;
    let n400 = d0.div_euclid(146_097);
    let d1 = d0.rem_euclid(146_097);
    let n100 = d1.div_euclid(36_524);
    let d2 = d1.rem_euclid(36_524);
    let n4 = d2.div_euclid(1_461);
    let d3 = d2.rem_euclid(1_461);
    let n1 = d3.div_euclid(365);
    let mut year = 400 * n400 + 100 * n100 + 4 * n4 + n1;
    if n100 != 4 && n1 != 4 {
        year += 1;
    }
    let year64 = i64::lossy_from(year);
    let prior_days = rd - gregorian_to_rd(year64, 1, 1);
    let march1 = gregorian_to_rd(year64, 3, 1);
    let correction = if rd < march1 {
        0
    } else if gregorian_is_leap(year64) {
        1
    } else {
        2
    };
    let month = u32::lossy_from((12 * (prior_days + correction) + 373).div_euclid(367));
    let day = u32::lossy_from(rd - gregorian_to_rd(year64, month, 1) + 1);
    (year64, month, day)
}

pub fn julian_to_rd(year: i64, month: u32, day: u32) -> i128 {
    let y = i128::from(year) - 1;
    let m = i128::from(month);
    let d = i128::from(day);
    let correction = if month <= 2 {
        0
    } else if julian_is_leap(year) {
        -1
    } else {
        -2
    };
    i128::from(JULIAN_ORIGIN_RD) - 1 + 365 * y + y.div_euclid(4) + (367 * m - 362).div_euclid(12) + correction + d
}

pub fn rd_to_julian(rd: i128) -> (i64, u32, u32) {
    let approx = (4 * (rd - i128::from(JULIAN_ORIGIN_RD)) + 1_464).div_euclid(1_461);
    let mut year = i64::lossy_from(approx);
    while julian_to_rd(year, 1, 1) > rd {
        year -= 1;
    }
    while julian_to_rd(year + 1, 1, 1) <= rd {
        year += 1;
    }
    let prior_days = rd - julian_to_rd(year, 1, 1);
    let march1 = julian_to_rd(year, 3, 1);
    let correction = if rd < march1 {
        0
    } else if julian_is_leap(year) {
        1
    } else {
        2
    };
    let month = u32::lossy_from((12 * (prior_days + correction) + 373).div_euclid(367));
    let day = u32::lossy_from(rd - julian_to_rd(year, month, 1) + 1);
    (year, month, day)
}

/// Meeus/Jones/Butcher anonymous Gregorian Easter algorithm (valid for any year).
pub fn gregorian_easter(year: i64) -> (u32, u32) {
    let a = year.rem_euclid(19);
    let b = year.div_euclid(100);
    let c = year.rem_euclid(100);
    let d = b.div_euclid(4);
    let e = b.rem_euclid(4);
    let f = (b + 8).div_euclid(25);
    let g = (b - f + 1).div_euclid(3);
    let h = (19 * a + b - d - g + 15).rem_euclid(30);
    let i = c.div_euclid(4);
    let k = c.rem_euclid(4);
    let l = (32 + 2 * e + 2 * i - h - k).rem_euclid(7);
    let m = (a + 11 * h + 22 * l).div_euclid(451);
    let month = u32::lossy_from((h + l - 7 * m + 114).div_euclid(31));
    let day = u32::lossy_from((h + l - 7 * m + 114).rem_euclid(31) + 1);
    (month, day)
}

/// Meeus Julian Easter algorithm (valid for any year).
pub fn julian_easter(year: i64) -> (u32, u32) {
    let a = year.rem_euclid(4);
    let b = year.rem_euclid(7);
    let c = year.rem_euclid(19);
    let d = (19 * c + 15).rem_euclid(30);
    let e = (2 * a + 4 * b - d + 34).rem_euclid(7);
    let month = u32::lossy_from((d + e + 114).div_euclid(31));
    let day = u32::lossy_from((d + e + 114).rem_euclid(31) + 1);
    (month, day)
}

pub fn gregorian_holidays(calendar: &Calendar, year: i64) -> Vec<ResolvedHoliday> {
    let mut out = Vec::new();
    let fixed: [(&str, u32, u32, u32, &str); 10] = [
        ("New Year's Day", 1, 1, 1, "First day of the civil year."),
        ("Epiphany", 1, 6, 1, "Twelfth Day; end of the Christmas season."),
        ("Vernal Equinox", 3, 20, 1, "Astronomical start of spring in the northern hemisphere."),
        ("Summer Solstice", 6, 21, 1, "Longest day of the year in the northern hemisphere."),
        ("Autumnal Equinox", 9, 22, 1, "Astronomical start of autumn in the northern hemisphere."),
        ("All Saints' Day", 11, 1, 1, "Christian feast honoring all saints (All Hallows' Day)."),
        ("Winter Solstice", 12, 21, 1, "Shortest day of the year in the northern hemisphere."),
        ("Christmas Eve", 12, 24, 1, "Vigil before Christmas Day."),
        ("Christmas Day", 12, 25, 1, "Feast of the Nativity."),
        ("Twelve Days of Christmas", 12, 25, 12, "Traditional Christmastide festival through Epiphany Eve."),
    ];
    for (name, month, day, days, note) in fixed {
        if let Some(h) = resolve_holiday(calendar, name.into(), (year, month, day), days, note.into(), true, true) {
            out.push(h);
        }
    }
    let (em, ed) = gregorian_easter(year);
    let easter_rd = gregorian_to_rd(year, em, ed);
    let movable: [(&str, i128, &str); 4] = [
        ("Good Friday", -2, "Friday before Easter Sunday."),
        ("Easter Sunday", 0, "Christian feast of the Resurrection (Gregorian computus)."),
        ("Ascension Day", 39, "Forty days after Easter Sunday."),
        ("Pentecost", 49, "Whitsunday; fifty days after Easter."),
    ];
    for (name, offset, note) in movable {
        let (y, m, d) = rd_to_gregorian(easter_rd + offset);
        if y == year
            && let Some(h) = resolve_holiday(calendar, name.into(), (y, m, d), 1, note.into(), true, true)
        {
            out.push(h);
        }
    }
    out
}

pub fn julian_holidays(calendar: &Calendar, year: i64) -> Vec<ResolvedHoliday> {
    let mut out = Vec::new();
    let fixed: [(&str, u32, u32, u32, &str); 10] = [
        ("New Year / Circumcision", 1, 1, 1, "Kalends of January; start of the Julian civil year."),
        ("Epiphany", 1, 6, 1, "Twelfth Day; traditional winter feast."),
        ("Candlemas", 2, 2, 1, "Presentation of Jesus; traditional medieval quarter day."),
        ("Lady Day (Annunciation)", 3, 25, 1, "Quarter day; historical start of the legal year in medieval Europe."),
        ("Midsummer (St. John's Day)", 6, 24, 1, "Summer quarter day and solstice festival."),
        ("Lammas", 8, 1, 1, "First harvest festival of wheat in medieval Europe."),
        ("Michaelmas", 9, 29, 1, "Autumn quarter day; feast of St. Michael."),
        ("All Hallows' Day", 11, 1, 1, "Feast of All Saints."),
        ("Martinmas", 11, 11, 1, "Feast of St. Martin; end of autumn slaughtering and rents."),
        ("Christmas / Twelve Days", 12, 25, 12, "Nativity and the twelve days of Yuletide."),
    ];
    for (name, month, day, days, note) in fixed {
        if let Some(h) = resolve_holiday(calendar, name.into(), (year, month, day), days, note.into(), true, true) {
            out.push(h);
        }
    }
    let (em, ed) = julian_easter(year);
    let easter_rd = julian_to_rd(year, em, ed);
    for (name, offset, note) in [
        ("Good Friday", -2, "Friday before Julian Easter."),
        ("Easter Sunday (Pascha)", 0, "Julian / Eastern Orthodox computus."),
        ("Pentecost (Whitsunday)", 49, "Seventh Sunday after Easter."),
    ] {
        let (y, m, d) = rd_to_julian(easter_rd + offset);
        if y == year
            && let Some(h) = resolve_holiday(calendar, name.into(), (y, m, d), 1, note.into(), true, true)
        {
            out.push(h);
        }
    }
    out
}
