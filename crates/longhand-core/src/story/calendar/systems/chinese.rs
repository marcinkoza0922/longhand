//! Traditional Chinese lunisolar calendar: year layouts (12 or 13 lunar months
//! with intercalary leap months), Sexagenary cycle (Heavenly Stems, Earthly
//! Branches, Zodiac), and curated traditional festivals.
//!
//! Years use Gregorian-aligned numbering (e.g., year 2024 starts on Chinese New
//! Year, 10 February 2024; year 1000 starts on Chinese New Year of 1000 CE) so
//! historical fiction authors can map medieval Chinese dates directly alongside
//! Gregorian and Julian dates.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use super::super::Calendar;
use super::super::holidays::{ResolvedHoliday, resolve_holiday};
use super::chinese_astro::{major_solar_term_index, new_moon_k_on_or_before, nth_new_moon_tt, tt_to_chinese_day, winter_solstice_day};
use crate::num::LossyFrom;

/// Years within this range use full Meeus astronomical calculations; outside it,
/// a smooth 19-year Metonic fallback avoids overflow or slow loops during fuzzing.
const ASTRO_MIN_YEAR: i64 = -3_000;
const ASTRO_MAX_YEAR: i64 = 6_000;

pub const WEEKDAYS: [&str; 7] = [
    "Sunday (Xīngqīrì)",
    "Monday (Xīngqīyī)",
    "Tuesday (Xīngqī'èr)",
    "Wednesday (Xīngqīsān)",
    "Thursday (Xīngqīsì)",
    "Friday (Xīngqīwǔ)",
    "Saturday (Xīngqīliù)",
];

const STEMS: [(&str, &str); 10] = [
    ("Jia", "Wood"),
    ("Yi", "Wood"),
    ("Bing", "Fire"),
    ("Ding", "Fire"),
    ("Wu", "Earth"),
    ("Ji", "Earth"),
    ("Geng", "Metal"),
    ("Xin", "Metal"),
    ("Ren", "Water"),
    ("Gui", "Water"),
];

const BRANCHES: [(&str, &str); 12] = [
    ("Zi", "Rat"),
    ("Chou", "Ox"),
    ("Yin", "Tiger"),
    ("Mao", "Rabbit"),
    ("Chen", "Dragon"),
    ("Si", "Snake"),
    ("Wu", "Horse"),
    ("Wei", "Goat"),
    ("Shen", "Monkey"),
    ("You", "Rooster"),
    ("Xu", "Dog"),
    ("Hai", "Pig"),
];

const ORDINALS: [&str; 12] = [
    "1st Month",
    "2nd Month",
    "3rd Month",
    "4th Month",
    "5th Month",
    "6th Month",
    "7th Month",
    "8th Month",
    "9th Month",
    "10th Month",
    "11th Month",
    "12th Month",
];

/// One lunar month inside a Chinese calendar year.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChineseMonth {
    /// Logical lunar month number `1..=12`.
    pub logical: u32,
    /// True if this is an intercalary leap month (e.g. "Leap 6th Month").
    pub is_leap: bool,
    /// Rata Die of day 1 of this month.
    pub start_rd: i64,
    /// Number of days in this month (29 or 30).
    pub days: u32,
}

impl ChineseMonth {
    pub fn name(&self) -> String {
        let base = usize::try_from(self.logical.wrapping_sub(1))
            .ok()
            .and_then(|i| ORDINALS.get(i))
            .copied()
            .unwrap_or("Month");
        if self.is_leap { format!("Leap {base}") } else { base.to_owned() }
    }
}

/// Cached month layout for one Chinese civil year.
#[derive(Debug, Clone)]
pub struct ChineseYear {
    pub start_rd: i64,
    pub end_rd: i64,
    pub months: Vec<ChineseMonth>,
}

/// Build the sequence of lunar months in the *sui* from Month 11 of `ws_year`
/// (the lunar month containing Winter Solstice of `ws_year`) through the month
/// before Month 11 of `ws_year + 1`.
fn sui_months(ws_year: i64) -> Vec<ChineseMonth> {
    let ws0 = winter_solstice_day(ws_year);
    let ws1 = winter_solstice_day(ws_year + 1);
    let k0 = new_moon_k_on_or_before(ws0);
    let k1 = new_moon_k_on_or_before(ws1);
    let count = usize::try_from((k1 - k0).max(12)).unwrap_or(12);
    let starts: Vec<i64> = (0..=count).map(|i| tt_to_chinese_day(nth_new_moon_tt(k0 + i64::lossy_from(i)))).collect();
    let is_leap_sui = count == 13;
    let mut leap_assigned = false;
    let mut logical: u32 = 11;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let start_rd = starts.get(i).copied().unwrap_or(ws0);
        let next_rd = starts.get(i + 1).copied().unwrap_or(start_rd + 29);
        let days = u32::try_from((next_rd - start_rd).clamp(29, 30)).unwrap_or(29);
        if i == 0 {
            out.push(ChineseMonth { logical: 11, is_leap: false, start_rd, days });
            continue;
        }
        let no_zhongqi = major_solar_term_index(start_rd) == major_solar_term_index(next_rd);
        if is_leap_sui && !leap_assigned && no_zhongqi {
            leap_assigned = true;
            out.push(ChineseMonth { logical, is_leap: true, start_rd, days });
        } else {
            logical = if logical == 12 { 1 } else { logical + 1 };
            out.push(ChineseMonth { logical, is_leap: false, start_rd, days });
        }
    }
    out
}

/// Fallback deterministic layout for extreme years far outside astronomical bounds.
fn metonic_fallback_year(year: i64) -> ChineseYear {
    // 19-year cycle: 235 lunations, average 365.2425 days/year anchored near RD 44 for year 1.
    let start_rd = 44 + (year - 1).saturating_mul(365) + (year - 1).div_euclid(4);
    let end_rd = 44 + year.saturating_mul(365) + year.div_euclid(4);
    let total = (end_rd - start_rd).clamp(353, 386);
    let leap = total > 370;
    let count = if leap { 13u32 } else { 12u32 };
    let mut cur = start_rd;
    let mut months = Vec::with_capacity(usize::try_from(count).unwrap_or(12));
    for i in 0..count {
        let remaining = end_rd - cur;
        let left = i64::from(count - i);
        let days = if i + 1 == count {
            u32::try_from(remaining.clamp(28, 31)).unwrap_or(30)
        } else if remaining >= left * 30 {
            30
        } else {
            29
        };
        let is_leap = leap && i == 6;
        let logical = if leap && i >= 6 { i } else { i + 1 };
        months.push(ChineseMonth { logical, is_leap, start_rd: cur, days });
        cur += i64::from(days);
    }
    ChineseYear { start_rd, end_rd, months }
}

/// Compute (or fetch from cache) the exact month layout for Chinese `year`.
pub fn chinese_year(year: i64) -> ChineseYear {
    if !(ASTRO_MIN_YEAR..=ASTRO_MAX_YEAR).contains(&year) {
        return metonic_fallback_year(year);
    }
    static CACHE: OnceLock<Mutex<HashMap<i64, ChineseYear>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(hit) = guard.get(&year)
    {
        return hit.clone();
    }
    let sui0 = sui_months(year - 1);
    let sui1 = sui_months(year);
    let cny0 = sui0.iter().position(|m| m.logical == 1 && !m.is_leap).unwrap_or(2);
    let cny1 = sui1.iter().position(|m| m.logical == 1 && !m.is_leap).unwrap_or(2);
    let mut months: Vec<ChineseMonth> = Vec::with_capacity(13);
    months.extend(sui0.into_iter().skip(cny0));
    months.extend(sui1.into_iter().take(cny1));
    let start_rd = months.first().map_or(0, |m| m.start_rd);
    let end_rd = months.last().map_or(start_rd, |m| m.start_rd + i64::from(m.days));
    let layout = ChineseYear { start_rd, end_rd, months };
    if let Ok(mut guard) = cache.lock() {
        if guard.len() > 2048 {
            guard.clear();
        }
        guard.insert(year, layout.clone());
    }
    layout
}

/// Rata Die of Chinese New Year of year 1 CE (used as the origin for local ticks).
pub fn origin_rd() -> i64 {
    static ORIGIN: OnceLock<i64> = OnceLock::new();
    *ORIGIN.get_or_init(|| chinese_year(1).start_rd)
}

pub fn is_leap(year: i64) -> bool {
    chinese_year(year).months.len() == 13
}

pub fn month_count(year: i64) -> u32 {
    u32::lossy_from(chinese_year(year).months.len())
}

pub fn month_name(year: i64, month: u32) -> String {
    let layout = chinese_year(year);
    usize::try_from(month.wrapping_sub(1))
        .ok()
        .and_then(|i| layout.months.get(i))
        .map(ChineseMonth::name)
        .unwrap_or_default()
}

pub fn days_in_month(year: i64, month: u32) -> u32 {
    let layout = chinese_year(year);
    usize::try_from(month.wrapping_sub(1))
        .ok()
        .and_then(|i| layout.months.get(i))
        .map_or(0, |m| m.days)
}

pub fn days_in_year(year: i64) -> i64 {
    let layout = chinese_year(year);
    layout.end_rd - layout.start_rd
}

pub fn chinese_to_rd(year: i64, month: u32, day: u32) -> i128 {
    let layout = chinese_year(year);
    let start = usize::try_from(month.wrapping_sub(1))
        .ok()
        .and_then(|i| layout.months.get(i))
        .map_or(layout.start_rd, |m| m.start_rd);
    i128::from(start) + i128::from(day) - 1
}

pub fn rd_to_chinese(rd: i128) -> (i64, u32, u32) {
    let approx = ((rd - 1) * 400).div_euclid(146_097) + 1;
    let mut year = i64::lossy_from(approx);
    let mut layout = chinese_year(year);
    while i128::from(layout.start_rd) > rd {
        year -= 1;
        layout = chinese_year(year);
    }
    while i128::from(layout.end_rd) <= rd {
        year += 1;
        layout = chinese_year(year);
    }
    for (idx, m) in layout.months.iter().enumerate() {
        let m_start = i128::from(m.start_rd);
        let m_end = m_start + i128::from(m.days);
        if rd >= m_start && rd < m_end {
            return (year, u32::lossy_from(idx + 1), u32::lossy_from(rd - m_start + 1));
        }
    }
    (year, 1, 1)
}

/// Sexagenary cycle (Gan-Zhi) and zodiac description for `year`, e.g.
/// `"Jia-Chen · Wood Dragon"` for 2024.
pub fn sexagenary_label(year: i64) -> String {
    // Year 4 CE is Jia-Zi (stem 0, branch 0).
    let stem_idx = usize::lossy_from((year - 4).rem_euclid(10));
    let branch_idx = usize::lossy_from((year - 4).rem_euclid(12));
    let (stem, element) = STEMS.get(stem_idx).copied().unwrap_or(("Jia", "Wood"));
    let (branch, animal) = BRANCHES.get(branch_idx).copied().unwrap_or(("Zi", "Rat"));
    format!("{stem}-{branch} · {element} {animal}")
}

/// Curated traditional Chinese festivals for `year`, automatically placed in
/// the exact regular (non-leap) lunar months even during 13-month leap years.
pub fn holidays(calendar: &Calendar, year: i64) -> Vec<ResolvedHoliday> {
    let layout = chinese_year(year);
    let regular_month = |logical: u32| -> Option<(u32, u32)> {
        layout
            .months
            .iter()
            .enumerate()
            .find(|(_, m)| m.logical == logical && !m.is_leap)
            .map(|(idx, m)| (u32::lossy_from(idx + 1), m.days))
    };
    let mut out = Vec::new();
    let fixed: [(&str, u32, u32, u32, &str); 9] = [
        (
            "Spring Festival (Chinese New Year)",
            1,
            1,
            15,
            "Fifteen-day New Year celebration from 1st day of the 1st lunar month through the Lantern Festival.",
        ),
        ("Lantern Festival (Yuanxiao)", 1, 15, 1, "First full moon of the lunar year; lanterns, riddles and tangyuan."),
        ("Dragon Head-Raising (Longtaitou)", 2, 2, 1, "Traditional spring agricultural festival."),
        ("Dragon Boat Festival (Duanwu)", 5, 5, 1, "Fifth day of the fifth lunar month; zongzi and boat races."),
        ("Qixi Festival (Double Seventh)", 7, 7, 1, "Festival of the Cowherd and Weaver Girl."),
        ("Ghost Festival (Zhongyuan)", 7, 15, 1, "Mid-seventh-month observance honoring ancestors and wandering spirits."),
        ("Mid-Autumn Festival (Zhongqiu)", 8, 15, 1, "Harvest full moon festival; family reunions and mooncakes."),
        ("Double Ninth Festival (Chongyang)", 9, 9, 1, "Climbing heights, chrysanthemums and honoring elders."),
        ("Laba Festival", 12, 8, 1, "Twelfth-month winter porridge festival preceding the New Year."),
    ];
    for (name, logical, day, days, note) in fixed {
        if let Some((month_idx, _)) = regular_month(logical)
            && let Some(h) = resolve_holiday(calendar, name.into(), (year, month_idx, day), days, note.into(), true, true)
        {
            out.push(h);
        }
    }
    if let Some((m12_idx, m12_days)) = regular_month(12)
        && let Some(h) = resolve_holiday(
            calendar,
            "Chinese New Year's Eve (Chuxi)".into(),
            (year, m12_idx, m12_days),
            1,
            "Final night of the lunar year; reunion dinner and vigil.".into(),
            true,
            true,
        )
    {
        out.push(h);
    }
    out
}
