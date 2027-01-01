//! Reuse the story timeline for thread membership, event dates and knowledge steps.

use std::collections::{BTreeMap, BTreeSet};
use serde_json::json;

use super::{Input, Link, Scope, rows::Place};
use crate::story::knowledge::{Order, Step};
use crate::story::{Event, Fact, Thread, time::TimeRef};
use crate::{Project, Slug};

pub(super) fn events(p: &Project, selected: &BTreeSet<&Slug>, shared: bool, input: &mut Input) -> Result<(), String> {
    let timeline = p.timeline();
    for (id, event) in p.records::<Event>() {
        if !shared && !event.depicted_in.iter().any(|id| selected.contains(id)) {
            continue;
        }
        let span = timeline.span(&TimeRef::Event(id.clone()));
        let time = span.as_ref().map(|span| p.calendars().format(span, None));
        input.add(Link::record(id), json!({
            "event": id, "title": event.title, "time": time, "tick": span.map(|s| s.start), "participants": event.participants,
            "location": event.location, "depicted_in": event.depicted_in,
        }))?;
    }
    Ok(())
}

pub(super) fn threads(p: &Project, places: &[Place], input: &mut Input) -> Result<(), String> {
    let threads = p.records::<Thread>();
    let mut previous = BTreeMap::<_, &Place>::new();
    for place in places {
        if p.document(place.scene).is_none() {
            continue;
        }
        let (direct, inherited, derived) = p.document_effective_threads(place.scene);
        let ids: BTreeSet<_> = direct.iter().chain(&inherited).chain(&derived).collect();
        for id in ids {
            let Some((id, thread)) = threads.get_key_value(id) else { continue };
            let last = previous.insert((place.book, id), place);
            let words = last.and_then(Place::end).zip(place.start).map(|(a, b)| b.saturating_sub(a));
            let documents = last.and_then(|s| s.position).zip(place.position).map(|(a, b)| b.saturating_sub(a + 1));
            input.add(Link::document(format!("{id}/{}", place.scene), place.scene, None), json!({
                "thread": id, "scene": place.scene, "book": place.book, "title": thread.title,
                "position": place.position, "gap_words": words, "gap_scenes": documents,
            }))?;
        }
    }
    Ok(())
}

pub(super) fn knowledge(p: &Project, selected: &BTreeSet<&Slug>, scope: Scope, input: &mut Input) -> Result<(), String> {
    let knowledge = p.knowledge(Order::Reading, &p.timeline());
    for (id, fact) in p.records::<Fact>() {
        for states in &fact.states {
            for (index, change) in states.changes.iter().enumerate() {
                let step = knowledge.change_step(id, &states.who, index);
                let document_id = match step.and_then(|i| knowledge.steps.get(i)) {
                    Some(Step::Scene(id)) => Some(id),
                    Some(Step::Start | Step::Event(_) | Step::Date { .. }) | None => change.at_scene.as_ref(),
                };
                if scope != Scope::Project && !(document_id.is_some_and(|id| selected.contains(id))
                    || (scope == Scope::CurrentBook && step == Some(0))) {
                    continue;
                }
                input.add(Link::record(format!("{id}/{}/{index}", states.who)), json!({
                    "fact": id, "who": states.who, "scene": document_id, "event": change.at_event,
                    "step": step, "state": change.state.key(), "source": change.source,
                }))?;
            }
        }
    }
    input.rows.sort_by_key(|r| r.get("step").as_u64().unwrap_or(u64::MAX));
    Ok(())
}
