//! Built-in real-world and historical calendar systems, all mapped to the
//! universal Rata Die (RD) day count so they stay automatically synchronized
//! with Gregorian and with one another.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::Calendar;
use super::holidays::ResolvedHoliday;

pub mod chinese;
pub mod chinese_astro;
pub mod french;
pub mod gregorian_julian;
pub mod hebrew;
pub mod islamic;
pub mod persian;

/// Which calendar system a calendar file uses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalendarSystem {
    /// Fictional / custom calendar defined by `months`, `weekdays`, `leap` and `hours_per_day`.
    #[default]
    Custom,
    /// Proleptic Gregorian solar calendar.
    Gregorian,
    /// Proleptic Julian solar calendar (medieval Europe, Roman & Byzantine eras).
    Julian,
    /// Traditional Chinese lunisolar calendar (Beijing/UTC+8 astronomical new moons & solar terms).
    Chinese,
    /// Arithmetic Hebrew (Jewish) lunisolar calendar (civil year starting 1 Tishrei).
    Hebrew,
    /// Tabular Islamic (Hijri) lunar calendar (12 lunar months, 30-year cycle).
    Islamic,
    /// Persian Solar Hijri (Jalali) calendar (starts at the vernal equinox / Nowruz).
    Persian,
    /// French Republican calendar (1792: 12 × 30-day months, 10-day décades, Sansculottides).
    FrenchRepublican,
}

impl CalendarSystem {
    /// Every real-world / historical preset offered when adding a calendar.
    pub const REAL_WORLD: [Self; 7] = [
        Self::Gregorian,
        Self::Julian,
        Self::Chinese,
        Self::Hebrew,
        Self::Islamic,
        Self::Persian,
        Self::FrenchRepublican,
    ];

    pub fn is_real_world(self) -> bool {
        self != Self::Custom
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Custom => "custom",
            Self::Gregorian => "gregorian",
            Self::Julian => "julian",
            Self::Chinese => "chinese",
            Self::Hebrew => "hebrew",
            Self::Islamic => "islamic",
            Self::Persian => "persian",
            Self::FrenchRepublican => "french-republican",
        }
    }

    pub fn default_name(self) -> &'static str {
        match self {
            Self::Custom => "Fictional Calendar",
            Self::Gregorian => "Gregorian",
            Self::Julian => "Julian",
            Self::Chinese => "Chinese (Lunisolar)",
            Self::Hebrew => "Hebrew",
            Self::Islamic => "Islamic (Hijri)",
            Self::Persian => "Persian (Solar Hijri)",
            Self::FrenchRepublican => "French Republican",
        }
    }

    pub fn default_epoch_label(self) -> &'static str {
        match self {
            Self::Custom | Self::Gregorian | Self::Julian | Self::Chinese => "",
            Self::Hebrew => "AM",
            Self::Islamic => "AH",
            Self::Persian => "SH",
            Self::FrenchRepublican => "AR",
        }
    }

    pub fn kind_label(self) -> &'static str {
        match self {
            Self::Custom => "Fictional",
            Self::Gregorian => "Solar · Real-world",
            Self::Julian => "Historical Solar · Real-world",
            Self::Chinese => "Lunisolar · Real-world",
            Self::Hebrew => "Lunisolar · Real-world",
            Self::Islamic => "Lunar · Real-world",
            Self::Persian => "Solar · Real-world",
            Self::FrenchRepublican => "Historical Solar · Real-world",
        }
    }

    pub fn summary(self) -> &'static str {
        match self {
            Self::Custom => "Define day length, weeks, months, leap years and festivals",
            Self::Gregorian => "Standard civil solar calendar (12 months, synced with all real-world calendars)",
            Self::Julian => "Historical solar calendar for Roman, Byzantine and medieval settings",
            Self::Chinese => "Traditional Chinese lunisolar calendar with leap months & sexagenary cycle",
            Self::Hebrew => "Traditional Jewish lunisolar calendar (12/13 months, Adar I/II)",
            Self::Islamic => "Hijri lunar calendar of 12 lunar months (354/355 days)",
            Self::Persian => "Solar Hijri (Jalali) calendar starting at the vernal equinox (Nowruz)",
            Self::FrenchRepublican => "1792 calendar: 12 × 30-day months, 10-day décades, Sansculottides",
        }
    }

    /// Rata Die of `1-01-01` in this real-world calendar (`None` for `Custom`).
    pub fn origin_rd(self) -> Option<i64> {
        match self {
            Self::Custom => None,
            Self::Gregorian => Some(gregorian_julian::GREGORIAN_ORIGIN_RD),
            Self::Julian => Some(gregorian_julian::JULIAN_ORIGIN_RD),
            Self::Chinese => Some(chinese::origin_rd()),
            Self::Hebrew => Some(hebrew::HEBREW_ORIGIN_RD),
            Self::Islamic => Some(islamic::ISLAMIC_ORIGIN_RD),
            Self::Persian => Some(persian::PERSIAN_ORIGIN_RD),
            Self::FrenchRepublican => Some(french::FRENCH_ORIGIN_RD),
        }
    }

    pub fn is_leap(self, year: i64) -> bool {
        match self {
            Self::Custom => false,
            Self::Gregorian => gregorian_julian::gregorian_is_leap(year),
            Self::Julian => gregorian_julian::julian_is_leap(year),
            Self::Chinese => chinese::is_leap(year),
            Self::Hebrew => hebrew::is_leap(year),
            Self::Islamic => islamic::is_leap(year),
            Self::Persian => persian::is_leap(year),
            Self::FrenchRepublican => french::is_leap(year),
        }
    }

    pub fn month_count(self, year: i64) -> u32 {
        match self {
            Self::Custom => 0,
            Self::Gregorian | Self::Julian | Self::Islamic | Self::Persian => 12,
            Self::FrenchRepublican => 13,
            Self::Hebrew => hebrew::month_count(year),
            Self::Chinese => chinese::month_count(year),
        }
    }

    pub fn max_months(self) -> u32 {
        match self {
            Self::Custom => 0,
            Self::Gregorian | Self::Julian | Self::Islamic | Self::Persian => 12,
            Self::Hebrew | Self::Chinese | Self::FrenchRepublican => 13,
        }
    }

    pub fn month_name(self, year: i64, month: u32) -> Cow<'static, str> {
        let lookup = |table: &[(&'static str, u32)]| -> Cow<'static, str> {
            usize::try_from(month.wrapping_sub(1))
                .ok()
                .and_then(|i| table.get(i))
                .map_or(Cow::Borrowed(""), |(name, _)| Cow::Borrowed(*name))
        };
        match self {
            Self::Custom => Cow::Borrowed(""),
            Self::Gregorian | Self::Julian => lookup(&gregorian_julian::MONTHS),
            Self::Islamic => lookup(&islamic::MONTHS),
            Self::Persian => lookup(&persian::MONTHS),
            Self::FrenchRepublican => lookup(&french::MONTHS),
            Self::Hebrew => Cow::Borrowed(hebrew::month_name(year, month)),
            Self::Chinese => Cow::Owned(chinese::month_name(year, month)),
        }
    }

    pub fn days_in_month(self, year: i64, month: u32) -> u32 {
        match self {
            Self::Custom => 0,
            Self::Gregorian => gregorian_julian::days_in_month(gregorian_julian::gregorian_is_leap(year), month),
            Self::Julian => gregorian_julian::days_in_month(gregorian_julian::julian_is_leap(year), month),
            Self::Hebrew => hebrew::days_in_month(year, month),
            Self::Islamic => islamic::days_in_month(year, month),
            Self::Persian => persian::days_in_month(year, month),
            Self::FrenchRepublican => french::days_in_month(year, month),
            Self::Chinese => chinese::days_in_month(year, month),
        }
    }

    pub fn days_in_year(self, year: i64) -> i64 {
        match self {
            Self::Custom => 0,
            Self::Gregorian => if gregorian_julian::gregorian_is_leap(year) { 366 } else { 365 },
            Self::Julian => if gregorian_julian::julian_is_leap(year) { 366 } else { 365 },
            Self::Hebrew => hebrew::days_in_year(year),
            Self::Islamic => islamic::days_in_year(year),
            Self::Persian => persian::days_in_year(year),
            Self::FrenchRepublican => french::days_in_year(year),
            Self::Chinese => chinese::days_in_year(year),
        }
    }

    pub fn average_year_days(self) -> f64 {
        match self {
            Self::Custom => 365.0,
            Self::Gregorian => 365.2425,
            Self::Julian => 365.25,
            Self::Chinese => 365.2422,
            Self::Hebrew => 365.2468,
            Self::Islamic => 354.3667,
            Self::Persian => 365.2422,
            Self::FrenchRepublican => 365.2425,
        }
    }

    pub fn to_rd(self, year: i64, month: u32, day: u32) -> i128 {
        match self {
            Self::Custom => 0,
            Self::Gregorian => gregorian_julian::gregorian_to_rd(year, month, day),
            Self::Julian => gregorian_julian::julian_to_rd(year, month, day),
            Self::Hebrew => hebrew::hebrew_to_rd(year, month, day),
            Self::Islamic => islamic::islamic_to_rd(year, month, day),
            Self::Persian => persian::persian_to_rd(year, month, day),
            Self::FrenchRepublican => french::french_to_rd(year, month, day),
            Self::Chinese => chinese::chinese_to_rd(year, month, day),
        }
    }

    pub fn date_from_rd(self, rd: i128) -> (i64, u32, u32) {
        match self {
            Self::Custom => (1, 1, 1),
            Self::Gregorian => gregorian_julian::rd_to_gregorian(rd),
            Self::Julian => gregorian_julian::rd_to_julian(rd),
            Self::Hebrew => hebrew::rd_to_hebrew(rd),
            Self::Islamic => islamic::rd_to_islamic(rd),
            Self::Persian => persian::rd_to_persian(rd),
            Self::FrenchRepublican => french::rd_to_french(rd),
            Self::Chinese => chinese::rd_to_chinese(rd),
        }
    }

    pub fn weekdays(self) -> &'static [&'static str] {
        match self {
            Self::Custom => &[],
            Self::Gregorian | Self::Julian => &gregorian_julian::WEEKDAYS,
            Self::Chinese => &chinese::WEEKDAYS,
            Self::Hebrew => &hebrew::WEEKDAYS,
            Self::Islamic => &islamic::WEEKDAYS,
            Self::Persian => &persian::WEEKDAYS,
            Self::FrenchRepublican => &french::DECADE_DAYS,
        }
    }

    /// Weekday name at Rata Die `rd` (and day-of-month `day` for French Republican).
    pub fn weekday_at_rd(self, rd: i128, day_of_month: u32) -> Option<&'static str> {
        match self {
            Self::Custom => None,
            Self::FrenchRepublican => Some(french::weekday_for_day(day_of_month)),
            Self::Gregorian | Self::Julian | Self::Chinese | Self::Hebrew | Self::Islamic | Self::Persian => {
                let idx = usize::try_from(rd.rem_euclid(7)).ok()?;
                self.weekdays().get(idx).copied()
            }
        }
    }

    /// Extra contextual subtitle for a year (e.g., sexagenary stem-branch &
    /// zodiac animal for Chinese years, or leap/length info for Hebrew).
    pub fn year_subtitle(self, year: i64) -> Option<String> {
        match self {
            Self::Chinese => Some(chinese::sexagenary_label(year)),
            Self::Hebrew => {
                let days = hebrew::days_in_year(year);
                let kind = if hebrew::is_leap(year) { "Leap year (13 months)" } else { "Common year (12 months)" };
                Some(format!("{kind} · {days} days"))
            }
            Self::Custom | Self::Gregorian | Self::Julian | Self::Islamic | Self::Persian | Self::FrenchRepublican => None,
        }
    }

    /// Curated built-in holidays for `year` in this system.
    pub fn builtin_holidays(self, calendar: &Calendar, year: i64) -> Vec<ResolvedHoliday> {
        match self {
            Self::Custom => Vec::new(),
            Self::Gregorian => gregorian_julian::gregorian_holidays(calendar, year),
            Self::Julian => gregorian_julian::julian_holidays(calendar, year),
            Self::Chinese => chinese::holidays(calendar, year),
            Self::Hebrew => hebrew::holidays(calendar, year),
            Self::Islamic => islamic::holidays(calendar, year),
            Self::Persian => persian::holidays(calendar, year),
            Self::FrenchRepublican => french::holidays(calendar, year),
        }
    }

    /// Generate the canonical TOML file text for a new preset calendar.
    pub fn toml_template(self, name: &str) -> String {
        let mut out = format!("name = {}\n", toml::Value::String(name.to_owned()));
        if self != Self::Custom {
            let sys = toml::Value::try_from(self)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_else(|| "custom".to_owned());
            out.push_str(&format!("system = \"{sys}\"\n"));
            let era = self.default_epoch_label();
            if !era.is_empty() {
                out.push_str(&format!("epoch_label = \"{era}\"\n"));
            }
            out.push_str("hours_per_day = 24\n");
        } else {
            out.push_str("hours_per_day = 24\n");
            for month in 1..=12 {
                out.push_str(&format!("\n[[month]]\nname = \"Month {month}\"\ndays = 30\n"));
            }
        }
        out
    }
}
