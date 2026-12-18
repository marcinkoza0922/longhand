//! What the calendar editor shows beside the controls/text: what's wrong with
//! it, or the calendar in words (system, months for a sample year, leap rule,
//! day length, weekdays, timeline placement, synced calendars, and live date
//! conversion across synced calendars).

use std::collections::BTreeMap;
use std::ops::Range;

use longhand_core::Slug;
use longhand_core::story::calendar::{Calendar, CalendarSystem, DateTime, LeapRule, ResolvedHoliday};
use longhand_core::story::time::Date;
use longhand_core::story::Calendars;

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
    pub system: CalendarSystem,
    /// Sample year used for displaying year-dependent month layouts.
    pub sample_year: i64,
    /// Optional contextual subtitle for `sample_year` (e.g. Chinese sexagenary cycle).
    pub year_subtitle: Option<String>,
    /// Each month: name, days, and the days a leap year adds (for custom calendars).
    pub months: Vec<(String, u32, u32)>,
    pub year: String,
    pub leap: Option<String>,
    pub day: String,
    pub weekdays: Option<String>,
    /// Where it falls on the tick line.
    pub placement: Vec<String>,
    /// Problems placing it (an epoch in a calendar that doesn't exist,
    /// day-length mismatch, a cycle): it's saved, but these are reported.
    pub warnings: Vec<String>,
    /// The resolved set of calendars, for live date conversion and holiday lookup.
    pub calendars: Calendars,
}

/// Live conversion of one date in the open calendar into all synced calendars.
#[derive(Debug, Clone, PartialEq)]
pub struct Conversion {
    /// Formatted date in this calendar (e.g. `"15 8th Month 1000"`).
    pub formatted: String,
    pub weekday: Option<String>,
    pub year_subtitle: Option<String>,
    /// Equivalent dates in every synced calendar: `(calendar_name, formatted_date, weekday)`.
    pub equivalents: Vec<(String, String, Option<String>)>,
    /// Holidays/festivals falling on this date in this calendar.
    pub holidays: Vec<ResolvedHoliday>,
}

/// Sensible default sample year for a calendar system.
pub fn default_sample_year(system: CalendarSystem) -> i64 {
    match system {
        CalendarSystem::Custom => 1,
        CalendarSystem::Gregorian | CalendarSystem::Julian | CalendarSystem::Chinese => 2024,
        CalendarSystem::Hebrew => 5785,
        CalendarSystem::Islamic => 1446,
        CalendarSystem::Persian => 1403,
        CalendarSystem::FrenchRepublican => 8,
    }
}

/// The calendar `id` with the text `text`, among `others` (the project's
/// other calendars) with `default` as the default calendar.
pub fn preview(
    id: &Slug,
    text: &str,
    others: &BTreeMap<Slug, Calendar>,
    default: Option<&Slug>,
) -> Result<Preview, Problem> {
    preview_for_year(id, text, others, default, None)
}

/// Same as [`preview`], using `sample_year` for year-dependent month tables.
pub fn preview_for_year(
    id: &Slug,
    text: &str,
    others: &BTreeMap<Slug, Calendar>,
    default: Option<&Slug>,
    sample_year: Option<i64>,
) -> Result<Preview, Problem> {
    let mut calendar = Calendar::parse(text).map_err(|message| problem(text, message))?;
    calendar.id = Some(id.clone());
    let mut all = others.clone();
    all.insert(id.clone(), calendar.clone());
    let (calendars, problems) = Calendars::new(default, all);
    let warnings = problems.into_iter().filter(|(c, _)| c == id).map(|(_, m)| m).collect();

    let placed = calendars.get(id).expect("just added");
    let sys = placed.effective_system();
    let sample_year = sample_year.unwrap_or_else(|| default_sample_year(sys));
    let year_subtitle = placed.year_subtitle(sample_year);

    let (months, year, leap) = if sys == CalendarSystem::Custom {
        let leap_days = placed.leap.as_ref().map_or(0, |l| l.extra_days);
        let months: Vec<(String, u32, u32)> = (placed.months.iter())
            .map(|m| {
                let leap = placed.leap.as_ref().filter(|l| l.month == m.name).map_or(0, |l| l.extra_days);
                (m.name.clone(), m.days, leap)
            })
            .collect();
        let common: u32 = placed.months.iter().map(|m| m.days).sum();
        let count = placed.months.len();
        let mut year = format!("A year has {count} {} and {common} days", plural(count, "month", "months"));
        if placed.leap.is_some() && leap_days > 0 {
            year.push_str(&format!(", {} in a leap year", common + leap_days));
        }
        year.push('.');
        let leap = placed.leap.as_ref().map(leap_words);
        (months, year, leap)
    } else {
        let year_months = placed.months_of_year(sample_year);
        let total_days: u32 = year_months.iter().map(|(_, d)| *d).sum();
        let count = year_months.len();
        let months: Vec<(String, u32, u32)> = year_months.into_iter().map(|(n, d)| (n, d, 0)).collect();
        let year = match sys {
            CalendarSystem::Gregorian => "A year has 12 months and 365 days, 366 in a leap year.".into(),
            CalendarSystem::Julian => "A year has 12 months and 365 days, 366 every 4th year.".into(),
            CalendarSystem::Chinese => {
                format!("Year {sample_year} has {count} lunar months and {total_days} days (12 or 13 months/year).")
            }
            CalendarSystem::Hebrew => {
                format!("Year {sample_year} has {count} lunar months and {total_days} days (353–355 or 383–385 days).")
            }
            CalendarSystem::Islamic => "A lunar year has 12 months and 354 days, 355 in leap years (30-year cycle).".into(),
            CalendarSystem::Persian => "A solar year has 12 months and 365 days, 366 in leap years (starts at Nowruz).".into(),
            CalendarSystem::FrenchRepublican => {
                "A year has 12 months of 30 days plus 5 Sansculottides (6 in leap years).".into()
            }
            CalendarSystem::Custom => String::new(),
        };
        (months, year, None)
    };

    let hours = placed.hours_per_day;
    let day = format!("A day has {hours} {} of 60 minutes.", plural(hours, "hour", "hours"));
    let weekdays_list = placed.effective_weekdays();
    let weekdays = (!weekdays_list.is_empty()).then(|| {
        if sys.is_real_world() && placed.weekdays.is_empty() {
            format!("A week has {} days: {}.", weekdays_list.len(), weekdays_list.join(", "))
        } else {
            let first = (placed.first_weekday.clone())
                .or_else(|| placed.weekdays.first().cloned())
                .unwrap_or_default();
            format!(
                "A week has {} days: {}. The first day of year 1 is a {first}.",
                placed.weekdays.len(),
                placed.weekdays.join(", ")
            )
        }
    });

    // Where it falls on the tick line.
    let offset = calendars.offset(id).unwrap_or(0);
    let default_id = calendars.default_id().clone();
    let default_calendar = calendars.default_calendar();
    let mut placement = Vec::new();
    if &default_id == id {
        placement.push(
            "It's the default calendar: dates are shown in it, and the story's time line starts at its 1-01-01.".into(),
        );
        for (other_id, other) in calendars.synced_with(id) {
            let start = date_text(other, &calendars.date_at(0, Some(other_id)));
            placement.push(format!("Its 1-01-01 is {start} in {}.", other.name));
        }
    } else if calendars.are_synced(id, &default_id) {
        let start = date_text(default_calendar, &calendars.date_at(offset, Some(&default_id)));
        placement
            .push(format!("Its first day, 1-01-01, is {start} in {}, the default calendar.", default_calendar.name));
        let zero = date_text(placed, &calendars.date_at(0, Some(id)));
        let weekday = placed.weekday(-offset).map(|w| format!(", a {w}")).unwrap_or_default();
        placement.push(format!(
            "The default calendar's 1-01-01 (where the time line starts) is {zero}{weekday} in this one."
        ));
    } else {
        let synced = calendars.synced_with(id);
        if synced.is_empty() {
            if placed.hours_per_day != default_calendar.hours_per_day {
                placement.push(format!(
                    "Not synced with {} (day lengths differ: {}h vs {}h).",
                    default_calendar.name, placed.hours_per_day, default_calendar.hours_per_day
                ));
            } else {
                placement.push(format!("Not synced with {}.", default_calendar.name));
            }
        } else {
            let names: Vec<&str> = synced.iter().map(|(_, c)| c.name.as_str()).collect();
            placement.push(format!("Synced with: {}.", names.join(", ")));
        }
    }
    Ok(Preview {
        name: placed.name.clone(),
        system: sys,
        sample_year,
        year_subtitle,
        months,
        year,
        leap,
        day,
        weekdays,
        placement,
        warnings,
        calendars,
    })
}

/// Convert a `(year, month, day)` in `id` into every synced calendar and find
/// any holidays falling on that day.
pub fn convert_date(
    calendars: &Calendars,
    id: &Slug,
    year: i64,
    month: u32,
    day: u32,
) -> Result<Conversion, String> {
    let date = Date { year, month: Some(month), day: Some(day), time: None };
    let cal = calendars.get(id).ok_or_else(|| "Calendar not found.".to_owned())?;
    let local = cal.local_span(&date)?;
    let offset = calendars.offset(id).unwrap_or(0);
    let tick = local.start.checked_add(offset).ok_or_else(|| "Date is too far away to convert.".to_owned())?;
    let formatted = calendars.format_day(tick, Some(id));
    let weekday = calendars.weekday_at(tick, Some(id)).map(str::to_owned);
    let year_subtitle = cal.year_subtitle(year);
    let holidays = cal.holidays_on(local.start);
    let equivalents = calendars
        .synced_with(id)
        .into_iter()
        .map(|(other_id, other)| {
            let text = calendars.format_day(tick, Some(other_id));
            let wd = calendars.weekday_at(tick, Some(other_id)).map(str::to_owned);
            (other.name.clone(), text, wd)
        })
        .collect();
    Ok(Conversion { formatted, weekday, year_subtitle, equivalents, holidays })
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
pub(super) fn date_text(calendar: &Calendar, date: &DateTime) -> String {
    let month = calendar.month_name(date.year, date.month);
    format!("{} {month} {}", date.day, calendar.format_year(date.year))
}

fn plural<N: PartialEq + From<u8>>(n: N, one: &'static str, many: &'static str) -> &'static str {
    if n == N::from(1) { one } else { many }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use longhand_core::Slug;
    use longhand_core::story::calendar::{Calendar, CalendarSystem, GREGORIAN_TOML};

    use super::{convert_date, preview};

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
    fn chinese_preview_converts_to_gregorian() {
        let text = CalendarSystem::Chinese.toml_template(CalendarSystem::Chinese.default_name());
        let julian = Calendar::parse(&CalendarSystem::Julian.toml_template(CalendarSystem::Julian.default_name())).unwrap();
        let others = BTreeMap::from([(slug("julian"), julian)]);
        let p = preview(&slug("chinese"), &text, &others, None).unwrap();
        let conv = convert_date(&p.calendars, &slug("chinese"), 2024, 1, 1).unwrap();
        assert_eq!(conv.year_subtitle.as_deref(), Some("Jia-Chen · Wood Dragon"));
        assert!(conv.equivalents.iter().any(|(name, d, _)| name == "Gregorian" && d == "10 February 2024"));
        assert!(conv.holidays.iter().any(|h| h.name.contains("Spring Festival")));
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
