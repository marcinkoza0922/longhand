//! Who knows what, when: each character's state of each fact at a position
//! in the story (`docs/design/file-formats/story-records.md`, "Knowledge").

use std::collections::{BTreeMap, HashMap};

use super::records::{Anchor, Change, Event, Fact, KnowledgeState};
use super::time::TimeRef;
use super::timeline::Timeline;
use crate::Slug;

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
    placed: BTreeMap<(Slug, String), Vec<Option<usize>>>,
}

impl Knowledge {
    /// Place every fact's changes on the steps of `order`. A change at a
    /// scene happens at that scene; at an event, in reading order, at the
    /// event's first depicting scene, in story order at the event; at a
    /// scene, in story order, at the scene. `from = "start"` is step 0.
    pub fn build(
        order: Order,
        timeline: &Timeline,
        facts: &BTreeMap<Slug, Fact>,
        events: &BTreeMap<Slug, Event>,
        reading: &[Slug],
    ) -> Self {
        let mut steps = vec![Step::Start];
        match order {
            Order::Reading => steps.extend(reading.iter().cloned().map(Step::Scene)),
            Order::Story => {
                steps.extend(timeline.story.iter().filter(|item| item.span.is_some()).map(|item| match &item.item {
                    TimeRef::Event(id) => Step::Event(id.clone()),
                    TimeRef::Scene(id) => Step::Scene(id.clone()),
                }))
            }
        }
        let mut index: HashMap<&Step, usize> = HashMap::new();
        for (i, step) in steps.iter().enumerate() {
            index.entry(step).or_insert(i);
        }
        let step_of = |step: Step| index.get(&step).copied();
        let place = |change: &Change| match change.anchor()? {
            Anchor::Start => Some(0),
            Anchor::Scene(scene) => step_of(Step::Scene(scene)),
            Anchor::Event(event) => match order {
                Order::Story => step_of(Step::Event(event)),
                // At the event's first depicting scene.
                Order::Reading => {
                    events.get(&event)?.depicted_in.iter().filter_map(|scene| step_of(Step::Scene(scene.clone()))).min()
                }
            },
        };
        let mut placed = BTreeMap::new();
        for fact in facts.values() {
            for states in &fact.states {
                // A character listed twice: the first `[[state]]` counts, as in `cell`.
                placed
                    .entry((fact.id.clone(), states.who.clone()))
                    .or_insert_with(|| states.changes.iter().map(place).collect());
            }
        }
        Self { order, steps, placed }
    }

    /// The state of `who` regarding `fact` at step `step`: the last change
    /// placed at or before it (later in the file wins a tie).
    /// A fact this wasn't built with has all its changes unplaced.
    pub fn cell(&self, fact: &Fact, who: &str, step: usize) -> Cell {
        let count = fact.states.iter().find(|states| states.who == who).map_or(0, |states| states.changes.len());
        let placed = self.placed.get(&(fact.id.clone(), who.to_owned()));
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
        let state = change.and_then(|i| Some(fact.states.iter().find(|s| s.who == who)?.changes.get(i)?.state));
        Cell { state: state.unwrap_or(KnowledgeState::Unaware), change, unplaced }
    }

    /// The step of a fact's character's change, if placed.
    pub fn change_step(&self, fact: &Slug, who: &str, change: usize) -> Option<usize> {
        self.placed.get(&(fact.clone(), who.to_owned()))?.get(change).copied().flatten()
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

#[cfg(test)]
mod tests;
