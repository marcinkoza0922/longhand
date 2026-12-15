//! Where the axis to scale is labelled: at whole years, months, days or
//! hours of the default calendar, the finest unit whose labels are far
//! enough apart at the zoom, in each stretch of the axis that is in sight.

use gpui_kit::SharedString;
use longhand_core::num::LossyFrom as _;
use longhand_core::story::time::Precision;
use longhand_core::story::{Calendar, Calendars, Date, Span};

use super::headers::label_width;
use super::layout::Axis;

/// The least space between two labels of years or hours.
const MIN_GAP: f32 = 96.;
/// The least space between two labels of months or days, which are longer.
const MIN_GAP_LONG: f32 = 120.;
/// The most ticks one stretch gives, whatever the unit.
const MAX_TICKS: usize = 400;

/// A label on the axis, at a content x.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Tick {
    pub(super) x: f32,
    pub(super) label: SharedString,
}

/// What the axis is labelled in: every so many hours, days, months or years.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    Hours(u32),
    Days(u32),
    Months(u32),
    Years(i64),
}

/// The finest unit whose labels are far enough apart at a scale (pixels
/// per second), in a calendar.
pub(super) fn unit(calendar: &Calendar, scale: f64) -> Unit {
    let day = f64::lossy_from(calendar.seconds_per_day().max(1));
    let year = calendar.average_year_days() * day;
    let month = year / f64::lossy_from(calendar.months.len().max(1));
    let px = |seconds: f64| f32::lossy_from(seconds * scale);
    let hours = [1, 2, 3, 6, 12].into_iter().filter(|h| *h < calendar.hours_per_day).map(Unit::Hours);
    let days = [1, 2, 5, 10].into_iter().map(Unit::Days);
    let months = [1, 2, 3, 6].into_iter().filter(|m| usize::lossy_from(*m) < calendar.months.len()).map(Unit::Months);
    let years = (0..7).flat_map(|p| [1, 2, 5].map(|m| Unit::Years(m * 10_i64.pow(p))));
    hours
        .chain(days)
        .chain(months)
        .chain(years)
        .find(|unit| match *unit {
            Unit::Hours(n) => px(3600. * f64::from(n)) >= MIN_GAP,
            Unit::Days(n) => px(day * f64::from(n)) >= MIN_GAP_LONG,
            Unit::Months(n) => px(month * f64::from(n)) >= MIN_GAP_LONG,
            Unit::Years(n) => px(year * f64::lossy_from(n)) >= MIN_GAP,
        })
        .unwrap_or(Unit::Years(10_000_000))
}

/// The labels in sight (content x from `from` to `to`), left to right.
pub(super) fn ticks(axis: &Axis, calendars: &Calendars, from: f32, to: f32) -> Vec<Tick> {
    let calendar = calendars.default_calendar();
    let offset = calendars.offset(calendars.default_id()).unwrap_or(0);
    let unit = unit(calendar, axis.scale);
    let mut out = Vec::new();
    for stretch in &axis.stretches {
        let (x0, x1) = (stretch.x.max(from), axis.end_x(stretch).min(to));
        if x0 > x1 {
            continue;
        }
        let (t0, t1) = (i64::lossy_from(axis.tick_at(x0).floor()), i64::lossy_from(axis.tick_at(x1).ceil()));
        for (tick, label) in starts(calendar, offset, unit, t0, t1) {
            let label = match label {
                Some(label) => label,
                None => calendars.format(&tick, None),
            };
            let x = axis.x_of(f64::lossy_from(tick.start));
            // A label that would run into the one before it is left out
            // (the hours after a day's long label).
            if out.last().is_some_and(|last: &Tick| x < last.x + label_width(&last.label)) {
                continue;
            }
            out.push(Tick { x, label: label.into() });
        }
    }
    out
}

/// The label for the unit the content x falls in, for the label pinned at
/// the axis's left edge: the year, month or day (also when the axis is in
/// hours).
pub(super) fn current(axis: &Axis, calendars: &Calendars, x: f32) -> Option<SharedString> {
    let calendar = calendars.default_calendar();
    let offset = calendars.offset(calendars.default_id()).unwrap_or(0);
    let tick = i64::lossy_from(axis.tick_at(x).floor());
    let d = calendar.local_date(tick.saturating_sub(offset));
    let span = |year: i64, month: Option<u32>, day: Option<u32>| {
        calendar.local_span(&Date { year, month, day, time: None }).ok().map(|s| s.shifted(offset))
    };
    let span = match unit(calendar, axis.scale) {
        Unit::Years(step) => span(d.year.div_euclid(step) * step, None, None)?,
        Unit::Months(step) => span(d.year, Some((d.month - 1) / step * step + 1), None)?,
        Unit::Days(step) => span(d.year, Some(d.month), Some((d.day - 1) / step * step + 1))?,
        // Hours are labelled on the axis; the left edge says which day.
        Unit::Hours(_) => span(d.year, Some(d.month), Some(d.day))?,
    };
    Some(calendars.format(&span, None).into())
}

/// The starts of a unit from tick `t0` to `t1`, each with its span (to
/// format) or its own label (an hour of the day).
fn starts(calendar: &Calendar, offset: i64, unit: Unit, t0: i64, t1: i64) -> Vec<(Span, Option<String>)> {
    let local = |t: i64| t.saturating_sub(offset);
    let span = |date: Date| calendar.local_span(&date).ok().map(|s| s.shifted(offset));
    let date = |year: i64, month: Option<u32>, day: Option<u32>| Date { year, month, day, time: None };
    let start = calendar.local_date(local(t0));
    let mut out = Vec::new();
    match unit {
        Unit::Years(step) => {
            let mut year = start.year.div_euclid(step) * step;
            while out.len() < MAX_TICKS {
                let Some(s) = span(date(year, None, None)) else { break };
                if s.start > t1 {
                    break;
                }
                if s.start >= t0 {
                    out.push((s, None));
                }
                year += step;
            }
        }
        Unit::Months(step) => {
            let count = u32::try_from(calendar.months.len()).unwrap_or(u32::MAX).max(1);
            let (mut year, mut month) = (start.year, start.month);
            for _ in 0..MAX_TICKS * usize::lossy_from(step) {
                let Some(s) = span(date(year, Some(month), None)) else { break };
                if s.start > t1 {
                    break;
                }
                if s.start >= t0 && (month - 1) % step == 0 {
                    out.push((s, None));
                }
                (year, month) = if month >= count { (year + 1, 1) } else { (year, month + 1) };
            }
        }
        Unit::Days(step) => {
            let (mut year, mut month, mut day) = (start.year, start.month, start.day);
            for _ in 0..MAX_TICKS * usize::lossy_from(step) {
                let Some(s) = span(date(year, Some(month), Some(day))) else { break };
                if s.start > t1 {
                    break;
                }
                if s.start >= t0 && (day - 1) % step == 0 {
                    out.push((s, None));
                }
                (year, month, day) = next_day(calendar, year, month, day);
            }
        }
        Unit::Hours(step) => {
            let day = span(date(start.year, Some(start.month), Some(start.day)));
            let mut tick = day.map_or(t0, |d| d.start);
            let per_day = calendar.hours_per_day.max(1);
            let mut hour = 0;
            for _ in 0..MAX_TICKS * usize::lossy_from(step) {
                if tick > t1 {
                    break;
                }
                if tick >= t0 && hour % step == 0 {
                    let label = (hour != 0).then(|| format!("{hour:02}:00"));
                    let unit_span = if hour == 0 {
                        Span { start: tick, end: tick + calendar.seconds_per_day(), precision: Precision::Day }
                    } else {
                        Span::instant(tick, Precision::Day)
                    };
                    out.push((unit_span, label));
                }
                tick += 3600;
                hour = (hour + 1) % per_day;
            }
        }
    }
    out
}

/// The day after a date.
fn next_day(calendar: &Calendar, year: i64, month: u32, day: u32) -> (i64, u32, u32) {
    let count = u32::try_from(calendar.months.len()).unwrap_or(u32::MAX).max(1);
    if day < calendar.days_in_month(year, month) {
        (year, month, day + 1)
    } else if month < count {
        (year, month + 1, 1)
    } else {
        (year + 1, 1, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::story::thread_graph::layout::axis::Axis;

    fn gregorian() -> Calendars {
        Calendars::default()
    }

    #[test]
    fn the_unit_is_the_finest_whose_labels_fit() {
        let calendars = gregorian();
        let c = calendars.default_calendar();
        assert_eq!(unit(c, 400. / 3600.), Unit::Hours(1));
        assert_eq!(unit(c, 200. / 86_400.), Unit::Hours(12));
        assert_eq!(unit(c, 150. / 86_400.), Unit::Days(1));
        assert_eq!(unit(c, 50. / 86_400.), Unit::Days(5));
        assert_eq!(unit(c, 200. / (30. * 86_400.)), Unit::Months(1));
        assert_eq!(unit(c, 200. / (365. * 86_400.)), Unit::Years(1));
        assert_eq!(unit(c, 200. / (365. * 86_400. * 30.)), Unit::Years(20));
    }

    #[test]
    fn ticks_fall_on_whole_units_in_sight() {
        let calendars = gregorian();
        let year = |y: &str| calendars.span(y, None).unwrap().start;
        let spans: Vec<(i64, i64)> = (1180..=1185).map(|y| (year(&y.to_string()), year(&y.to_string()))).collect();
        let axis = Axis::new(&spans, 200. / (365. * 86_400.), 28., 184.);
        let ticks = ticks(&axis, &calendars, 0., 10_000.);
        let labels: Vec<&str> = ticks.iter().map(|t| t.label.as_ref()).collect();
        assert_eq!(labels, ["1180", "1181", "1182", "1183", "1184", "1185"]);
        assert_eq!(ticks[0].x, 28.);
        assert!(ticks.windows(2).all(|w| w[0].x < w[1].x));

        // Only what is in sight.
        let some = super::ticks(&axis, &calendars, 300., 700.);
        assert!(!some.is_empty() && some.iter().all(|t| t.x >= 300. && t.x <= 700.), "{some:?}");

        // Hours: the time of day, and the day itself at midnight.
        let day = calendars.span("1182-03-14", None).unwrap();
        let axis = Axis::new(&[(day.start, day.end)], 400. / 3600., 0., 184.);
        let ticks = super::ticks(&axis, &calendars, 0., 3. * 400.);
        let labels: Vec<&str> = ticks.iter().map(|t| t.label.as_ref()).collect();
        assert_eq!(labels.get(1..4), Some(&["01:00", "02:00", "03:00"][..]));
        assert!(labels[0].contains("1182"), "{labels:?}");
    }
}
