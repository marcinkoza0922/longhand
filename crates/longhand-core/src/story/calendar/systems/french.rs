//! French Republican (Revolutionary) calendar (1792).
//!
//! 12 months of 30 days (three 10-day *décades* each) followed by 5 or 6
//! complementary days (*Sansculottides*, modeled as month 13).
//! 1 Vendémiaire Year 1 = 22 September 1792 CE (Gregorian) = Rata Die `654_415`.

use super::super::Calendar;
use super::super::holidays::{ResolvedHoliday, resolve_holiday};
use crate::num::LossyFrom;

pub const FRENCH_ORIGIN_RD: i64 = 654_415;

pub const DECADE_DAYS: [&str; 10] = [
    "Primidi",
    "Duodi",
    "Tridi",
    "Quartidi",
    "Quintidi",
    "Sextidi",
    "Septidi",
    "Octidi",
    "Nonidi",
    "Décadi",
];

pub const MONTHS: [(&str, u32); 13] = [
    ("Vendémiaire", 30),
    ("Brumaire", 30),
    ("Frimaire", 30),
    ("Nivôse", 30),
    ("Pluviôse", 30),
    ("Ventôse", 30),
    ("Germinal", 30),
    ("Floréal", 30),
    ("Prairial", 30),
    ("Messidor", 30),
    ("Thermidor", 30),
    ("Fructidor", 30),
    ("Sansculottides", 5),
];

/// Historical/Romme leap rule (years 3, 7, 11, 15, 20, 24, ...; matches the
/// observed sextile years 3, 7, 11 of the Republic and Romme's 4/100/400 rule
/// thereafter).
pub fn is_leap(year: i64) -> bool {
    let shifted = year + 1;
    shifted.rem_euclid(4) == 0 && (shifted.rem_euclid(100) != 0 || shifted.rem_euclid(400) == 0)
}

pub fn days_in_month(year: i64, month: u32) -> u32 {
    if month == 13 {
        return if is_leap(year) { 6 } else { 5 };
    }
    usize::try_from(month.wrapping_sub(1)).ok().and_then(|i| MONTHS.get(i)).map_or(0, |(_, d)| *d)
}

pub fn days_in_year(year: i64) -> i64 {
    if is_leap(year) { 366 } else { 365 }
}

/// Count leap years in `1..=x` (extended to all integers by floor division).
fn leaps_through(x: i128) -> i128 {
    // Leap iff (y + 1) % 4 == 0 && ((y + 1) % 100 != 0 || (y + 1) % 400 == 0).
    // Note for y = 1: y+1 = 2 (not leap). For y = 3: y+1 = 4 (leap).
    let count = |n: i128| n.div_euclid(4) - n.div_euclid(100) + n.div_euclid(400);
    count(x + 1) - count(1)
}

pub fn french_to_rd(year: i64, month: u32, day: u32) -> i128 {
    let y = i128::from(year);
    let prior_days = (y - 1) * 365 + leaps_through(y - 1);
    i128::from(FRENCH_ORIGIN_RD) + prior_days + i128::from(month - 1) * 30 + i128::from(day) - 1
}

pub fn rd_to_french(rd: i128) -> (i64, u32, u32) {
    let approx = ((rd - i128::from(FRENCH_ORIGIN_RD)) * 400).div_euclid(146_097) + 1;
    let mut year = i64::lossy_from(approx);
    while french_to_rd(year, 1, 1) > rd {
        year -= 1;
    }
    while french_to_rd(year + 1, 1, 1) <= rd {
        year += 1;
    }
    let yday = rd - french_to_rd(year, 1, 1);
    let month = u32::lossy_from((yday.div_euclid(30) + 1).min(13));
    let day = u32::lossy_from(yday - i128::from(month - 1) * 30 + 1);
    (year, month, day)
}

/// Day of the 10-day *décade* for a given day of the month (1..=30).
/// During the Sansculottides, days are numbered 1..=6 within the festival.
pub fn weekday_for_day(day: u32) -> &'static str {
    let idx = usize::try_from(day.saturating_sub(1)).unwrap_or(0) % 10;
    DECADE_DAYS.get(idx).copied().unwrap_or("Primidi")
}

pub fn holidays(calendar: &Calendar, year: i64) -> Vec<ResolvedHoliday> {
    let extra = if is_leap(year) { 6 } else { 5 };
    let entries: [(&str, u32, u32, u32, &str); 3] = [
        ("New Year / Proclamation of the Republic", 1, 1, 1, "Autumnal equinox; anniversary of the First Republic."),
        ("Bastille Day (14 Juillet)", 10, 26, 1, "Commemoration of the storming of the Bastille."),
        (
            "Sansculottides (Complementary Days)",
            13,
            1,
            extra,
            "Festival days of Virtue, Genius, Labour, Opinion, Rewards (and Revolution in leap years).",
        ),
    ];
    entries
        .into_iter()
        .filter_map(|(name, month, day, days, note)| {
            resolve_holiday(calendar, name.into(), (year, month, day), days, note.into(), true, true)
        })
        .collect()
}
