//! Who knows what, when: each character's state of each fact at a position
//! in the story (`docs/design/file-formats/story-records.md`, "Knowledge").

use std::collections::{BTreeMap, HashMap};

use super::calendar::Calendars;
use super::records::{Anchor, Change, Event, Fact, KnowledgeState};
use super::time::TimeRef;
use super::timeline::Timeline;
use crate::entity::StoryPoint;
use crate::{Project, Slug};

/// Which order the story is stepped through.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Order {
    #[default]
    Reading,
    Story,
}

/// A position of the knowledge view's scrubber.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Step {
    /// Before the first scene: only `from = "start"` changes apply.
    Start,
    Scene(Slug),
    Event(Slug),
    /// A calendar date referenced by a fact change (`at_date`).
    Date { at: String, calendar: Option<Slug> },
}

/// A character's state of a fact at a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    /// `Unaware` before their first change.
    pub state: KnowledgeState,
    /// Which of the character's changes (index into
    /// [`crate::story::records::CharacterStates::changes`]) is in effect.
    pub change: Option<usize>,
    /// How many of their changes can't be placed in this order (an event
    /// no scene depicts, an undated scene, a missing scene or event).
    pub unplaced: usize,
}

/// Facts placed on the steps of one order.
#[derive(Debug, Clone, Default)]
pub struct Knowledge {
    pub order: Order,
    /// `Start`, then in reading order every placed scene; in story order
    /// every dated scene and event (`timeline.story`, dated ones).
    pub steps: Vec<Step>,
    /// For each fact and `who`, the step index of each change (`None` if
    /// it can't be placed), in the order the file lists them.
    placed: BTreeMap<Slug, BTreeMap<String, Vec<Option<usize>>>>,
}

impl Knowledge {
    /// Place every fact's changes on the steps of `order`. A change at a
    /// scene happens at that scene; at an event, in reading order, at the
    /// event's first depicting scene, in story order at the event; at a
    /// scene, in story order, at the scene; at a calendar date, in story
    /// order at that date's tick (unplaced in reading order). `from = "start"` is step 0.
    pub fn build(
        order: Order,
        timeline: &Timeline,
        facts: &BTreeMap<Slug, Fact>,
        events: &BTreeMap<Slug, Event>,
        reading: &[Slug],
        calendars: &Calendars,
    ) -> Self {
        let mut steps = vec![Step::Start];
        match order {
            Order::Reading => steps.extend(reading.iter().cloned().map(Step::Scene)),
            Order::Story => {
                // Merge dated timeline items and any valid `at_date` anchors from facts
                // in chronological order (date steps at the same tick come before scenes/events
                // so a change on that date is already active during a scene on that date).
                let mut story_steps: Vec<(i64, u8, usize, Step)> = Vec::new();
                let mut seen_dates: BTreeMap<(String, Option<Slug>), i64> = BTreeMap::new();
                for fact in facts.values() {
                    for states in &fact.states {
                        for change in &states.changes {
                            if let Some(Anchor::Date { at, calendar }) = change.anchor()
                                && let Ok(span) = calendars.span(&at, calendar.as_ref())
                            {
                                seen_dates.entry((at, calendar)).or_insert(span.start);
                            }
                        }
                    }
                }
                for (ix, ((at, calendar), tick)) in seen_dates.into_iter().enumerate() {
                    story_steps.push((tick, 0, ix, Step::Date { at, calendar }));
                }
                for (ix, item) in timeline.story.iter().enumerate() {
                    let Some(span) = item.span else { continue };
                    let step = match &item.item {
                        TimeRef::Event(id) => Step::Event(id.clone()),
                        TimeRef::Scene(id) => Step::Scene(id.clone()),
                    };
                    story_steps.push((span.start, 1, ix, step));
                }
                story_steps.sort_by_key(|(tick, kind, ix, _)| (*tick, *kind, *ix));
                steps.extend(story_steps.into_iter().map(|(_, _, _, step)| step));
            }
        }
        let mut scene_steps: HashMap<&Slug, usize> = HashMap::with_capacity(reading.len());
        let mut event_steps: HashMap<&Slug, usize> = HashMap::new();
        let mut date_steps: HashMap<(&str, Option<&Slug>), usize> = HashMap::new();
        for (i, step) in steps.iter().enumerate() {
            match step {
                Step::Start => {}
                Step::Scene(id) => {
                    scene_steps.entry(id).or_insert(i);
                }
                Step::Event(id) => {
                    event_steps.entry(id).or_insert(i);
                }
                Step::Date { at, calendar } => {
                    date_steps.entry((at.as_str(), calendar.as_ref())).or_insert(i);
                }
            }
        }
        let place = |change: &Change| match change.anchor()? {
            Anchor::Start => Some(0),
            Anchor::Scene(scene) => scene_steps.get(&scene).copied(),
            Anchor::Event(event) => match order {
                Order::Story => event_steps.get(&event).copied(),
                // At the event's first depicting scene.
                Order::Reading => {
                    events.get(&event)?.depicted_in.iter().filter_map(|scene| scene_steps.get(scene).copied()).min()
                }
            },
            Anchor::Date { at, calendar } => match order {
                Order::Story => date_steps.get(&(at.as_str(), calendar.as_ref())).copied(),
                Order::Reading => None,
            },
        };
        let mut placed: BTreeMap<Slug, BTreeMap<String, Vec<Option<usize>>>> = BTreeMap::new();
        for fact in facts.values() {
            let by_who = placed.entry(fact.id.clone()).or_default();
            for states in &fact.states {
                // A character listed twice: the first `[[state]]` counts, as in `cell`.
                by_who
                    .entry(states.who.clone())
                    .or_insert_with(|| states.changes.iter().map(place).collect());
            }
        }
        Self { order, steps, placed }
    }

    /// The state of `who` regarding `fact` at step `step`: the last change
    /// placed at or before it (later in the file wins a tie).
    /// A fact this wasn't built with has all its changes unplaced.
    pub fn cell(&self, fact: &Fact, who: &str, step: usize) -> Cell {
        let history = fact.states.iter().find(|states| states.who == who);
        let count = history.map_or(0, |states| states.changes.len());
        let placed = self.placed.get(&fact.id).and_then(|by_who| by_who.get(who));
        let steps = (0..count).map(|i| placed.and_then(|placed| placed.get(i).copied().flatten()));
        let mut in_effect: Option<(usize, usize)> = None;
        let mut unplaced = 0;
        for (i, at) in steps.enumerate() {
            match at {
                None => unplaced += 1,
                Some(at) if at <= step && in_effect.is_none_or(|(best, _)| at >= best) => in_effect = Some((at, i)),
                Some(_) => {}
            }
        }
        let change = in_effect.map(|(_, i)| i);
        let state = change.and_then(|i| Some(history?.changes.get(i)?.state));
        Cell { state: state.unwrap_or(KnowledgeState::Unaware), change, unplaced }
    }

    /// The step of a fact's character's change, if placed.
    pub fn change_step(&self, fact: &Slug, who: &str, change: usize) -> Option<usize> {
        self.placed.get(fact)?.get(who)?.get(change).copied().flatten()
    }

    /// The step a scene or event is at in this order, if any.
    pub fn step_of(&self, step: &Step) -> Option<usize> {
        self.steps.iter().position(|s| s == step)
    }
}

/// Everyone who has changes in any of the facts (entity ids, and
/// `@reader`), each once, `@reader` last.
pub fn characters<'a>(facts: impl IntoIterator<Item = &'a Fact>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for fact in facts {
        for states in &fact.states {
            if !out.contains(&states.who) {
                out.push(states.who.clone());
            }
        }
    }
    out.sort_by_key(|who| who == super::records::READER);
    out
}

/// Evaluate `who`'s state of `fact` at a [`StoryPoint`] (for Codex sheet
/// "View as of…" preview and knowledge queries). Uses story time when the
/// target point resolves to a tick, falling back to reading order for undated
/// scenes/events.
pub fn state_at_point<'a>(
    project: &Project,
    timeline: &Timeline,
    reading: &[Slug],
    fact: &'a Fact,
    who: &str,
    point: Option<&StoryPoint>,
) -> (KnowledgeState, Option<&'a Change>) {
    let Some(history) = fact.states.iter().find(|s| s.who == who) else {
        return (KnowledgeState::Unaware, None);
    };
    let Some(point) = point else {
        // No preview point: return latest change in story order (or last listed).
        let knowledge = project.knowledge(Order::Story, timeline);
        let last_step = knowledge.steps.len().saturating_sub(1);
        let cell = knowledge.cell(fact, who, last_step);
        if let Some(ix) = cell.change
            && let Some(change) = history.changes.get(ix)
        {
            return (change.state, Some(change));
        }
        return history.changes.last().map_or((KnowledgeState::Unaware, None), |c| (c.state, Some(c)));
    };
    let target_tick = match point {
        StoryPoint::Tick(t) => Some(*t),
        StoryPoint::Date { at, calendar } => project.calendars().span(at, calendar.as_ref()).ok().map(|s| s.start),
        StoryPoint::Event(ev) => timeline.span(&TimeRef::Event(ev.clone())).map(|s| s.start),
        StoryPoint::Scene(sc) => timeline.span(&TimeRef::Scene(sc.clone())).map(|s| s.start),
    };
    if let Some(target_tick) = target_tick {
        let mut best: Option<(i64, usize)> = None;
        for (ix, change) in history.changes.iter().enumerate() {
            let pos = match change.anchor() {
                Some(Anchor::Start) => Some(i64::MIN),
                Some(Anchor::Date { at, calendar }) => {
                    project.calendars().span(&at, calendar.as_ref()).ok().map(|s| s.start)
                }
                Some(Anchor::Event(ev)) => timeline.span(&TimeRef::Event(ev)).map(|s| s.start),
                Some(Anchor::Scene(sc)) => timeline.span(&TimeRef::Scene(sc)).map(|s| s.start),
                None => None,
            };
            if let Some(pos) = pos
                && pos <= target_tick
                && best.is_none_or(|(b, _)| pos >= b)
            {
                best = Some((pos, ix));
            }
        }
        return best
            .and_then(|(_, ix)| history.changes.get(ix))
            .map_or((KnowledgeState::Unaware, None), |c| (c.state, Some(c)));
    }
    // Undated scene/event fallback: evaluate on reading order.
    let target_reading = match point {
        StoryPoint::Scene(sc) => reading.iter().position(|s| s == sc),
        StoryPoint::Event(ev) => project
            .record::<Event>(ev)
            .and_then(|e| e.depicted_in.iter().filter_map(|s| reading.iter().position(|r| r == s)).min()),
        StoryPoint::Tick(_) | StoryPoint::Date { .. } => None,
    };
    let Some(target_pos) = target_reading else {
        return (KnowledgeState::Unaware, None);
    };
    let mut best: Option<(usize, usize)> = None;
    for (ix, change) in history.changes.iter().enumerate() {
        let pos = match change.anchor() {
            Some(Anchor::Start) => Some(0),
            Some(Anchor::Scene(sc)) => reading.iter().position(|s| s == &sc).map(|p| p + 1),
            Some(Anchor::Event(ev)) => project
                .record::<Event>(&ev)
                .and_then(|e| e.depicted_in.iter().filter_map(|s| reading.iter().position(|r| r == s)).min())
                .map(|p| p + 1),
            Some(Anchor::Date { .. }) | None => None,
        };
        if let Some(pos) = pos
            && pos <= target_pos + 1
            && best.is_none_or(|(b, _)| pos >= b)
        {
            best = Some((pos, ix));
        }
    }
    best.and_then(|(_, ix)| history.changes.get(ix)).map_or((KnowledgeState::Unaware, None), |c| (c.state, Some(c)))
}

#[cfg(test)]
mod tests;
