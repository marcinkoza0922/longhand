//! Calendar arithmetic: leap years, days in years and months, and turning
//! a date into seconds from the calendar's own 1-01-01 and back.

use super::{Calendar, DateTime, Month, counted};
use crate::num::LossyFrom;
use crate::story::time::{Date, Span};

impl Calendar {
    pub fn is_leap(&self, year: i64) -> bool {
        let Some(leap) = &self.leap else { return false };
        let divides = |n: u32| n != 0 && year.rem_euclid(i64::from(n)) == 0;
        divides(leap.every) && !(leap.except_every.is_some_and(divides) && !leap.but_every.is_some_and(divides))
    }

    pub fn days_in_year(&self, year: i64) -> i64 {
        self.common_year_days() + if self.is_leap(year) { self.leap_days() } else { 0 }
    }

    /// Days in a month (1-based) of a year, leap days included.
    pub fn days_in_month(&self, year: i64, month: u32) -> u32 {
        let Some(m) = self.month(month) else { return 0 };
        let leap = self.leap.as_ref().filter(|leap| leap.month == m.name && self.is_leap(year));
        m.days + leap.map_or(0, |leap| leap.extra_days)
    }

    /// A month by its 1-based number.
    pub(super) fn month(&self, month: u32) -> Option<&Month> {
        self.months.get(usize::try_from(month.checked_sub(1)?).ok()?)
    }

    pub fn seconds_per_day(&self) -> i64 {
        i64::from(self.hours_per_day) * 3600
    }

    /// The span of a date in this calendar, in seconds from this
    /// calendar's own 1-01-01: the whole year, month or day, or an
    /// instant. Fails if the month, day or time doesn't exist.
    pub fn local_span(&self, date: &Date) -> Result<Span, String> {
        let year = i128::from(date.year);
        let year_start = self.days_before_year(year);
        let (start_day, end_day) = match date.month {
            None => (year_start, self.days_before_year(year + 1)),
            Some(month) => {
                let Some(m) = self.month(month) else {
                    let count = counted(i64::lossy_from(self.months.len()), "month");
                    return Err(format!("{} has {count}, so there is no month {month}.", self.name));
                };
                let month_start =
                    year_start + (1..month).map(|m| i128::from(self.days_in_month(date.year, m))).sum::<i128>();
                let month_days = self.days_in_month(date.year, month);
                match date.day {
                    None => (month_start, month_start + i128::from(month_days)),
                    Some(day) => {
                        if day == 0 || day > month_days {
                            let name = &m.name;
                            let count = counted(i64::from(month_days), "day");
                            return Err(format!("{name} {} has {count}, so there is no day {day}.", date.year));
                        }
                        let day = month_start + i128::from(day) - 1;
                        (day, day + 1)
                    }
                }
            }
        };
        let per_day = i128::from(self.seconds_per_day().max(1));
        let (start, end) = match date.time {
            None => (start_day * per_day, end_day * per_day),
            Some((hour, minute, second)) => {
                let second = second.unwrap_or(0);
                if hour >= self.hours_per_day {
                    return Err(format!(
                        "A day has {} (00 to {:02}), so there is no hour {hour}.",
                        counted(i64::from(self.hours_per_day), "hour"),
                        self.hours_per_day.saturating_sub(1)
                    ));
                }
                if minute >= 60 || second >= 60 {
                    return Err("Minutes and seconds go from 00 to 59.".into());
                }
                let tick = start_day * per_day + i128::from(hour * 3600 + minute * 60 + second);
                (tick, tick)
            }
        };
        let tick = |t: i128| i64::try_from(t).map_err(|_| format!("{date} is too far from the year 1 to place."));
        Ok(Span { start: tick(start)?, end: tick(end)?, precision: date.precision() })
    }

    /// The date at a number of seconds from this calendar's own 1-01-01.
    pub fn local_date(&self, seconds: i64) -> DateTime {
        let per_day = self.seconds_per_day().max(1);
        let days = i128::from(seconds.div_euclid(per_day));
        let rest = seconds.rem_euclid(per_day);
        let year = self.year_of_day(days);
        let year64 = i64::lossy_from(year);
        let mut day_of_year = days - self.days_before_year(year);
        let months = u32::lossy_from(self.months.len());
        let mut month = 1;
        while month < months {
            let days = i128::from(self.days_in_month(year64, month));
            if day_of_year < days {
                break;
            }
            day_of_year -= days;
            month += 1;
        }
        DateTime {
            year: year64,
            month,
            day: u32::lossy_from(day_of_year + 1),
            hour: u32::lossy_from(rest / 3600),
            minute: u32::lossy_from(rest % 3600 / 60),
            second: u32::lossy_from(rest % 60),
        }
    }

    /// The weekday's name at that many seconds from 1-01-01, if the
    /// calendar has weekdays.
    pub fn weekday(&self, seconds: i64) -> Option<&str> {
        if self.weekdays.is_empty() {
            return None;
        }
        let first = self.first_weekday.as_ref().and_then(|f| self.weekdays.iter().position(|w| w == f)).unwrap_or(0);
        let count = i64::lossy_from(self.weekdays.len());
        let days = seconds.div_euclid(self.seconds_per_day().max(1));
        let index = (usize::lossy_from(days.rem_euclid(count)) + first) % self.weekdays.len();
        self.weekdays.get(index).map(String::as_str)
    }

    /// The 1-based number of the month with this name.
    pub fn month_number(&self, name: &str) -> Option<u32> {
        self.months.iter().position(|m| m.name == name).and_then(|i| u32::try_from(i + 1).ok())
    }

    /// The days of a year that isn't a leap year.
    fn common_year_days(&self) -> i64 {
        self.months.iter().map(|m| i64::from(m.days)).sum()
    }

    /// The days a leap year adds (0 if the leap month doesn't exist).
    fn leap_days(&self) -> i64 {
        match &self.leap {
            Some(leap) if self.month_number(&leap.month).is_some() => i64::from(leap.extra_days),
            _ => 0,
        }
    }

    /// The number of leap years in `1..=x`, extended to every `x` by floor
    /// division, so that the leap years in `a..b` number
    /// `leap_years_through(b - 1) - leap_years_through(a - 1)`. Counted in
    /// closed form (inclusion–exclusion over the rule's divisors), so far
    /// years cost no more than near ones.
    fn leap_years_through(&self, x: i128) -> i128 {
        let Some(leap) = self.leap.as_ref().filter(|leap| leap.every > 0) else { return 0 };
        let every = i128::from(leap.every);
        let mut count = x.div_euclid(every);
        if let Some(except) = leap.except_every.filter(|&n| n > 0) {
            let both = lcm(every, i128::from(except));
            count -= x.div_euclid(both);
            if let Some(but) = leap.but_every.filter(|&n| n > 0) {
                count += x.div_euclid(lcm(both, i128::from(but)));
            }
        }
        count
    }

    /// Days from 1-01-01 to the start of a year (negative before year 1).
    fn days_before_year(&self, year: i128) -> i128 {
        (year - 1) * i128::from(self.common_year_days())
            + i128::from(self.leap_days()) * self.leap_years_through(year - 1)
    }

    /// The average length of a year in days, over the leap rule's cycle.
    pub(super) fn average_year_days(&self) -> f64 {
        let mut leap_share = 0.0;
        if let Some(leap) = self.leap.as_ref().filter(|leap| leap.every > 0) {
            let every = i128::from(leap.every);
            leap_share = 1.0 / f64::lossy_from(every);
            if let Some(except) = leap.except_every.filter(|&n| n > 0) {
                let both = lcm(every, i128::from(except));
                leap_share -= 1.0 / f64::lossy_from(both);
                if let Some(but) = leap.but_every.filter(|&n| n > 0) {
                    leap_share += 1.0 / f64::lossy_from(lcm(both, i128::from(but)));
                }
            }
        }
        (f64::lossy_from(self.common_year_days()) + f64::lossy_from(self.leap_days()) * leap_share).max(1.0)
    }

    /// The year that day number `day` (0 = 1-01-01) falls in: estimated
    /// from the average year, then corrected by a step or two.
    fn year_of_day(&self, day: i128) -> i128 {
        let mut year = i128::lossy_from((f64::lossy_from(day) / self.average_year_days()).floor()) + 1;
        while self.days_before_year(year) > day {
            year -= 1;
        }
        while self.days_before_year(year + 1) <= day {
            year += 1;
        }
        year
    }
}

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn lcm(a: i128, b: i128) -> i128 {
    a / gcd(a, b) * b
}
