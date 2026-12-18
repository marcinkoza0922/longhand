//! Holidays, festivals and important dates in a calendar: both user-defined
//! `[[holiday]]` entries (single days or multi-day ranges, annual or one-time)
//! and built-in holidays for real-world calendar systems.

use serde::{Deserialize, Serialize};

use super::Calendar;
use crate::story::time::Date;

fn default_one() -> u32 {
    1
}

fn is_one(value: &u32) -> bool {
    *value == 1
}

/// An important date, holiday, or multi-day festival stored in a calendar file
/// as `[[holiday]]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Holiday {
    pub name: String,
    /// Specific year for a one-time historical date; `None` repeats every year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<i64>,
    /// 1-based start month.
    pub month: u32,
    /// 1-based start day within `month`.
    pub day: u32,
    /// Duration in days (default 1; e.g. 7 for a 7-day festival).
    #[serde(default = "default_one", skip_serializing_if = "is_one")]
    pub days: u32,
    /// Optional note or lore about the holiday.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// A concrete occurrence of a holiday or festival in a specific calendar year,
/// with its exact local day bounds (so multi-day festivals crossing month or
/// year boundaries match cleanly).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedHoliday {
    pub name: String,
    /// Start year, 1-based month, 1-based day.
    pub start: (i64, u32, u32),
    /// Inclusive end year, 1-based month, 1-based day.
    pub end: (i64, u32, u32),
    /// Inclusive start day index relative to this calendar's 1-01-01.
    pub start_day: i64,
    /// Exclusive end day index relative to this calendar's 1-01-01 (`start_day + days`).
    pub end_day: i64,
    /// Total length in days (>= 1).
    pub days: u32,
    pub note: String,
    pub is_builtin: bool,
    pub recurring: bool,
}

impl ResolvedHoliday {
    /// Whether this holiday covers a local day index (`seconds.div_euclid(per_day)`).
    pub fn covers_day(&self, local_day: i64) -> bool {
        local_day >= self.start_day && local_day < self.end_day
    }

    /// Format the date or date range within `calendar` (e.g. `"14 Thaw"` or
    /// `"14 – 20 Thaw"` or `"25 December – 5 January"`).
    pub fn date_label(&self, calendar: &Calendar, include_year: bool) -> String {
        let (sy, sm, sd) = self.start;
        let (ey, em, ed) = self.end;
        let sm_name = calendar.month_name(sy, sm);
        if self.days <= 1 || self.start == self.end {
            if include_year {
                format!("{sd} {sm_name} {}", calendar.format_year(sy))
            } else {
                format!("{sd} {sm_name}")
            }
        } else if sy == ey && sm == em {
            if include_year {
                format!("{sd} – {ed} {sm_name} {}", calendar.format_year(sy))
            } else {
                format!("{sd} – {ed} {sm_name}")
            }
        } else if sy == ey {
            let em_name = calendar.month_name(ey, em);
            if include_year {
                format!("{sd} {sm_name} – {ed} {em_name} {}", calendar.format_year(sy))
            } else {
                format!("{sd} {sm_name} – {ed} {em_name}")
            }
        } else {
            let em_name = calendar.month_name(ey, em);
            if include_year {
                format!("{sd} {sm_name} {sy} – {ed} {em_name} {}", calendar.format_year(ey))
            } else {
                format!("{sd} {sm_name} – {ed} {em_name}")
            }
        }
    }
}

/// Build a [`ResolvedHoliday`] from a calendar's start `(year, month, day)` and
/// duration `days`. Returns `None` if the start date doesn't exist in `year`.
pub(super) fn resolve_holiday(
    calendar: &Calendar,
    name: String,
    start: (i64, u32, u32),
    days: u32,
    note: String,
    is_builtin: bool,
    recurring: bool,
) -> Option<ResolvedHoliday> {
    let days = days.max(1);
    let (year, month, day) = start;
    let date = Date { year, month: Some(month), day: Some(day), time: None };
    let span = calendar.local_span(&date).ok()?;
    let per_day = calendar.seconds_per_day().max(1);
    let start_day = span.start.div_euclid(per_day);
    let end_day = start_day.checked_add(i64::from(days))?;
    let end_sec = end_day.checked_sub(1)?.checked_mul(per_day)?;
    let end_dt = calendar.local_date(end_sec);
    Some(ResolvedHoliday {
        name,
        start,
        end: (end_dt.year, end_dt.month, end_dt.day),
        start_day,
        end_day,
        days,
        note,
        is_builtin,
        recurring,
    })
}

impl Calendar {
    /// Every holiday or important date occurring in `year` (built-in holidays
    /// for real-world calendar systems unless `hide_builtin_holidays` is set,
    /// plus the calendar's own `[[holiday]]` entries), sorted chronologically.
    pub fn holidays_in_year(&self, year: i64) -> Vec<ResolvedHoliday> {
        let mut out = Vec::new();
        if !self.hide_builtin_holidays {
            out.extend(self.effective_system().builtin_holidays(self, year));
        }
        for h in &self.holidays {
            if let Some(target_year) = h.year
                && target_year != year
            {
                continue;
            }
            // Clamp day to month's length when a recurring date falls on a leap day
            // in a common year? No: skip if the month doesn't exist, or clamp day
            // only if the holiday isn't valid — actually skipping invalid dates in
            // non-leap years (e.g. Feb 29) is exact!
            if let Some(resolved) =
                resolve_holiday(self, h.name.clone(), (year, h.month, h.day), h.days, h.note.clone(), false, h.year.is_none())
            {
                out.push(resolved);
            }
        }
        out.sort_by_key(|h| (h.start_day, !h.is_builtin));
        out
    }

    /// Holidays or festivals covering `local_seconds` (seconds from this
    /// calendar's 1-01-01), including multi-day festivals that started near the
    /// end of the previous year.
    pub fn holidays_on(&self, local_seconds: i64) -> Vec<ResolvedHoliday> {
        let per_day = self.seconds_per_day().max(1);
        let local_day = local_seconds.div_euclid(per_day);
        let year = self.local_date(local_seconds).year;
        let mut out = Vec::new();
        for y in [year.saturating_sub(1), year] {
            for h in self.holidays_in_year(y) {
                if h.covers_day(local_day) {
                    out.push(h);
                }
            }
        }
        out
    }
}
