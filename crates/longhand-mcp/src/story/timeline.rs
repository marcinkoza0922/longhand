//! get_timeline: the story's events in time order, with the calendars and
//! each event in full on request.

use std::fmt::Write as _;

use longhand_core::story::calendar::{Calendar, GREGORIAN_TOML};
use longhand_core::story::knowledge::Order;
use longhand_core::story::time::TimeRef;
use longhand_core::story::timeline::Item;
use longhand_core::story::{Event, RecordRef, Thread};
use longhand_core::{Project, Slug};

use crate::read::find_entity;
use crate::server::{Server, plural};
use crate::tools::{Args, ToolResult};

use super::{Story, find_record, record_header, record_toml, stored_time};

pub fn get_timeline(server: &mut Server, args: &Args) -> ToolResult {
    let project = &server.project;
    let order = match args.str("order")?.map(str::trim) {
        None | Some("story") => Order::Story,
        Some("reading") => Order::Reading,
        Some(other) => return Err(format!("`order` is \"story\" or \"reading\", not \"{other}\"")),
    };
    let thread = args.slug("thread")?;
    let who = args.slug("who")?;
    let id = args.slug("id")?;
    let full_calendars = args.bool("calendars")?;
    if let Some(thread) = &thread {
        find_record::<Thread>(project, thread)?;
    }
    if let Some(who) = &who {
        find_entity(project, who)?;
    }
    let story = Story::new(project);
    if let Some(id) = id {
        if project.record::<Event>(&id).is_none() && project.scene(&id).is_some() {
            return Err(format!("`{id}` is a scene, not an event: read_scene shows it, and get_timeline lists it"));
        }
        let event = find_record::<Event>(project, &id)?;
        return Ok(event_in_full(&story, event));
    }

    let members = thread.as_ref().and_then(|t| story.members.get(t));
    let keep = |item: &TimeRef| match item {
        TimeRef::Event(id) => {
            let event = project.record::<Event>(id);
            members.is_none_or(|m| m.contains(id))
                && who.as_ref().is_none_or(|w| event.is_some_and(|e| e.participants.contains(w)))
        }
        TimeRef::Scene(id) => {
            let pov = project.scene(id).and_then(|s| s.meta().pov.as_ref());
            thread.as_ref().is_none_or(|t| story.threads_of_scene(id).contains(t))
                && who.as_ref().is_none_or(|w| pov == Some(w))
        }
    };
    let shown: Vec<&Item> = story.timeline.story.iter().filter(|item| keep(&item.item)).collect();

    let calendars = project.calendars();
    let default = calendars.default_calendar();
    let mut out = format!("# Timeline in {} order\n\n", if order == Order::Story { "story" } else { "reading" });
    let events = shown.iter().filter(|i| matches!(i.item, TimeRef::Event(_))).count();
    let scenes = shown.len() - events;
    let stale = (shown.iter())
        .filter(|i| matches!(&i.item, TimeRef::Event(id) if story.stale.contains_key(&RecordRef::Event(id.clone()))))
        .count();
    let mut narrowed = Vec::new();
    if let Some(thread) = &thread {
        narrowed.push(format!("thread `{thread}`"));
    }
    if let Some(who) = &who {
        narrowed.push(format!("`{who}` (events they take part in, scenes from their POV)"));
    }
    if !narrowed.is_empty() {
        let _ = writeln!(out, "Only {}.", narrowed.join(" and "));
    }
    let _ = writeln!(
        out,
        "{events} event{}, {scenes} scene{}{}. Dates are shown in the default calendar, {} (`{}`), then as stored \
         (the `time` upsert_event takes).",
        plural(events),
        plural(scenes),
        if stale > 0 { format!("; {stale} stale event{} (list_stale)", plural(stale)) } else { String::new() },
        default.name,
        calendars.default_id()
    );

    match order {
        Order::Story => {
            out.push_str("\n## Dated, in story order\n\n");
            let dated: Vec<&&Item> = shown.iter().filter(|i| i.span.is_some()).collect();
            if dated.is_empty() {
                out.push_str("Nothing dated yet.\n");
            }
            let mut previous: Option<i64> = None;
            for item in dated {
                let start = item.span.expect("dated").start;
                let gap = previous.filter(|p| *p != start).map(|p| calendars.gap(p, start));
                story.write_item(&mut out, item, gap);
                previous = Some(start);
            }
            let undated: Vec<&&Item> = shown.iter().filter(|i| i.span.is_none()).collect();
            if !undated.is_empty() {
                out.push_str("\n## Undated, in reading order\n\n");
                for item in undated {
                    story.write_item(&mut out, item, None);
                }
            }
        }
        Order::Reading => {
            out.push_str("\n## In reading order (each event after the first scene that depicts it)\n\n");
            let placed: Vec<&Item> = story.timeline.reading_order().into_iter().filter(|i| keep(&i.item)).collect();
            if placed.is_empty() {
                out.push_str("Nothing.\n");
            }
            for item in &placed {
                story.write_item(&mut out, item, None);
            }
            let rest: Vec<&&Item> = shown.iter().filter(|i| i.reading.is_none()).collect();
            if !rest.is_empty() {
                out.push_str("\n## Not in reading order (unplaced scenes, events no placed scene depicts)\n\n");
                for item in rest {
                    story.write_item(&mut out, item, None);
                }
            }
        }
    }

    let unresolved: Vec<&(TimeRef, String)> = story.timeline.unresolved.iter().filter(|(i, _)| keep(i)).collect();
    if !unresolved.is_empty() {
        out.push_str("\n## Times that didn't resolve\n\n");
        for (item, why) in unresolved {
            let what = match item {
                TimeRef::Event(id) => format!("event `{id}`"),
                TimeRef::Scene(id) => format!("scene `{id}`"),
            };
            let stored = story.spec(item).map(stored_time).unwrap_or_default();
            let _ = writeln!(out, "- {what} ({stored}): {why}");
        }
    }

    out.push_str("\n## Calendars\n\n");
    for (id, calendar) in calendars.iter() {
        let _ = writeln!(out, "- {}", describe_calendar(project, id, calendar));
        if full_calendars {
            let text = match project.calendar_text(id) {
                Some(text) => text.to_owned(),
                None => GREGORIAN_TOML.to_owned(),
            };
            let _ = writeln!(out, "\n```toml\n{}\n```\n", text.trim_end());
        }
    }
    if !full_calendars {
        out.push_str("\n(`calendars: true` shows each calendar in full.)\n");
    }
    Ok(out)
}

/// One line about a calendar: name, months, leap rule, epoch.
fn describe_calendar(project: &Project, id: &Slug, calendar: &Calendar) -> String {
    let calendars = project.calendars();
    let mut out = format!("`{id}`: {}", calendar.name);
    if id == calendars.default_id() {
        out.push_str(" (the default)");
    }
    if project.calendar_text(id).is_none() {
        out.push_str(" (built in)");
    }
    if !calendar.epoch_label.is_empty() {
        let _ = write!(out, "; years are written \"1182 {}\"", calendar.epoch_label);
    }
    let months: Vec<String> =
        calendar.months.iter().enumerate().map(|(n, m)| format!("{} {} ({})", n + 1, m.name, m.days)).collect();
    let _ = write!(out, "; months: {}", months.join(", "));
    if let Some(leap) = &calendar.leap {
        let _ = write!(out, "; leap years every {}", leap.every);
        if let Some(except) = leap.except_every {
            let _ = write!(out, " except every {except}");
            if let Some(but) = leap.but_every {
                let _ = write!(out, " but every {but}");
            }
        }
        let _ =
            write!(out, ", when {} has {} more day{}", leap.month, leap.extra_days, plural(leap.extra_days as usize));
    }
    if calendar.hours_per_day != 24 {
        let _ = write!(out, "; {}-hour days", calendar.hours_per_day);
    }
    if !calendar.weekdays.is_empty() {
        let _ = write!(out, "; weekdays: {}", calendar.weekdays.join(", "));
    }
    if let Some(epoch) = &calendar.epoch {
        let _ = write!(out, "; its 1-01-01 is {} in `{}`", epoch.at, epoch.calendar);
    }
    out
}

fn event_in_full(story: &Story, event: &Event) -> String {
    let project = story.project;
    let id = &event.id;
    let item = TimeRef::Event(id.clone());
    let mut out = format!("# Event `{id}`: {}\n\n", event.title);
    let when = story.when(&item, story.timeline.span(&item));
    match &event.time {
        Some(spec) => {
            let _ = writeln!(out, "When: {when} ({})", stored_time(spec));
        }
        None => out.push_str("When: undated (no `time`)\n"),
    }
    if let Some((_, why)) = story.timeline.unresolved.iter().find(|(i, _)| *i == item) {
        let _ = writeln!(out, "Its time doesn't resolve: {why}");
    }
    record_header(&mut out, story, event);
    for thread in story.threads_of_event(id) {
        let members = &story.members[&thread];
        let at = members.iter().position(|m| m == id).map_or(0, |i| i + 1);
        let _ = writeln!(out, "In thread `{thread}`: {at} of {} events.", members.len());
    }
    let causes: Vec<String> = (project.records::<Event>().iter())
        .filter(|(_, e)| e.leads_to.contains(id))
        .map(|(other, _)| format!("`{other}`"))
        .collect();
    if !causes.is_empty() {
        let _ = writeln!(out, "Caused by: {}.", causes.join(", "));
    }
    let _ = write!(out, "\n{}", record_toml(event));
    out
}
