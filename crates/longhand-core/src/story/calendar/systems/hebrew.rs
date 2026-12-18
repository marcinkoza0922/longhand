//! Arithmetic Hebrew (Jewish) lunisolar calendar (Dershowitz & Reingold).
//!
//! Uses chronological civil month numbering starting at 1 Tishrei (Rosh Hashanah)
//! so year numbers increment cleanly at month 1, day 1:
//! - Common year (12 months): Tishrei(1), Cheshvan(2), Kislev(3), Tevet(4),
//!   Shevat(5), Adar(6), Nisan(7), Iyyar(8), Sivan(9), Tammuz(10), Av(11), Elul(12).
//! - Leap year (13 months): Tishrei(1) .. Shevat(5), Adar I(6), Adar II(7),
//!   Nisan(8) .. Elul(13).

use super::super::Calendar;
use super::super::holidays::{ResolvedHoliday, resolve_holiday};
use crate::num::LossyFrom;

/// Rata Die of 1 Tishrei 1 AM (7 October 3761 BC Julian).
pub const HEBREW_ORIGIN_RD: i64 = -1_373_427;

pub const WEEKDAYS: [&str; 7] = [
    "Yom Rishon (Sunday)",
    "Yom Sheni (Monday)",
    "Yom Shlishi (Tuesday)",
    "Yom Revi'i (Wednesday)",
    "Yom Chamishi (Thursday)",
    "Yom Shishi (Friday)",
    "Shabbat (Saturday)",
];

pub fn is_leap(year: i64) -> bool {
    (7 * i128::from(year) + 1).rem_euclid(19) < 7
}

pub fn month_count(year: i64) -> u32 {
    if is_leap(year) { 13 } else { 12 }
}

pub fn month_name(year: i64, month: u32) -> &'static str {
    if is_leap(year) {
        match month {
            1 => "Tishrei",
            2 => "Cheshvan",
            3 => "Kislev",
            4 => "Tevet",
            5 => "Shevat",
            6 => "Adar I",
            7 => "Adar II",
            8 => "Nisan",
            9 => "Iyyar",
            10 => "Sivan",
            11 => "Tammuz",
            12 => "Av",
            13 => "Elul",
            _ => "",
        }
    } else {
        match month {
            1 => "Tishrei",
            2 => "Cheshvan",
            3 => "Kislev",
            4 => "Tevet",
            5 => "Shevat",
            6 => "Adar",
            7 => "Nisan",
            8 => "Iyyar",
            9 => "Sivan",
            10 => "Tammuz",
            11 => "Av",
            12 => "Elul",
            _ => "",
        }
    }
}

/// Days elapsed from the Hebrew epoch (1 Tishrei 1 AM) to Rosh Hashanah of `year`,
/// including the four traditional postponement rules (*dechiyot*).
fn elapsed_days(year: i64) -> i128 {
    let y = i128::from(year);
    let months = (235 * y - 234).div_euclid(19);
    let parts = 12_084 + 13_753 * months;
    let mut day = 29 * months + parts.div_euclid(25_920);
    // AdU postponement: Rosh Hashanah cannot fall on Sunday, Wednesday, or Friday.
    if (3 * (day + 1)).rem_euclid(7) < 3 {
        day += 1;
    }
    day
}

/// Delay due to year length constraints (a common year cannot have 356 days;
/// a year after a leap year cannot have 382 days).
fn year_length_delay(year: i64) -> i128 {
    let ny0 = elapsed_days(year - 1);
    let ny1 = elapsed_days(year);
    let ny2 = elapsed_days(year + 1);
    if ny2 - ny1 == 356 {
        2
    } else if ny1 - ny0 == 382 {
        1
    } else {
        0
    }
}

/// Rata Die of 1 Tishrei (Rosh Hashanah) of Hebrew `year`.
pub fn new_year_rd(year: i64) -> i128 {
    i128::from(HEBREW_ORIGIN_RD) + elapsed_days(year) + year_length_delay(year)
}

pub fn days_in_year(year: i64) -> i64 {
    i64::lossy_from(new_year_rd(year + 1) - new_year_rd(year))
}

fn long_cheshvan(year: i64) -> bool {
    days_in_year(year).rem_euclid(10) == 5
}

fn short_kislev(year: i64) -> bool {
    days_in_year(year).rem_euclid(10) == 3
}

pub fn days_in_month(year: i64, month: u32) -> u32 {
    let leap = is_leap(year);
    match month {
        1 => 30,                                                  // Tishrei
        2 => if long_cheshvan(year) { 30 } else { 29 },           // Cheshvan
        3 => if short_kislev(year) { 29 } else { 30 },            // Kislev
        4 => 29,                                                  // Tevet
        5 => 30,                                                  // Shevat
        6 => if leap { 30 } else { 29 },                          // Adar I (30) or Adar (29)
        7 => if leap { 29 } else { 30 },                          // Adar II (29) or Nisan (30)
        8 => if leap { 30 } else { 29 },                          // Nisan (30) or Iyyar (29)
        9 => if leap { 29 } else { 30 },                          // Iyyar (29) or Sivan (30)
        10 => if leap { 30 } else { 29 },                         // Sivan (30) or Tammuz (29)
        11 => if leap { 29 } else { 30 },                         // Tammuz (29) or Av (30)
        12 => if leap { 30 } else { 29 },                         // Av (30) or Elul (29)
        13 if leap => 29,                                         // Elul (29)
        _ => 0,
    }
}

pub fn hebrew_to_rd(year: i64, month: u32, day: u32) -> i128 {
    let mut rd = new_year_rd(year) + i128::from(day) - 1;
    for m in 1..month {
        rd += i128::from(days_in_month(year, m));
    }
    rd
}

pub fn rd_to_hebrew(rd: i128) -> (i64, u32, u32) {
    // Average Hebrew year is 365.2468222 days (35975351 / 98496).
    let approx = ((rd - i128::from(HEBREW_ORIGIN_RD)) * 98_496).div_euclid(35_975_351) + 1;
    let mut year = i64::lossy_from(approx);
    while new_year_rd(year) > rd {
        year -= 1;
    }
    while new_year_rd(year + 1) <= rd {
        year += 1;
    }
    let mut rem = rd - new_year_rd(year);
    let count = month_count(year);
    let mut month = 1;
    while month < count {
        let len = i128::from(days_in_month(year, month));
        if rem < len {
            break;
        }
        rem -= len;
        month += 1;
    }
    (year, month, u32::lossy_from(rem + 1))
}

pub fn holidays(calendar: &Calendar, year: i64) -> Vec<ResolvedHoliday> {
    let leap = is_leap(year);
    let adar_main = if leap { 7 } else { 6 }; // Adar II in leap years, Adar in common years
    let shift = u32::from(leap);
    let entries: [(&str, u32, u32, u32, &str); 10] = [
        ("Rosh Hashanah", 1, 1, 2, "Jewish New Year; beginning of the High Holy Days."),
        ("Yom Kippur", 1, 10, 1, "Day of Atonement; holiest day of the year."),
        ("Sukkot", 1, 15, 7, "Feast of Tabernacles; seven-day autumn harvest festival."),
        ("Shemini Atzeret / Simchat Torah", 1, 22, 2, "Eighth Day of Assembly and Rejoicing of the Torah."),
        ("Hanukkah", 3, 25, 8, "Festival of Lights; eight days starting 25 Kislev."),
        ("Tu BiShvat", 5, 15, 1, "New Year of the Trees."),
        ("Purim", adar_main, 14, 1, "Feast of Lots; celebrated in Adar II during leap years."),
        ("Passover (Pesach)", 7 + shift, 15, 8, "Feast of Unleavened Bread; eight days in diaspora (seven in Israel)."),
        ("Shavuot", 9 + shift, 6, 2, "Feast of Weeks; fifty days after the start of Passover."),
        ("Tisha B'Av", 11 + shift, 9, 1, "Fast day commemorating the destruction of the Temples."),
    ];
    entries
        .into_iter()
        .filter_map(|(name, month, day, days, note)| {
            resolve_holiday(calendar, name.into(), (year, month, day), days, note.into(), true, true)
        })
        .collect()
}
