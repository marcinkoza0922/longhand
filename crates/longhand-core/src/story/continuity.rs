//! What the viewpoint character and the reader know in a document, and what
//! would change if the manuscript were rearranged.

use std::collections::HashMap;

use super::knowledge::{Knowledge, Order, Step};
use super::records::{Change, Event, Fact, KnowledgeState, READER};
use super::timeline::Timeline;
use crate::structure::Structure;
use crate::{Project, Slug};

/// An absent history is different from an explicit "unaware". A conflict
/// means two different states took effect at the same step.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Answer {
    Unknown,
    State(KnowledgeState),
    Conflict,
}

impl Answer {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::State(state) => state.label(),
            Self::Conflict => "Conflicting states",
        }
    }
}

#[derive(Debug)]
pub struct Evidence<'a> {
    pub answer: Answer,
    /// The matrix's effective change, including belief, source and anchor.
    pub change: Option<&'a Change>,
    pub unplaced: usize,
    /// Document ID at the effective step. In reading order an event
    /// takes the ID of the first document depicting it.
    pub scene: Option<&'a Slug>,
    pub here: bool,
}

/// The matrix at one step of one order.
#[derive(Clone, Copy)]
pub struct Position<'a> {
    knowledge: &'a Knowledge,
    step: usize,
}

impl Position<'_> {
    pub fn order(self) -> Order {
        self.knowledge.order
    }

    pub fn evidence<'a>(&'a self, fact: &'a Fact, who: &str) -> Evidence<'a> {
        let history = fact.states.iter().find(|s| s.who == who);
        let changes = history.map(|s| s.changes.as_slice()).unwrap_or_default();
        let cell = self.knowledge.cell(fact, who, self.step);
        let at = |index| self.knowledge.change_step(&fact.id, who, index);
        let placed = cell.change.and_then(at);
        let conflict =
            placed.is_some() && changes.iter().enumerate().any(|(i, c)| c.state != cell.state && at(i) == placed);
        let answer = if conflict {
            Answer::Conflict
        } else if changes.is_empty() || (placed.is_none() && cell.unplaced > 0) {
            Answer::Unknown
        } else {
            Answer::State(cell.state)
        };
        let scene = match placed.and_then(|p| self.knowledge.steps.get(p)) {
            Some(Step::Scene(id)) => Some(id),
            Some(Step::Start | Step::Event(_) | Step::Date { .. }) | None => None,
        };
        Evidence {
            answer,
            change: cell.change.and_then(|i| changes.get(i)),
            unplaced: cell.unplaced,
            scene,
            here: placed == Some(self.step),
        }
    }
}

/// Build each order once, even when comparing every document in a book.
pub struct Continuity {
    reading: Knowledge,
    story: Knowledge,
    places: HashMap<Slug, (Option<usize>, Option<usize>)>,
}

impl Continuity {
    pub fn new(project: &Project, timeline: &Timeline) -> Self {
        Self::in_order(project, timeline, &project.reading_order())
    }

    fn in_order(project: &Project, timeline: &Timeline, document_ids: &[Slug]) -> Self {
        let build = |order| {
            Knowledge::build(
                order,
                timeline,
                project.records::<Fact>(),
                project.records::<Event>(),
                document_ids,
                project.calendars(),
            )
        };
        let reading = build(Order::Reading);
        let story = build(Order::Story);
        let mut places = HashMap::new();
        for (index, step) in reading.steps.iter().enumerate() {
            if let Step::Scene(id) = step {
                places.entry(id.clone()).or_insert((Some(index), None));
            }
        }
        for (index, step) in story.steps.iter().enumerate() {
            if let Step::Scene(id) = step {
                places.entry(id.clone()).or_default().1 = Some(index);
            }
        }
        Self { reading, story, places }
    }

    /// The reader always follows reading order. A POV follows story
    /// time, falling back to reading order for an undated document.
    /// See the flashback example in `docs/spec/story.md#story-011`.
    pub fn position(&self, document_id: &Slug, who: &str) -> Option<Position<'_>> {
        let &(reading, story) = self.places.get(document_id)?;
        if who != READER
            && let Some(step) = story
        {
            return Some(Position { knowledge: &self.story, step });
        }
        Some(Position { knowledge: &self.reading, step: reading? })
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Impact {
    pub scene: Slug,
    pub fact: Slug,
    pub who: String,
    pub before: Answer,
    pub after: Answer,
}

impl Project {
    /// Compare by document ID, including documents a move crosses. Rebuild
    /// story order too, since reading position breaks ties in dates.
    pub fn continuity_changes(&self, proposed: &Structure) -> Vec<Impact> {
        let facts = self.records::<Fact>();
        if facts.is_empty() {
            return Vec::new();
        }
        let old = self.reading_order();
        let new: Vec<_> = proposed.documents().filter(|id| self.document(id).is_some()).cloned().collect();
        if old == new {
            return Vec::new();
        }
        let build = |ids: &[Slug]| Continuity::in_order(self, &self.timeline_in(ids, None), ids);
        let (before, after) = (build(&old), build(&new));
        let mut changes = Vec::new();
        for document_id in &new {
            let pov = self.document(document_id).and_then(|doc| doc.meta().pov.as_ref()).map(Slug::as_str);
            for who in [Some(READER), pov].into_iter().flatten() {
                let (Some(from), Some(to)) = (before.position(document_id, who), after.position(document_id, who)) else {
                    continue;
                };
                for fact in facts.values().filter(|f| f.states.iter().any(|s| s.who == who)) {
                    let before = from.evidence(fact, who).answer;
                    let after = to.evidence(fact, who).answer;
                    if before != after {
                        changes.push(Impact {
                            scene: document_id.clone(),
                            fact: fact.id.clone(),
                            who: who.to_owned(),
                            before,
                            after,
                        });
                    }
                }
            }
        }
        changes
    }
}
