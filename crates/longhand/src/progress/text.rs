//! How Progress words its numbers: signed changes, plurals, dates,
//! durations, the summary lines and the streak.

use jiff::civil::Date;
use longhand_core::num::{LossyFrom as _, LossyInto as _};
use longhand_core::stats::{self, PACE_DAYS};

use crate::workspace::format_count;

/// `412`, `-30` → `−30`.
pub(super) fn signed(n: i64) -> String {
    if n < 0 { format!("−{}", format_count(n.unsigned_abs().lossy_into())) } else { format_count(n.lossy_into()) }
}

/// A word count kept as `u64`, as [`format_count`] writes it.
pub(super) fn format_u64(n: u64) -> String {
    format_count(n.lossy_into())
}

pub(super) fn plural(n: impl Into<i64>, one: &str, many: &str) -> String {
    let n = n.into();
    format!("{} {}", signed(n), if n == 1 { one } else { many })
}

/// `30 June 2027`.
pub fn long_date(date: Date) -> String {
    date.strftime("%-d %B %Y").to_string()
}

/// `Mon 14 Dec`.
pub fn short_date(date: Date) -> String {
    date.strftime("%a %-d %b").to_string()
}

/// `1 h 13 min`, `25 min`, `under a minute`.
pub fn duration(d: jiff::SignedDuration) -> String {
    let mins = d.as_secs().max(0) / 60;
    match (mins / 60, mins % 60) {
        (0, 0) => "under a minute".into(),
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// What the manuscript card says under the bar: words left, the deadline,
/// the projection. One line each.
pub fn summary_lines(p: &stats::Progress, projection: bool) -> Vec<String> {
    let mut lines = Vec::new();
    match (p.target, p.words_left) {
        (Some(target), Some(0)) => lines.push(format!("Target of {} words reached.", format_u64(target))),
        (Some(target), Some(left)) => {
            let percent = (f64::lossy_from(p.manuscript) / f64::lossy_from(target) * 100.).floor();
            lines.push(format!("{} words left ({percent}% written).", format_u64(left)))
        }
        _ if projection => lines.push("Set a manuscript target below to see the words left and a projected finish.".into()),
        _ => lines.push("Set a manuscript target below to see the words left.".into()),
    }
    match (&p.deadline, p.days_to_deadline, p.needed_per_day) {
        (Some(Err(e)), _, _) => lines.push(format!("Deadline: {e}.")),
        (Some(Ok(date)), Some(days), _) if days <= 0 => {
            lines.push(format!("The deadline, {}, has passed.", long_date(*date)))
        }
        (Some(Ok(date)), Some(days), Some(needed)) if p.words_left != Some(0) => lines.push(format!(
            "Deadline {}: {} to go, {} words a day needed.",
            long_date(*date),
            plural(days, "day", "days"),
            format_u64(needed)
        )),
        (Some(Ok(date)), Some(days), _) => {
            lines.push(format!("Deadline {}: {} to go.", long_date(*date), plural(days, "day", "days")))
        }
        _ => {}
    }
    if projection && p.words_left.is_some_and(|left| left > 0) {
        let pace: i64 = p.pace.round().lossy_into();
        lines.push(match p.projected_finish {
            Some(date) => format!(
                "At {} words a day (the last {PACE_DAYS} days), you'd finish on {}.",
                signed(pace),
                long_date(date)
            ),
            None => format!("No words written in the last {PACE_DAYS} days to project a finish from."),
        });
    }
    lines
}

/// The streak, as the view and `project_info` say it.
pub fn streak_text(streak: stats::Streak, daily: Option<u64>) -> String {
    let what = if daily.is_some() { "meeting the daily goal" } else { "writing" };
    match (streak.days, streak.includes_today) {
        (0, _) => format!("No streak yet: start one by {what} today."),
        (n, true) => format!("{} in a row {what}, today included.", plural(n, "day", "days")),
        (n, false) => format!("{} in a row {what}; today keeps it going.", plural(n, "day", "days")),
    }
}
