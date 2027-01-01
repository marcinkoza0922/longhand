//! get_timeline: the story's events in time order, with the calendars and
//! each event in full on request.

use std::fmt::Write as _;

use longhand_core::story::calendar::{Calendar, GREGORIAN_TOML};
use longhand_core::story::knowledge::Order;
use longhand_core::story::time::TimeRef;
use longhand_core::story::timeline::Item;
use longhand_core::story::{Event, RecordRef, Thread};
use longhand_core::num::LossyFrom;
use longhand_core::{Project, Slug};

use super::{Story, find_record, record_header, record_toml, stored_time};
use crate::read::find_entity;
use crate::server::{Server, plural};
use crate::tools::{Args, ToolResult};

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
        if project.record::<Event>(&id).is_none() && project.document(&id).is_some() {
            return Err(format!("`{id}` is a scene, not an event: read_document shows it, and get_timeline lists it"));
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
            let pov = project.document(id).and_then(|s| s.meta().pov.as_ref());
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
        .filter(|i| matches!(&i.item, TimeRef::Event(id) if story.stale_of(&RecordRef::Event(id.clone())).is_some()))
        .count();
    let mut narrowed = Vec::new();
    if let Some(thread) = &thread {
        narrowed.push(format!("thread `{thread}`"));
    }
    if let Some(who) = &who {
        narrowed.push(format!("`{who}` (events they take part in, scenes from their POV)"));
    }
    if !narrowed.is_empty() {
        // Writing to a `String` can't fail, here and throughout this file.
        writeln!(out, "Only {}.", narrowed.join(" and ")).ok();
    }
    writeln!(
        out,
        "{events} event{}, {scenes} scene{}{}. Dates are shown in the default calendar, {} (`{}`), then as stored \
         (the `time` upsert_event takes).",
        plural(events),
        plural(scenes),
        if stale > 0 { format!("; {stale} stale event{} (list_stale)", plural(stale)) } else { String::new() },
        default.name,
        calendars.default_id()
    ).ok();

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
            writeln!(out, "- {what} ({stored}): {why}").ok();
        }
    }

    out.push_str("\n## Calendars\n\n");
    for (id, calendar) in calendars.iter() {
        writeln!(out, "- {}", describe_calendar(project, id, calendar)).ok();
        if full_calendars {
            let text = match project.calendar_text(id) {
                Some(text) => text.to_owned(),
                None => GREGORIAN_TOML.to_owned(),
            };
            writeln!(out, "\n```toml\n{}\n```\n", text.trim_end()).ok();
        }
    }
    if !full_calendars {
        out.push_str("\n(`calendars: true` shows each calendar in full.)\n");
    }
    Ok(out)
}

/// One line about a calendar: name, system, months, leap rule, epoch and holidays.
fn describe_calendar(project: &Project, id: &Slug, calendar: &Calendar) -> String {
    let calendars = project.calendars();
    let mut out = format!("`{id}`: {}", calendar.name);
    if id == calendars.default_id() {
        out.push_str(" (the default)");
    }
    if project.calendar_text(id).is_none() {
        out.push_str(" (built in)");
    }
    let sys = calendar.effective_system();
    if sys.is_real_world() {
        write!(out, "; system: {}", sys.default_name()).ok();
    }
    if !calendar.epoch_label.is_empty() {
        write!(out, "; years are written \"1182 {}\"", calendar.epoch_label).ok();
    }
    if sys.is_real_world() {
        write!(out, "; synced automatically with other real-world calendars").ok();
    } else {
        let months: Vec<String> =
            calendar.months.iter().enumerate().map(|(n, m)| format!("{} {} ({})", n + 1, m.name, m.days)).collect();
        write!(out, "; months: {}", months.join(", ")).ok();
    }
    if let Some(leap) = &calendar.leap {
        write!(out, "; leap years every {}", leap.every).ok();
        if let Some(except) = leap.except_every {
            write!(out, " except every {except}").ok();
            if let Some(but) = leap.but_every {
                write!(out, " but every {but}").ok();
            }
        }
        let extra = leap.extra_days;
        write!(out, ", when {} has {extra} more day{}", leap.month, plural(usize::lossy_from(extra))).ok();
    }
    if calendar.hours_per_day != 24 {
        write!(out, "; {}-hour days", calendar.hours_per_day).ok();
    }
    let weekdays = calendar.effective_weekdays();
    if !weekdays.is_empty() {
        write!(out, "; weekdays: {}", weekdays.join(", ")).ok();
    }
    if let Some(epoch) = &calendar.epoch {
        match &epoch.date {
            Some(local) => write!(out, "; its {local} is {} in `{}`", epoch.at, epoch.calendar).ok(),
            None => write!(out, "; its 1-01-01 is {} in `{}`", epoch.at, epoch.calendar).ok(),
        };
    }
    if !calendar.holidays.is_empty() {
        let names: Vec<&str> = calendar.holidays.iter().map(|h| h.name.as_str()).collect();
        write!(out, "; custom holidays: {}", names.join(", ")).ok();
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
            writeln!(out, "When: {when} ({})", stored_time(spec)).ok();
        }
        None => out.push_str("When: undated (no `time`)\n"),
    }
    if let Some((_, why)) = story.timeline.unresolved.iter().find(|(i, _)| *i == item) {
        writeln!(out, "Its time doesn't resolve: {why}").ok();
    }
    record_header(&mut out, story, event);
    for thread in story.threads_of_event(id) {
        let members = story.members_of(&thread);
        let at = members.iter().position(|m| m == id).map_or(0, |i| i + 1);
        writeln!(out, "In thread `{thread}`: {at} of {} events.", members.len()).ok();
    }
    let causes: Vec<String> = (project.records::<Event>().iter())
        .filter(|(_, e)| e.leads_to.contains(id))
        .map(|(other, _)| format!("`{other}`"))
        .collect();
    if !causes.is_empty() {
        writeln!(out, "Caused by: {}.", causes.join(", ")).ok();
    }
    write!(out, "\n{}", record_toml(event)).ok();
    out
}
