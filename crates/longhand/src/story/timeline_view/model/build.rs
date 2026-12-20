//! Working out the timeline's entries from the project: each event's and
//! scene's date, place, POV, participants and threads, the scenes told out
//! of sequence, the POV and thread lanes, and the three layouts.

use std::collections::HashMap;

use longhand_core::story::records::{RecordRef, ThreadKind};
use longhand_core::story::time::{Precision, TimeRef};
use longhand_core::story::timeline::thread_members;
use longhand_core::story::{Event, Span, Thread};
use longhand_core::{Project, Slug};

use super::layouts::{both_layout, reading_layout, story_layout};
use super::{Data, Entry, Lane, Place, Shift};

impl Data {
    pub fn build(project: &Project) -> Self {
        let timeline = project.timeline();
        let calendars = project.calendars();
        let events = project.records::<Event>();
        let threads = project.records::<Thread>();
        let unresolved: HashMap<&TimeRef, &String> =
            timeline.unresolved.iter().map(|(item, why)| (item, why)).collect();

        // Thread membership: events through `thread_members`, scenes through
        // their own `threads` and those of the events they depict.
        let mut event_threads: HashMap<&Slug, Vec<Slug>> = HashMap::new();
        for thread in threads.values() {
            for member in thread_members(thread, events, &timeline) {
                if let Some((id, _)) = events.get_key_value(&member) {
                    event_threads.entry(id).or_default().push(thread.id.clone());
                }
            }
        }
        let mut depicted_threads: HashMap<&Slug, Vec<Slug>> = HashMap::new();
        for (id, event) in events {
            for scene in &event.depicted_in {
                let list = depicted_threads.entry(scene).or_default();
                list.extend(event_threads.get(id).into_iter().flatten().cloned());
            }
        }
        let thread_order: HashMap<&Slug, usize> = threads.keys().enumerate().map(|(i, id)| (id, i)).collect();
        let sort_threads = |list: &mut Vec<Slug>| {
            list.sort_by_key(|id| thread_order.get(id).copied().unwrap_or(usize::MAX));
            list.dedup();
        };

        let display = |span: &Span, spec: Option<&longhand_core::story::TimeSpec>| -> (String, Option<String>) {
            let mut shown = calendars.format(span, None);
            let own = spec.filter(|s| s.after.is_none() && s.before.is_none()).and_then(|s| s.calendar.as_ref());
            if let Some(own) = own.filter(|c| *c != calendars.default_id() && calendars.get(c).is_some()) {
                shown = format!("{shown} ({})", calendars.format(span, Some(own)));
            }
            match spec.and_then(|s| s.label.as_deref()).map(str::trim).filter(|l| !l.is_empty()) {
                Some(label) => (label.to_owned(), Some(shown)),
                None => (shown, None),
            }
        };

        let places = project.chapter_places();
        let mut entries: Vec<Entry> = Vec::with_capacity(timeline.story.len());
        for item in &timeline.story {
            let (title, spec, pov, participants, mut member_of, stale) = match &item.item {
                TimeRef::Event(id) => {
                    let Some(event) = events.get(id) else { continue };
                    let stale = project.staleness(&RecordRef::Event(id.clone())).is_some();
                    let threads = event_threads.get(id).cloned().unwrap_or_default();
                    (event.title.clone(), event.time.as_ref(), None, event.participants.clone(), threads, stale)
                }
                TimeRef::Scene(id) => {
                    let Some(scene) = project.scene(id) else { continue };
                    let meta = scene.meta();
                    let mut threads = meta.threads.clone();
                    threads.extend(depicted_threads.get(id).into_iter().flatten().cloned());
                    threads.retain(|t| thread_order.contains_key(t));
                    (meta.title.clone(), meta.time.as_ref(), meta.pov.clone(), Vec::new(), threads, false)
                }
            };
            sort_threads(&mut member_of);
            let (date, date_detail) = match &item.span {
                Some(span) => {
                    let (date, detail) = display(span, spec);
                    (Some(date), detail)
                }
                None => (None, None),
            };
            let place = match &item.item {
                TimeRef::Scene(id) => places.get(id).map(|place| Place {
                    level: project.level_name(place.section),
                    chapter: place.number,
                    scene: place.scene,
                    chapter_title: place.section.title.clone(),
                }),
                TimeRef::Event(_) => None,
            };
            let fuzzy = item.span.is_some_and(|s| {
                !s.is_instant() && matches!(s.precision, Precision::Year | Precision::Month | Precision::Range)
            });
            entries.push(Entry {
                unresolved: unresolved.get(&item.item).map(|why| (*why).clone()),
                item: item.item.clone(),
                title,
                span: item.span,
                date,
                date_detail,
                reading: item.reading,
                place,
                pov,
                participants,
                threads: member_of,
                stale,
                fuzzy,
                shift: None,
            });
        }
        mark_shifts(&mut entries);

        let index: HashMap<&TimeRef, usize> = entries.iter().enumerate().map(|(i, e)| (&e.item, i)).collect();
        let reading_order: Vec<usize> =
            timeline.reading_order().into_iter().filter_map(|item| index.get(&item.item).copied()).collect();

        // POV lanes in order of first appearance in reading order, then
        // unplaced scenes' POVs by name.
        let mut povs: Vec<Lane> = Vec::new();
        let scenes_read =
            reading_order.iter().filter_map(|&i| entries.get(i)).chain(entries.iter().filter(|e| e.reading.is_none()));
        for entry in scenes_read {
            if let Some(pov) = &entry.pov
                && !povs.iter().any(|lane| &lane.id == pov)
            {
                let name = project.entity(pov).map_or_else(
                    || {
                        if pov.as_str() == longhand_core::scene::NARRATOR_ID {
                            longhand_core::scene::NARRATOR_NAME.to_owned()
                        } else {
                            pov.to_string()
                        }
                    },
                    |e| e.meta().name.clone(),
                );
                povs.push(Lane { id: pov.clone(), name, color: None, color_index: povs.len() });
            }
        }
        // Thread lanes: main threads first, then subplots, then arcs, each
        // by title; colors by index among all threads (by id).
        let mut thread_lanes: Vec<(ThreadKind, Lane)> = (threads.values().enumerate())
            .map(|(i, t)| {
                let lane = Lane { id: t.id.clone(), name: t.title.clone(), color: t.color.clone(), color_index: i };
                (t.kind, lane)
            })
            .collect();
        let rank = |kind: ThreadKind| match kind {
            ThreadKind::Main => 0,
            ThreadKind::Subplot => 1,
            ThreadKind::Arc => 2,
        };
        thread_lanes.sort_by(|(a, x), (b, y)| rank(*a).cmp(&rank(*b)).then_with(|| x.name.cmp(&y.name)));
        let thread_lanes = thread_lanes.into_iter().map(|(_, lane)| lane).collect();

        let story = story_layout(&entries, calendars);
        let reading = reading_layout(&entries, &reading_order, calendars);
        let both = both_layout(&entries, &reading_order, calendars);
        let level = project.levels().chapter_level().name.clone();
        Self { entries, povs, threads: thread_lanes, story, reading, both, level }
    }
}

/// Mark dated, placed scenes told out of sequence. Walking scenes in story
/// order, the longest run whose reading positions rise is the main line
/// (preferring, among runs as long, the one that ends earliest in reading
/// order); a scene off it is a flashback if it's read after the next scene
/// on the main line, else a flash-forward.
#[expect(
    clippy::indexing_slicing,
    reason = "every index is below n, the length of scenes, length, previous and main; scenes holds indices of entries"
)]
fn mark_shifts(entries: &mut [Entry]) {
    let scenes: Vec<(usize, usize)> = (entries.iter().enumerate())
        .filter(|(_, e)| e.is_scene() && e.span.is_some())
        .filter_map(|(i, e)| Some((i, e.reading?)))
        .collect();
    let n = scenes.len();
    if n < 2 {
        return;
    }
    // Longest increasing subsequence, O(n²): fine for a novel's scenes.
    let mut length = vec![1usize; n];
    let mut previous: Vec<Option<usize>> = vec![None; n];
    for j in 0..n {
        for i in 0..j {
            let better = length[i] + 1 > length[j]
                || (length[i] + 1 == length[j] && previous[j].is_some_and(|p| scenes[i].1 < scenes[p].1));
            if scenes[i].1 < scenes[j].1 && better {
                length[j] = length[i] + 1;
                previous[j] = Some(i);
            }
        }
    }
    let best = (0..n).max_by(|&a, &b| length[a].cmp(&length[b]).then(scenes[b].1.cmp(&scenes[a].1)));
    let mut main = vec![false; n];
    let mut at = best;
    while let Some(i) = at {
        main[i] = true;
        at = previous[i];
    }
    for k in (0..n).filter(|&k| !main[k]) {
        let next_main = (k + 1..n).find(|&m| main[m]).map(|m| scenes[m].1);
        let reading = scenes[k].1;
        let shift = match next_main {
            Some(next) if reading > next => Shift::Flashback,
            _ => Shift::FlashForward,
        };
        entries[scenes[k].0].shift = Some(shift);
    }
}
