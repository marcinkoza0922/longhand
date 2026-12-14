//! A story time ([`TimeSpec`]) as one line of text, for typing it into a
//! field: an event's time in its sheet, a scene's in the inspector
//! (`docs/design.md` §8, "In the app (milestone 6)", "Settled while
//! building it").
//!
//! ```text
//! 1182-01-14T18:00                  at: any date form (1182, 1182-01, …)
//! 1157-05 to 1157-07                from and to
//! after the-wedding + 2d            after an event, moved by an offset
//! before scene:the-letter - 1d 6h   before a scene
//! 1182-03 in calder                 the dates' calendar, after the time
//! 1157-05 to 1157-07 "the summer of 1157"   a label, last, in double quotes
//! ```
//!
//! After `after`/`before` comes an id: `event:<id>` or `scene:<id>`, or a
//! bare id, which [`parse_with`] decides (an event unless only a scene has
//! it) and [`parse`] takes as an event. The offset is optional; its sign,
//! if written, must agree (`+` after, `-` before). Keywords are matched
//! ignoring case. Dates and offsets are kept as typed (only checked), so
//! a time [`format`]s back to the text that made it, and text made by
//! [`format`] parses back to the same time (keys this syntax can't say,
//! `extra`, are the caller's to keep).

use longhand_core::Slug;
use longhand_core::story::time::{Date, DateText, Relative, TimeSpec, parse_offset};

/// How times are written, for error messages.
pub const SHAPES: &str = "Write a date (1182-03-14T18:00, 1182-03, 1182), a range (1157-05 to 1157-07) \
                          or after/before an event (after the-wedding + 2d), then optionally \
                          in <calendar> and a \"label\".";

/// Parse a time; a bare id after `after`/`before` is an event.
pub fn parse(text: &str) -> Result<TimeSpec, String> {
    parse_with(text, |_| false)
}

/// Parse a time; a bare id after `after`/`before` is a scene if `is_scene`
/// says so (pass "no event has this id, but a scene does"), else an event.
pub fn parse_with(text: &str, is_scene: impl Fn(&Slug) -> bool) -> Result<TimeSpec, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err(format!("The time is empty. {SHAPES}"));
    }
    let mut spec = TimeSpec::default();

    // A label: from the first double quote to the last character.
    let mut rest = text;
    if let Some(open) = text.find('"') {
        let close = text.len() - 1;
        if !text.ends_with('"') || open == close {
            return Err("A label goes last, in double quotes: 1157-05 to 1157-07 \"the summer of 1157\".".into());
        }
        let label = text[open + 1..close].trim();
        if !label.is_empty() {
            spec.label = Some(label.to_owned());
        }
        rest = text[..open].trim_end();
    }

    let mut words: Vec<&str> = rest.split_whitespace().collect();
    if words.len() >= 2 && words[words.len() - 2].eq_ignore_ascii_case("in") {
        let calendar = words[words.len() - 1];
        let id = Slug::new(calendar).map_err(|_| format!("\"{calendar}\" can't be a calendar's id."))?;
        spec.calendar = Some(id);
        words.truncate(words.len() - 2);
    }
    let Some(first) = words.first() else {
        return Err(format!("The time needs a date or an event before the calendar or label. {SHAPES}"));
    };

    let after = first.eq_ignore_ascii_case("after");
    if after || first.eq_ignore_ascii_case("before") {
        let key = if after { "after" } else { "before" };
        let relative = relative(key, &words[1..], is_scene)?;
        if after {
            spec.after = Some(relative);
        } else {
            spec.before = Some(relative);
        }
    } else if let Some(to) = words.iter().position(|w| w.eq_ignore_ascii_case("to")) {
        let (from, until) = (&words[..to], &words[to + 1..]);
        spec.from = Some(DateText(one_date(from, "before to")?));
        spec.to = Some(DateText(one_date(until, "after to")?));
    } else {
        spec.at = Some(DateText(one_date(&words, "")?));
    }
    spec.check()?;
    Ok(spec)
}

/// The date in `words`, which must be exactly one that parses.
fn one_date(words: &[&str], place: &str) -> Result<String, String> {
    match words {
        [date] => {
            Date::parse(date)?;
            Ok((*date).to_owned())
        }
        [] => Err(format!("There's no date {place}. {SHAPES}")),
        _ => Err(format!("\"{}\" isn't a time. {SHAPES}", words.join(" "))),
    }
}

/// `<id> [+|- offset]` after `after` or `before`.
fn relative(key: &str, words: &[&str], is_scene: impl Fn(&Slug) -> bool) -> Result<Relative, String> {
    let Some((reference, offset)) = words.split_first() else {
        return Err(format!("{key} needs the event it's relative to, such as {key} the-wedding + 2d."));
    };
    let (kind, id) = match reference.split_once(':') {
        Some((kind, id)) if kind.eq_ignore_ascii_case("event") => (Some(false), id),
        Some((kind, id)) if kind.eq_ignore_ascii_case("scene") => (Some(true), id),
        Some((kind, _)) => return Err(format!("\"{kind}:\" isn't event: or scene:.")),
        None => (None, *reference),
    };
    let id = Slug::new(id).map_err(|_| format!("\"{id}\" can't be an event's or scene's id."))?;
    let scene = kind.unwrap_or_else(|| is_scene(&id));

    // The offset, with its sign written apart (`+ 2d`) or not (`+2d`).
    let mut offset = offset.join(" ");
    if let Some(sign) = offset.chars().next().filter(|c| matches!(c, '+' | '-')) {
        let wanted = if key == "after" { '+' } else { '-' };
        if sign != wanted {
            return Err(format!(
                "{key} takes {wanted}: \"after x + 2d\" is two days after x, \"before x - 2d\" two days before."
            ));
        }
        offset = offset[1..].trim_start().to_owned();
    }
    let offset = (!offset.is_empty()).then_some(offset);
    if let Some(offset) = &offset {
        parse_offset(offset, 86_400)?;
    }
    Ok(match scene {
        true => Relative { event: None, scene: Some(id), offset },
        false => Relative { event: Some(id), scene: None, offset },
    })
}

/// A time as text that [`parse`] reads back: the way it's given (`at`,
/// `from`/`to`, `after`, `before`, in that order of preference if a file
/// has more than one), then ` in <calendar>` and ` "<label>"`. A scene
/// reference is written `scene:<id>`; an event's id is written bare.
pub fn format(spec: &TimeSpec) -> String {
    let mut out = String::new();
    if let Some(at) = &spec.at {
        out.push_str(at.as_str());
    } else if spec.from.is_some() || spec.to.is_some() {
        let date = |d: &Option<DateText>| d.as_ref().map_or("?", |d| d.as_str()).to_owned();
        out = format!("{} to {}", date(&spec.from), date(&spec.to));
    } else if let Some((key, sign, relative)) =
        (spec.after.as_ref().map(|r| ("after", '+', r))).or_else(|| spec.before.as_ref().map(|r| ("before", '-', r)))
    {
        out.push_str(key);
        match (&relative.event, &relative.scene) {
            (Some(event), _) => out.push_str(&format!(" {event}")),
            (None, Some(scene)) => out.push_str(&format!(" scene:{scene}")),
            (None, None) => {}
        }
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
    out.trim_start().to_owned()
}

#[cfg(test)]
mod tests;
