//! Tabular Islamic (Hijri) lunar calendar (30-year arithmetic cycle).
//!
//! 1 Muharram 1 AH = Friday, 16 July 622 CE (Julian) = 19 July 622 CE (proleptic Gregorian)
//! = Rata Die `227_015`.

use super::super::Calendar;
use super::super::holidays::{ResolvedHoliday, resolve_holiday};
use crate::num::LossyFrom;

pub const ISLAMIC_ORIGIN_RD: i64 = 227_015;

pub const WEEKDAYS: [&str; 7] = [
    "Al-Ahad (Sunday)",
    "Al-Ithnayn (Monday)",
    "Ath-Thulatha (Tuesday)",
    "Al-Arbi'a (Wednesday)",
    "Al-Khamis (Thursday)",
    "Al-Jumu'ah (Friday)",
    "As-Sabt (Saturday)",
];

pub const MONTHS: [(&str, u32); 12] = [
    ("Muharram", 30),
    ("Safar", 29),
    ("Rabi' al-Awwal", 30),
    ("Rabi' al-Thani", 29),
    ("Jumada al-Ula", 30),
    ("Jumada al-Thaniyah", 29),
    ("Rajab", 30),
    ("Sha'ban", 29),
    ("Ramadan", 30),
    ("Shawwal", 29),
    ("Dhu al-Qi'dah", 30),
    ("Dhu al-Hijjah", 29),
];

pub fn is_leap(year: i64) -> bool {
    (11 * i128::from(year) + 14).rem_euclid(30) < 11
}

pub fn days_in_month(year: i64, month: u32) -> u32 {
    if month == 12 && is_leap(year) {
        return 30;
    }
    usize::try_from(month.wrapping_sub(1)).ok().and_then(|i| MONTHS.get(i)).map_or(0, |(_, d)| *d)
}

pub fn days_in_year(year: i64) -> i64 {
    if is_leap(year) { 355 } else { 354 }
}

pub fn islamic_to_rd(year: i64, month: u32, day: u32) -> i128 {
    let y = i128::from(year);
    let m = i128::from(month);
    let d = i128::from(day);
    let prior_months = 29 * (m - 1) + m.div_euclid(2);
    let leap_days = (3 + 11 * y).div_euclid(30);
    i128::from(ISLAMIC_ORIGIN_RD) - 1 + 354 * (y - 1) + leap_days + prior_months + d
}

pub fn rd_to_islamic(rd: i128) -> (i64, u32, u32) {
    let year = i64::lossy_from((30 * (rd - i128::from(ISLAMIC_ORIGIN_RD)) + 10_646).div_euclid(10_631));
    let prior_days = rd - islamic_to_rd(year, 1, 1);
    let mut month = u32::lossy_from(((11 * prior_days + 330).div_euclid(325)).clamp(1, 12));
    while month < 12 && islamic_to_rd(year, month + 1, 1) <= rd {
        month += 1;
    }
    while month > 1 && islamic_to_rd(year, month, 1) > rd {
        month -= 1;
    }
    let day = u32::lossy_from(rd - islamic_to_rd(year, month, 1) + 1);
    (year, month, day)
}

pub fn holidays(calendar: &Calendar, year: i64) -> Vec<ResolvedHoliday> {
    let entries: [(&str, u32, u32, u32, &str); 8] = [
        ("Islamic New Year (Ra's as-Sanah)", 1, 1, 1, "First day of Muharram and the Hijri year."),
        ("Day of Ashura", 1, 10, 1, "Tenth of Muharram; day of fasting and remembrance."),
        ("Mawlid al-Nabi", 3, 12, 1, "Observance of the Prophet's birthday."),
        ("Isra and Mi'raj", 7, 27, 1, "The Night Journey and Ascension."),
        ("Ramadan", 9, 1, 30, "Month of fasting from dawn to sunset."),
        ("Laylat al-Qadr", 9, 27, 1, "Night of Decree, observed in the last ten nights of Ramadan."),
        ("Eid al-Fitr", 10, 1, 3, "Festival of Breaking the Fast at the end of Ramadan."),
        ("Eid al-Adha", 12, 10, 4, "Festival of the Sacrifice following the Day of Arafah."),
    ];
    entries
        .into_iter()
        .filter_map(|(name, month, day, days, note)| {
            resolve_holiday(calendar, name.into(), (year, month, day), days, note.into(), true, true)
        })
        .collect()
}
