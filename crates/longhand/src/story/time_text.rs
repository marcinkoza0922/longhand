//! A story time as one line of text, for typing it in a form (the
//! inspector's document time, an event's sheet). `docs/design/ui/views/README.md`,
//! "Times as text":
//!
//! - `1182-01-14T18:00`, `1182-01`, `1182`: `at`
//! - `1157-05 to 1157-07`: `from` and `to`
//! - either of them as the app shows dates, with the calendar's months:
//!   `14 Thaw 1182 AC, 18:00`, `3 – 5 Thaw 1182`
//! - `after the-wedding + 2d`, `before the-letter - 1d 6h`: relative, the
//!   offset optional; `event:<id>` or `scene:<id>` says which, else it's a
//!   document if one has that id and an event if not
//! - then optionally `in <calendar id>`, and a label in double quotes:
//!   `1182-03 to 1182-05 in calder "spring of 1182"`
//!
//! [`format()`] writes what [`parse`] reads back, so it says `event:` or
//! `scene:` where a bare id would be taken for the other.

use longhand_core::Slug;
use longhand_core::story::Calendars;
use longhand_core::story::time::{Date, DateText, Relative, TimeSpec, parse_offset};

/// A date to show how one can be written, with a month of the novel's own
/// calendar.
pub fn example(calendars: &Calendars) -> String {
    let month = calendars.default_calendar().month_name(1182, 1);
    format!("14 {month} 1182")
}

/// What a time can look like.
fn shapes(calendars: &Calendars) -> String {
    let date = example(calendars);
    format!(
        "Write a date ({date}, 1182-01-14T18:00, 1182), a range (1157-05 to 1157-07) or a relative time \
         (after the-wedding + 2d, before the-letter - 1d), optionally followed by in <calendar> and a \"label\"."
    )
}

/// Read a time typed as text. `is_document` says whether a bare id in
/// `after`/`before` names a document (else it names an event). Empty text is
/// an error: the caller decides what no time means.
pub fn parse(text: &str, calendars: &Calendars, is_document: impl Fn(&str) -> bool) -> Result<TimeSpec, String> {
    let (rest, label) = split_label(text)?;
    let mut words: Vec<&str> = rest.split_whitespace().collect();
    if words.is_empty() {
        let shapes = shapes(calendars);
        return Err(if label.is_some() { format!("A label needs a time too. {shapes}") } else { shapes });
    }
    let mut spec = TimeSpec { label, ..TimeSpec::default() };
    if let [.., "in", calendar] = words[..] {
        let id = Slug::new(calendar).map_err(|_| format!("\"{calendar}\" isn't a calendar id."))?;
        spec.calendar = Some(id);
        words.truncate(words.len() - 2);
    }
    match words[..] {
        [] => return Err(format!("A calendar needs a time before it. {}", shapes(calendars))),
        [way @ ("after" | "before"), ref rest @ ..] => {
            let (relative, after) = parse_relative(way == "after", rest, &is_document)?;
            if after {
                spec.after = Some(relative);
            } else {
                spec.before = Some(relative);
            }
        }
        [from, "to", to] if Date::parse(from).is_ok() && Date::parse(to).is_ok() => {
            spec.from = Some(DateText(from.to_owned()));
            spec.to = Some(DateText(to.to_owned()));
        }
        [at] if Date::parse(at).is_ok() => spec.at = Some(DateText(at.to_owned())),
        _ => read_written(&words, calendars, &mut spec)?,
    }
    spec.check()?;
    Ok(spec)
}

/// The text [`parse`] reads back as `spec` (unknown keys aside), with the
/// same `is_document`. An empty spec gives an empty string.
pub fn format(spec: &TimeSpec, is_document: impl Fn(&str) -> bool) -> String {
    let mut out = String::new();
    if let Some(at) = &spec.at {
        out.push_str(at.as_str());
    } else if let (Some(from), Some(to)) = (&spec.from, &spec.to) {
        out.push_str(&format!("{} to {}", from.as_str(), to.as_str()));
    } else if let Some((way, sign, relative)) =
        (spec.after.as_ref().map(|r| ("after", '+', r))).or_else(|| spec.before.as_ref().map(|r| ("before", '-', r)))
    {
        let target = match (&relative.event, &relative.scene) {
            (Some(id), _) if is_document(id.as_str()) => format!("event:{id}"),
            (None, Some(id)) if !is_document(id.as_str()) => format!("scene:{id}"),
            (Some(id), _) | (None, Some(id)) => id.to_string(),
            (None, None) => String::new(),
        };
        out.push_str(&format!("{way} {target}"));
        if let Some(offset) = relative.offset.as_deref().map(str::trim).filter(|o| !o.is_empty()) {
            out.push_str(&format!(" {sign} {offset}"));
        }
    }
    if let Some(calendar) = &spec.calendar {
        out.push_str(&format!(" in {calendar}"));
    }
    if let Some(label) = &spec.label {
        out.push_str(&format!(" \"{label}\""));
    }
    out.trim().to_owned()
}

/// The text without its quoted label, and the label: from the first `"` to
/// the last.
fn split_label(text: &str) -> Result<(String, Option<String>), String> {
    let Some((before, quoted)) = text.split_once('"') else { return Ok((text.to_owned(), None)) };
    let Some((label, after)) = quoted.rsplit_once('"') else {
        return Err("The label has no closing quote: write it as \"spring of 1182\".".into());
    };
    let label = label.trim();
    let rest = format!("{before} {after}");
    Ok((rest, (!label.is_empty()).then(|| label.to_owned())))
}

/// A date or a range as the app shows them, into `spec`, or what's wrong
/// with `words`. Months of a calendar that isn't the novel's say which
/// calendar it is.
fn read_written(words: &[&str], calendars: &Calendars, spec: &mut TimeSpec) -> Result<(), String> {
    let text = words.join(" ");
    if let Some(id) = spec.calendar.as_ref().filter(|id| calendars.get(id).is_none()) {
        let all: Vec<&str> = calendars.iter().map(|(id, _)| id.as_str()).collect();
        return Err(format!("There's no calendar {id}; the calendars are {}.", all.join(", ")));
    }
    let Some(written) = calendars.read(&text, spec.calendar.as_ref()) else {
        // What's wrong with it as numbers, if that is what it is.
        let dates = match words {
            [from, "to", to] => [Some(from), Some(to)],
            [at] => [Some(at), None],
            _ => [None, None],
        };
        let numbers = dates.into_iter().flatten().filter(|date| date.starts_with(|c: char| c.is_ascii_digit()));
        for date in numbers {
            Date::parse(date)?;
        }
        return Err(if calendars.names_month(&text) {
            format!("\"{text}\" isn't a whole date: after a month comes the year, such as 1182. {}", shapes(calendars))
        } else {
            format!("\"{text}\" isn't a time. {}", shapes(calendars))
        });
    };
    let date = |date: Date| Some(DateText(date.to_string()));
    match written.to {
        Some(to) => (spec.from, spec.to) = (date(written.from), date(to)),
        None => spec.at = date(written.from),
    }
    if written.calendar.is_some() {
        spec.calendar = written.calendar;
    }
    Ok(())
}

/// `<id> [+|- <offset>]` after `after` or `before`. Returns the relative
/// time and whether it's `after`: a sign decides (`after x - 2d` is
/// `before x 2d`).
fn parse_relative(after: bool, words: &[&str], is_document: &dyn Fn(&str) -> bool) -> Result<(Relative, bool), String> {
    let way = if after { "after" } else { "before" };
    let Some((target, rest)) = words.split_first() else {
        return Err(format!("{way} needs the event or scene it's relative to, such as {way} the-wedding + 2d."));
    };
    let mut relative = Relative::default();
    let (kind, id) = match target.split_once(':') {
        Some((kind, id)) => (Some(kind), id),
        None => (None, *target),
    };
    let slug = Slug::new(id).map_err(|_| format!("\"{id}\" isn't an event or scene id."))?;
    match kind {
        Some("event") => relative.event = Some(slug),
        Some("scene") => relative.scene = Some(slug),
        Some(other) => return Err(format!("\"{other}:\" isn't event: or scene:.")),
        None if is_document(id) => relative.scene = Some(slug),
        None => relative.event = Some(slug),
    }
    let mut after = after;
    let offset = match rest {
        [] => None,
        [sign, amounts @ ..] if matches!(*sign, "+" | "-") => {
            after = *sign == "+";
            Some(amounts.join(" "))
        }
        // `+2d` written together.
        [first, more @ ..] if first.starts_with(['+', '-']) => {
            after = first.starts_with('+');
            let amount = first.strip_prefix(['+', '-']).unwrap_or(first);
            Some(std::iter::once(amount).chain(more.iter().copied()).collect::<Vec<_>>().join(" "))
        }
        amounts => Some(amounts.join(" ")),
    };
    if let Some(offset) = &offset {
        if offset.trim().is_empty() {
            return Err(format!("An offset is missing after the sign, such as {way} the-wedding + 2d."));
        }
        parse_offset(offset, 86_400)?;
    }
    relative.offset = offset;
    Ok((relative, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The novel's is Calder's, of 30-day months: Thaw, then Harvest.
    fn calendars() -> Calendars {
        let calder = "name = \"Calder\"\nepoch_label = \"AC\"\n[[month]]\nname = \"Thaw\"\ndays = 30\n\
                      [[month]]\nname = \"Harvest\"\ndays = 30\n";
        let id = Slug::new("calder").unwrap();
        let all = [(id.clone(), longhand_core::story::Calendar::parse(calder).unwrap())];
        Calendars::new(Some(&id), all.into()).0
    }

    fn no_scenes(_: &str) -> bool {
        false
    }

    fn round_trip(text: &str) -> String {
        let is_document = |id: &str| id.starts_with("scene");
        format(&parse(text, &calendars(), is_document).unwrap(), is_document)
    }

    #[test]
    fn dates_and_ranges() {
        let spec = parse("1182-01-14T18:00", &calendars(), no_scenes).unwrap();
        assert_eq!(spec.at.unwrap().as_str(), "1182-01-14T18:00");
        let spec = parse(" 1157-05  to 1157-07 ", &calendars(), no_scenes).unwrap();
        assert_eq!((spec.from.unwrap().as_str(), spec.to.unwrap().as_str()), ("1157-05", "1157-07"));
        assert_eq!(round_trip("1182"), "1182");
        assert_eq!(round_trip("-12-3"), "-12-3");
        assert!(parse("1182-13-01-02", &calendars(), no_scenes).unwrap_err().contains("too many parts"));
        assert!(parse("soon", &calendars(), no_scenes).is_err());
        assert!(parse("1182 to", &calendars(), no_scenes).is_err());
        assert!(parse("", &calendars(), no_scenes).is_err());
    }

    #[test]
    fn relative_times() {
        let spec = parse("after the-wedding + 2d", &calendars(), no_scenes).unwrap();
        let after = spec.after.unwrap();
        assert_eq!((after.event.unwrap().as_str(), after.offset.as_deref()), ("the-wedding", Some("2d")));
        let spec = parse("before scene-one - 1d 6h", &calendars(), |id| id == "scene-one").unwrap();
        let before = spec.before.unwrap();
        assert_eq!((before.scene.unwrap().as_str(), before.offset.as_deref()), ("scene-one", Some("1d 6h")));
        let spec = parse("after event:scene-one", &calendars(), |id| id == "scene-one").unwrap();
        assert_eq!(spec.after.unwrap().event.unwrap().as_str(), "scene-one");
        // The sign wins: `after x - 2d` is two days before x.
        let spec = parse("after the-wedding -2d", &calendars(), no_scenes).unwrap();
        assert_eq!(spec.before.unwrap().offset.as_deref(), Some("2d"));
        assert_eq!(round_trip("after the-wedding"), "after the-wedding");
        assert_eq!(round_trip("before the-wedding 3h"), "before the-wedding - 3h");
        assert_eq!(round_trip("before the-wedding + 3h"), "after the-wedding + 3h");
        // The kind is written only where a bare id would be the other one.
        assert_eq!(round_trip("after event:scene-one + 2d"), "after event:scene-one + 2d");
        assert_eq!(round_trip("before scene:scene-one"), "before scene-one");
        assert_eq!(round_trip("before scene:gone - 1d"), "before scene:gone - 1d");
        assert_eq!(round_trip("after event:the-wedding"), "after the-wedding");
        assert!(parse("after", &calendars(), no_scenes).is_err());
        assert!(parse("after the-wedding + 2 days", &calendars(), no_scenes).is_err());
        assert!(parse("after place:x", &calendars(), no_scenes).is_err());
        assert!(parse("after the-wedding +", &calendars(), no_scenes).is_err());
    }

    #[test]
    fn calendars_and_labels() {
        let spec = parse("1182-03 to 1182-05 in calder \"spring of 1182\"", &calendars(), no_scenes).unwrap();
        assert_eq!(spec.calendar.as_ref().unwrap().as_str(), "calder");
        assert_eq!(spec.label.as_deref(), Some("spring of 1182"));
        assert_eq!(format(&spec, no_scenes), "1182-03 to 1182-05 in calder \"spring of 1182\"");
        assert_eq!(round_trip("\"the summer\" 1157"), "1157 \"the summer\"");
        assert_eq!(round_trip("after scene-two + 1w in calder"), "after scene-two + 1w in calder");
        assert!(parse("1182 \"open", &calendars(), no_scenes).is_err());
        assert!(parse("\"just a label\"", &calendars(), no_scenes).is_err());
        assert!(parse("in calder", &calendars(), no_scenes).is_err());
        assert!(parse("1182 in Calder Reckoning", &calendars(), no_scenes).is_err());
    }

    #[test]
    fn dates_as_the_app_shows_them() {
        assert_eq!(round_trip("14 Thaw 1182 AC, 18:00"), "1182-01-14T18:00");
        assert_eq!(round_trip("harvest 1182 \"the harvest\""), "1182-02 \"the harvest\"");
        assert_eq!(round_trip("3 – 5 Thaw 1182 AC"), "1182-01-03 to 1182-01-05");
        assert_eq!(round_trip("3 Thaw 1182 to 2 Harvest 1182"), "1182-01-03 to 1182-02-02");
        // Another calendar's months say that they're its.
        assert_eq!(round_trip("14 March 1182"), "1182-03-14 in gregorian");
        assert_eq!(round_trip("14 March 1182 in gregorian"), "1182-03-14 in gregorian");
        let wrong = |text: &str| parse(text, &calendars(), no_scenes).unwrap_err();
        assert!(wrong("14 Thaw").contains("the year"), "{}", wrong("14 Thaw"));
        assert!(wrong("14 Thaw 1182 in gregorian").contains("14 Thaw 1182"));
        assert!(wrong("14 Thaw 1182 in nowhere").contains("calendars are calder, gregorian"));
        assert!(wrong("some day").contains("14 Thaw 1182"), "an example with a month of the novel's");
    }
}
