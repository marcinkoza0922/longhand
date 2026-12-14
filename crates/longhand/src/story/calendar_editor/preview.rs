//! What the calendar editor shows beside the text: what's wrong with it, or
//! the calendar in words (months, the leap rule, a year's and a day's
//! length, weekdays, and where it falls on the tick line).

use std::collections::BTreeMap;
use std::ops::Range;

use longhand_core::Slug;
use longhand_core::story::Calendars;
use longhand_core::story::calendar::{Calendar, DateTime, LeapRule};

/// Why a calendar's text isn't a calendar, and where, if the parser said.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub message: String,
    /// Byte range in the text.
    pub span: Option<Range<usize>>,
    /// 1-based line of the span's start.
    pub line: Option<usize>,
}

/// A valid calendar, described.
#[derive(Debug, Clone, PartialEq)]
pub struct Preview {
    pub name: String,
    /// Each month: name, days, and the days a leap year adds.
    pub months: Vec<(String, u32, u32)>,
    pub year: String,
    pub leap: Option<String>,
    pub day: String,
    pub weekdays: Option<String>,
    /// Where it falls on the tick line.
    pub placement: Vec<String>,
    /// Problems placing it (an epoch in a calendar that doesn't exist, a
    /// cycle): it's saved, but these are reported.
    pub warnings: Vec<String>,
}

/// The calendar `id` with the text `text`, among `others` (the project's
/// other calendars) with `default` as the default calendar.
pub fn preview(
    id: &Slug,
    text: &str,
    others: &BTreeMap<Slug, Calendar>,
    default: Option<&Slug>,
) -> Result<Preview, Problem> {
    let calendar = Calendar::parse(text).map_err(|message| problem(text, message))?;
    let mut all = others.clone();
    all.insert(id.clone(), calendar.clone());
    let (calendars, problems) = Calendars::new(default, all);
    let warnings = problems.into_iter().filter(|(c, _)| c == id).map(|(_, m)| m).collect();

    let leap_days = calendar.leap.as_ref().map_or(0, |l| l.extra_days);
    let months = (calendar.months.iter())
        .map(|m| {
            let leap = calendar.leap.as_ref().filter(|l| l.month == m.name).map_or(0, |l| l.extra_days);
            (m.name.clone(), m.days, leap)
        })
        .collect();
    let common: u32 = calendar.months.iter().map(|m| m.days).sum();
    let count = calendar.months.len();
    let mut year = format!("A year has {count} {} and {common} days", plural(count, "month", "months"));
    if calendar.leap.is_some() && leap_days > 0 {
        year.push_str(&format!(", {} in a leap year", common + leap_days));
    }
    year.push('.');
    let leap = calendar.leap.as_ref().map(leap_words);
    let hours = calendar.hours_per_day;
    let day = format!("A day has {hours} {} of 60 minutes.", plural(hours, "hour", "hours"));
    let weekdays = (!calendar.weekdays.is_empty()).then(|| {
        let first = (calendar.first_weekday.clone())
            .or_else(|| calendar.weekdays.first().cloned())
            .unwrap_or_default();
        format!(
            "A week has {} days: {}. The first day of year 1 is a {first}.",
            calendar.weekdays.len(),
            calendar.weekdays.join(", ")
        )
    });

    // Where it falls on the tick line.
    let placed = calendars.get(id).expect("just added");
    let offset = calendars.offset(id).unwrap_or(0);
    let default_id = calendars.default_id().clone();
    let default_calendar = calendars.default_calendar();
    let mut placement = Vec::new();
    if &default_id == id {
        placement.push(
            "It's the default calendar: dates are shown in it, and the story's time line starts at its 1-01-01.".into(),
        );
        for (other_id, other) in calendars.iter().filter(|(other, _)| *other != id) {
            let start = date_text(other, &calendars.date_at(0, Some(other_id)));
            placement.push(format!("Its 1-01-01 is {start} in {}.", other.name));
        }
    } else {
        let start = date_text(default_calendar, &calendars.date_at(offset, Some(&default_id)));
        placement
            .push(format!("Its first day, 1-01-01, is {start} in {}, the default calendar.", default_calendar.name));
        let zero = date_text(placed, &calendars.date_at(0, Some(id)));
        let weekday = placed.weekday(-offset).map(|w| format!(", a {w}")).unwrap_or_default();
        placement.push(format!(
            "The default calendar's 1-01-01 (where the time line starts) is {zero}{weekday} in this one."
        ));
    }
    Ok(Preview { name: calendar.name.clone(), months, year, leap, day, weekdays, placement, warnings })
}

/// A parse error, with where it is if the TOML parser knows.
fn problem(text: &str, message: String) -> Problem {
    let span = match toml::from_str::<Calendar>(text) {
        Err(error) => error.span(),
        Ok(_) => None,
    };
    // Count newlines in bytes, so a span start inside a character can't panic.
    let line = span.as_ref().map(|s| text.bytes().take(s.start).filter(|&b| b == b'\n').count() + 1);
    Problem { message, span, line }
}

/// "Years divisible by 4 are leap years, except those divisible by 100,
/// unless divisible by 400; Deepwinter then has 1 more day."
fn leap_words(leap: &LeapRule) -> String {
    let mut words = match leap.every {
        1 => "Every year is a leap year".to_owned(),
        n => format!("Years divisible by {n} are leap years"),
    };
    if let Some(except) = leap.except_every {
        words.push_str(&format!(", except those divisible by {except}"));
        if let Some(but) = leap.but_every {
            words.push_str(&format!(", unless divisible by {but}"));
        }
    }
    let days = plural(leap.extra_days, "day", "days");
    words.push_str(&format!("; {} then has {} more {days}.", leap.month, leap.extra_days));
    words
}

/// "14 Thaw 1182 AC".
fn date_text(calendar: &Calendar, date: &DateTime) -> String {
    let index = usize::try_from(date.month).ok().and_then(|m| m.checked_sub(1));
    let month = index.and_then(|i| calendar.months.get(i)).map_or("", |m| m.name.as_str());
    match calendar.epoch_label.as_str() {
        "" => format!("{} {month} {}", date.day, date.year),
        label => format!("{} {month} {} {label}", date.day, date.year),
    }
}

fn plural<N: PartialEq + From<u8>>(n: N, one: &'static str, many: &'static str) -> &'static str {
    if n == N::from(1) { one } else { many }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use longhand_core::Slug;
    use longhand_core::story::calendar::GREGORIAN_TOML;

    use super::preview;

    const CALDER: &str = r#"
name = "Calder Reckoning"
epoch_label = "AC"
weekdays = ["Firstday", "Tideday", "Midweek", "Marketday", "Restday"]
first_weekday = "Tideday"
epoch = { at = "803-03-21", calendar = "gregorian" }

[[month]]
name = "Thaw"
days = 30

[[month]]
name = "Deepwinter"
days = 335

[leap]
every = 4
except_every = 100
but_every = 400
month = "Deepwinter"
"#;

    fn slug(s: &str) -> Slug {
        Slug::new(s).unwrap()
    }

    #[test]
    fn a_calendar_in_words() {
        let p = preview(&slug("calder"), CALDER, &BTreeMap::new(), None).unwrap();
        assert_eq!(p.name, "Calder Reckoning");
        assert_eq!(p.months, vec![("Thaw".into(), 30, 0), ("Deepwinter".into(), 335, 1)]);
        assert_eq!(p.year, "A year has 2 months and 365 days, 366 in a leap year.");
        assert_eq!(
            p.leap.as_deref(),
            Some(
                "Years divisible by 4 are leap years, except those divisible by 100, unless divisible by 400; \
                 Deepwinter then has 1 more day."
            )
        );
        assert_eq!(p.day, "A day has 24 hours of 60 minutes.");
        assert!(p.weekdays.as_deref().unwrap().contains("A week has 5 days: Firstday, Tideday"));
        assert!(p.weekdays.as_deref().unwrap().ends_with("year 1 is a Tideday."));
        assert_eq!(p.placement[0], "Its first day, 1-01-01, is 21 March 803 in Gregorian, the default calendar.");
        assert!(
            p.placement[1].starts_with("The default calendar's 1-01-01 (where the time line starts) is "),
            "{:?}",
            p.placement
        );
        assert!(p.placement[1].contains(" -802 AC"), "{:?}", p.placement);
        assert!(p.warnings.is_empty());
    }

    #[test]
    fn the_default_calendar_and_gregorian() {
        let p = preview(&slug("calder"), CALDER, &BTreeMap::new(), Some(&slug("calder"))).unwrap();
        assert!(p.placement[0].starts_with("It's the default calendar"));
        assert_eq!(p.placement[1], "Its 1-01-01 is 21 March 803 in Gregorian.");
        let g = preview(&slug("gregorian"), GREGORIAN_TOML, &BTreeMap::new(), None).unwrap();
        assert_eq!(g.year, "A year has 12 months and 365 days, 366 in a leap year.");
        assert!(g.placement[0].starts_with("It's the default calendar"));
    }

    #[test]
    fn problems_say_where() {
        let text = "name = \"X\"\n\n[[month]]\nname = \"A\"\ndays = \"thirty\"\n";
        let problem = preview(&slug("x"), text, &BTreeMap::new(), None).unwrap_err();
        assert_eq!(problem.line, Some(5), "{problem:?}");
        assert!(problem.message.contains("days"), "{}", problem.message);

        // Checks beyond the format have no place.
        let problem = preview(&slug("x"), "name = \"X\"\nmonth = []\n", &BTreeMap::new(), None).unwrap_err();
        assert!(problem.message.contains("no months"), "{}", problem.message);
        assert_eq!(problem.line, None);

        // An epoch in a calendar that isn't there is saved, with a warning.
        let text = "name = \"X\"\nepoch = { at = \"1\", calendar = \"nowhere\" }\n[[month]]\nname = \"A\"\ndays = 3\n";
        let p = preview(&slug("x"), text, &BTreeMap::new(), None).unwrap();
        assert!(p.warnings[0].contains("nowhere"), "{:?}", p.warnings);
    }
}
