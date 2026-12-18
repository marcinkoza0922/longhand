//! Persian Solar Hijri (Jalali) calendar using the 2820-year arithmetic cycle
//! (Birashk / Dershowitz & Reingold).
//!
//! 1 Farvardin 1 SH = 19 March 622 CE (Julian) = 22 March 622 CE (proleptic Gregorian)
//! = Rata Die `226_896`.

use super::super::Calendar;
use super::super::holidays::{ResolvedHoliday, resolve_holiday};
use crate::num::LossyFrom;

pub const PERSIAN_ORIGIN_RD: i64 = 226_896;

pub const WEEKDAYS: [&str; 7] = [
    "Yekshanbeh (Sunday)",
    "Doshanbeh (Monday)",
    "Seshanbeh (Tuesday)",
    "Chaharshanbeh (Wednesday)",
    "Panjshanbeh (Thursday)",
    "Jomeh (Friday)",
    "Shanbeh (Saturday)",
];

pub const MONTHS: [(&str, u32); 12] = [
    ("Farvardin", 31),
    ("Ordibehesht", 31),
    ("Khordad", 31),
    ("Tir", 31),
    ("Mordad", 31),
    ("Shahrivar", 31),
    ("Mehr", 30),
    ("Aban", 30),
    ("Azar", 30),
    ("Dey", 30),
    ("Bahman", 30),
    ("Esfand", 29),
];

/// Map astronomical year (with year 0) to positive-epoch offset for the 2820-year cycle.
fn ep_year(year: i64) -> i128 {
    let y = i128::from(year);
    let base = y - if y > 0 { 474 } else { 473 };
    474 + base.rem_euclid(2_820)
}

pub fn is_leap(year: i64) -> bool {
    persian_to_rd(year + 1, 1, 1) - persian_to_rd(year, 1, 1) == 366
}

pub fn days_in_month(year: i64, month: u32) -> u32 {
    if month == 12 && is_leap(year) {
        return 30;
    }
    usize::try_from(month.wrapping_sub(1)).ok().and_then(|i| MONTHS.get(i)).map_or(0, |(_, d)| *d)
}

pub fn days_in_year(year: i64) -> i64 {
    if is_leap(year) { 366 } else { 365 }
}

pub fn persian_to_rd(year: i64, month: u32, day: u32) -> i128 {
    let y = i128::from(year);
    let epbase = y - if y > 0 { 474 } else { 473 };
    let epyear = ep_year(year);
    let m = i128::from(month);
    let prior_months = if month <= 7 { (m - 1) * 31 } else { (m - 1) * 30 + 6 };
    let cycle_leaps = (epyear * 682 - 110).div_euclid(2_816);
    i128::from(PERSIAN_ORIGIN_RD) - 1
        + i128::from(day)
        + prior_months
        + cycle_leaps
        + (epyear - 1) * 365
        + epbase.div_euclid(2_820) * 1_029_983
        + if y <= 0 { -365 } else { 0 }
}

pub fn rd_to_persian(rd: i128) -> (i64, u32, u32) {
    let approx = ((rd - i128::from(PERSIAN_ORIGIN_RD)) * 2_820).div_euclid(1_029_983) + 1;
    let mut year = i64::lossy_from(approx);
    while persian_to_rd(year, 1, 1) > rd {
        year -= 1;
    }
    while persian_to_rd(year + 1, 1, 1) <= rd {
        year += 1;
    }
    let yday = rd - persian_to_rd(year, 1, 1);
    let month = if yday < 186 {
        u32::lossy_from(yday.div_euclid(31) + 1)
    } else {
        u32::lossy_from((yday - 186).div_euclid(30) + 7)
    };
    let day = u32::lossy_from(rd - persian_to_rd(year, month, 1) + 1);
    (year, month, day)
}

pub fn holidays(calendar: &Calendar, year: i64) -> Vec<ResolvedHoliday> {
    let entries: [(&str, u32, u32, u32, &str); 5] = [
        ("Nowruz", 1, 1, 13, "Persian New Year at the vernal equinox; thirteen days of celebration."),
        ("Sizdah Be-dar", 1, 13, 1, "Nature Day; final day of the Nowruz festivities."),
        ("Tirgan", 4, 13, 1, "Midsummer water festival."),
        ("Mehregan", 7, 16, 1, "Autumn festival of friendship and harvest."),
        ("Yalda Night (Shab-e Yalda)", 9, 30, 1, "Winter solstice vigil on the longest night of the year."),
    ];
    entries
        .into_iter()
        .filter_map(|(name, month, day, days, note)| {
            resolve_holiday(calendar, name.into(), (year, month, day), days, note.into(), true, true)
        })
        .collect()
}
