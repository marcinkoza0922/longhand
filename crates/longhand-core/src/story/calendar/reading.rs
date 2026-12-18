//! Reading dates as [`Calendars::format`] writes them, and as a writer would:
//! "14 Thaw 1182 AC, 18:00", "thaw 1182", "3 – 5 Thaw 1182 AC". The other
//! way to write a date, `1182-01-14T18:00`, is [`Date::parse`]'s.

use super::{Calendar, Calendars};
use crate::Slug;
use crate::num::LossyFrom;
use crate::story::time::{Date, parse_clock};

/// The fewest letters a month's name can be cut to: "Sep 1182".
const ABBREVIATION: usize = 3;

/// A date or a range, read from text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenDate {
    pub from: Date,
    /// The end of a range.
    pub to: Option<Date>,
    /// The calendar whose months or era it names, if it isn't the one asked
    /// for (the default, if none was).
    pub calendar: Option<Slug>,
}

/// One end of a range, or a date, as far as the text says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Parts {
    year: Option<i64>,
    month: Option<u32>,
    day: Option<u32>,
    /// A number alone: a day or a year, as the other end has it.
    number: Option<i64>,
    time: Option<(u32, u32, Option<u32>)>,
}

impl Calendars {
    /// Read a date written with a month's name or an era, in `calendar` (the
    /// default if `None`); without one given, in the first other calendar
    /// that has such a month or era. `None` if the text isn't such a date.
    /// Whether the month has that many days is found out on resolving it.
    pub fn read(&self, text: &str, calendar: Option<&Slug>) -> Option<WrittenDate> {
        let (shown, _) = self.lookup(calendar).ok()?;
        if let Some((from, to)) = shown.read(text) {
            return Some(WrittenDate { from, to, calendar: None });
        }
        if calendar.is_some() {
            return None;
        }
        self.iter().find_map(|(id, other)| {
            let (from, to) = other.read(text)?;
            Some(WrittenDate { from, to, calendar: Some(id.clone()) })
        })
    }

    /// Whether the text names a month of any calendar in full: a date that
    /// [`Self::read`] doesn't read for something else.
    pub fn names_month(&self, text: &str) -> bool {
        let words: Vec<&str> = text.split([' ', ',']).filter(|w| !w.is_empty()).collect();
        self.iter().any(|(_, calendar)| calendar.whole_month_in(&words, 1).is_some())
    }
}

impl Calendar {
    fn read(&self, text: &str) -> Option<(Date, Option<Date>)> {
        let Some((from, to)) = split_range(text) else {
            let parts = self.parts(text, None)?;
            // A year alone needs its era: without, it is `Date::parse`'s.
            return Some((date(parts)?, None));
        };
        let mut to = self.parts(to, None)?;
        let mut from = self.parts(from, to.year)?;
        if to == (Parts { time: to.time, ..Parts::default() }) {
            // "14 Thaw 1182 AC, 18:00 – 21:00".
            from.time?;
            to = Parts { time: to.time, ..from };
        }
        // "3 – 5 Thaw 1182 AC", "1181 – 1183 AC".
        if let Some(number) = from.number.take() {
            if to.day.is_some() {
                from.day = Some(u32::try_from(number).ok()?);
                from.month = to.month;
            } else if to.month.is_none() {
                from.year = Some(number);
            } else {
                return None;
            }
        }
        from.year = from.year.or(to.year);
        Some((date(from)?, Some(date(to)?)))
    }

    /// "14 Thaw 1182 AC, 18:00", or less of it.
    fn parts(&self, text: &str, hint_year: Option<i64>) -> Option<Parts> {
        let mut parts = Parts::default();
        let mut text = text.trim();
        let (before, last) = text.rsplit_once([' ', ',']).unwrap_or(("", text));
        if last.contains(':') {
            parts.time = Some(parse_clock(last).ok()?);
            text = before.trim().trim_end_matches(',').trim_end();
        }
        let (text, era) = match self.without_era(text) {
            Some(text) => (text, true),
            None => (text, false),
        };
        let words: Vec<&str> = text.split([' ', ',']).filter(|w| !w.is_empty()).collect();
        let guess_year = words.last().and_then(|w| w.parse::<i64>().ok()).or(hint_year).unwrap_or(1);
        let Some((number, at, len)) = self.month_in(&words, guess_year) else {
            return match words.as_slice() {
                [] if parts.time.is_some() && !era => Some(parts),
                [year] if era => Some(Parts { year: Some(year.parse().ok()?), ..parts }),
                [number] => Some(Parts { number: Some(whole(number)?), ..parts }),
                _ => None,
            };
        };
        parts.month = Some(number);
        let day = |word: &str| u32::try_from(whole(word)?).ok().filter(|day| (1..=self.longest_month()).contains(day));
        match (words.get(..at)?, words.get(at + len..)?) {
            ([], []) => {}
            ([], [year]) => parts.year = Some(year.parse().ok()?),
            ([first], []) => parts.day = Some(day(first)?),
            ([first], [year]) => (parts.day, parts.year) = (Some(day(first)?), Some(year.parse().ok()?)),
            // "Thaw 14, 1182".
            ([], [first, year]) => (parts.day, parts.year) = (Some(day(first)?), Some(year.parse().ok()?)),
            _ => return None,
        }
        Some(parts)
    }

    /// The text before the era at its end, if it ends with it.
    fn without_era<'a>(&self, text: &'a str) -> Option<&'a str> {
        let era = self.epoch_label.trim();
        let before = text.len().checked_sub(era.len()).filter(|_| !era.is_empty())?;
        let (year, end) = text.split_at_checked(before)?;
        (end.eq_ignore_ascii_case(era) && year.ends_with(' ')).then(|| year.trim_end())
    }

    /// The month with its name in full in `words`: its index, and the words
    /// its name is.
    fn whole_month_in(&self, words: &[&str], year: i64) -> Option<(usize, usize, usize)> {
        let months = self.months_of_year(year);
        let named = |name: &str| months.iter().position(|(m, _)| m.to_lowercase() == name);
        let longest = months.iter().map(|(m, _)| m.split_whitespace().count()).max()?;
        // The longest name first, for "High Summer" beside "Summer".
        (1..=longest).rev().find_map(|len| {
            words
                .windows(len)
                .enumerate()
                .find_map(|(at, words)| Some((named(&words.join(" ").to_lowercase())?, at, len)))
        })
    }

    /// The month named in `words`, its name in full or cut short: its
    /// number, and the words its name is.
    fn month_in(&self, words: &[&str], year: i64) -> Option<(u32, usize, usize)> {
        let (month, at, len) = self.whole_month_in(words, year).or_else(|| {
            let months = self.months_of_year(year);
            words.iter().enumerate().find_map(|(at, word)| {
                let word = word.trim_end_matches('.').to_lowercase();
                if word.chars().count() < ABBREVIATION || !word.chars().all(char::is_alphabetic) {
                    return None;
                }
                let mut found =
                    months.iter().enumerate().filter(|(_, (m, _))| m.to_lowercase().starts_with(&word));
                match (found.next(), found.next()) {
                    (Some((month, _)), None) => Some((month, at, 1)),
                    (None | Some(_), _) => None,
                }
            })
        })?;
        Some((u32::lossy_from(month + 1), at, len))
    }

    fn longest_month(&self) -> u32 {
        if self.is_real_world() {
            return 31;
        }
        let extra = self.leap.as_ref().map_or(0, |leap| leap.extra_days);
        self.months.iter().map(|m| m.days).max().unwrap_or(0).saturating_add(extra)
    }
}

/// The two ends of a range: "3 – 5 Thaw 1182 AC". A hyphen needs spaces
/// around it, since `-12` is a year.
fn split_range(text: &str) -> Option<(&str, &str)> {
    text.split_once('–').or_else(|| text.split_once(" - ")).or_else(|| text.split_once(" to "))
}

/// "14", "14th" or a year.
fn whole(word: &str) -> Option<i64> {
    let word = ["st", "nd", "rd", "th"].iter().find_map(|end| word.strip_suffix(end)).unwrap_or(word);
    word.parse().ok()
}

/// The date, if it says enough: a year, and nothing left out between it and
/// the rest.
fn date(parts: Parts) -> Option<Date> {
    let whole = parts.number.is_none() && (parts.time.is_none() || parts.day.is_some());
    whole.then_some(Date { year: parts.year?, month: parts.month, day: parts.day, time: parts.time })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::story::time::{DateText, TimeSpec};

    fn calendars() -> Calendars {
        let calder = "name = \"Calder\"\nepoch_label = \"AC\"\nhours_per_day = 30\n\
                      [[month]]\nname = \"Thaw\"\ndays = 30\n[[month]]\nname = \"High Summer\"\ndays = 31\n\
                      [[month]]\nname = \"Summer\"\ndays = 28\n[[month]]\nname = \"Seedfall\"\ndays = 40\n";
        let id = Slug::new("calder").unwrap();
        let all = BTreeMap::from([(id.clone(), Calendar::parse(calder).unwrap())]);
        Calendars::new(Some(&id), all).0
    }

    fn read(text: &str) -> Option<String> {
        let written = calendars().read(text, None)?;
        let to = written.to.map(|to| format!(" to {to}")).unwrap_or_default();
        let calendar = written.calendar.map(|id| format!(" in {id}")).unwrap_or_default();
        Some(format!("{}{to}{calendar}", written.from))
    }

    #[test]
    fn dates_with_the_months_names() {
        for (text, date) in [
            ("14 Thaw 1182 AC, 18:00", "1182-01-14T18:00"),
            ("14 thaw 1182", "1182-01-14"),
            ("14th Thaw, 1182 ac", "1182-01-14"),
            ("Thaw 14, 1182", "1182-01-14"),
            ("Seedfall 1182 AC", "1182-04"),
            ("3 High Summer -12 AC", "-12-02-03"),
            ("3 Summer 1182", "1182-03-03"),
            ("1182 AC", "1182"),
            ("40 seed. 1182 29:05:30", "1182-04-40T29:05:30"),
        ] {
            assert_eq!(read(text).as_deref(), Some(date), "{text}");
        }
        for text in [
            "14 Thaw",
            "1182",
            "Thaw 1182, 18:00",
            "soon",
            "",
            "41 Thaw 1182",
            "14 Frost 1182",
            "18:00",
            "AC",
            "su 1182",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn ranges() {
        for (text, range) in [
            ("3 – 5 Thaw 1182 AC", "1182-01-03 to 1182-01-05"),
            ("3 to 5 Thaw 1182", "1182-01-03 to 1182-01-05"),
            ("1181 – 1183 AC", "1181 to 1183"),
            ("Thaw - Seedfall 1182 AC", "1182-01 to 1182-04"),
            ("Seedfall 1181 – Thaw 1182 AC", "1181-04 to 1182-01"),
            ("30 Thaw – 2 High Summer 1182 AC", "1182-01-30 to 1182-02-02"),
            ("14 Thaw 1182 AC, 18:00 – 21:00", "1182-01-14T18:00 to 1182-01-14T21:00"),
            ("14 Thaw 1182 AC, 18:00 – 15 Thaw 1182 AC, 09:00", "1182-01-14T18:00 to 1182-01-15T09:00"),
        ] {
            assert_eq!(read(text).as_deref(), Some(range), "{text}");
        }
        assert_eq!(read("3 – Thaw 1182"), None);
        assert_eq!(read("Thaw 1182 – 21:00"), None);
    }

    #[test]
    fn another_calendars_months_are_that_calendars() {
        assert_eq!(read("14 March 1182").as_deref(), Some("1182-03-14 in gregorian"));
        assert_eq!(read("14 Sep 1182").as_deref(), Some("1182-09-14 in gregorian"));
        let gregorian = Slug::new("gregorian").unwrap();
        assert_eq!(calendars().read("14 Thaw 1182", Some(&gregorian)), None, "not where another was named");
    }

    #[test]
    fn reads_back_what_is_written() {
        let calendars = calendars();
        let spec = |at: &str, to: Option<&str>| match to {
            None => TimeSpec::at(at),
            Some(to) => {
                let date = |text: &str| Some(DateText(text.to_owned()));
                TimeSpec { from: date(at), to: date(to), ..TimeSpec::default() }
            }
        };
        for (at, to) in [
            ("1182", None),
            ("-3-02", None),
            ("1182-01-30", None),
            ("1182-04-40T29:59", None),
            ("1182-04-40T00:00:07", None),
            ("1181", Some("1183")),
            ("1181-04", Some("1182-01")),
            ("1182-01-03", Some("1182-03-05")),
            ("1181-01-03", Some("1182-03-05")),
            ("1182-01-03T05:00", Some("1182-01-03T06:30")),
            ("1182-01-03T05:00", Some("1182-01-04T06:30")),
        ] {
            let span = spec(at, to).resolve(&calendars, None).unwrap();
            let text = calendars.format(&span, None);
            let written = calendars.read(&text, None).unwrap_or_else(|| panic!("{text}"));
            let again = spec(&written.from.to_string(), written.to.map(|to| to.to_string()).as_deref());
            let read = again.resolve(&calendars, None).unwrap();
            assert_eq!((read.start, read.end), (span.start, span.end), "{text}");
        }
    }
}
