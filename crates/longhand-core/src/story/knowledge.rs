//! Who knows what, when: each character's state of each fact at a position
//! in the story (`docs/design.md` §3, "Knowledge").

use std::collections::BTreeMap;

use super::records::{Event, Fact, KnowledgeState};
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
        // Placeholder until the real one: only the start.
        let _ = (timeline, facts, events, reading);
        Self { order, steps: vec![Step::Start], placed: BTreeMap::new() }
    }

    /// The state of `who` regarding `fact` at step `step`: the last change
    /// placed at or before it (later in the file wins a tie).
    pub fn cell(&self, fact: &Fact, who: &str, step: usize) -> Cell {
        let _ = (fact, who, step);
        todo!("milestone 6: Knowledge::cell")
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
