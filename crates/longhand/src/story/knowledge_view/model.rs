//! What the knowledge matrix shows, taken from the project (the view
//! doesn't hold it), and the edits it makes to a fact.

use std::collections::HashMap;

use longhand_core::story::fact_groups::GroupKnowledgeSummary;
use longhand_core::story::knowledge::{self, Cell, Knowledge, Order, Step};
use longhand_core::story::records::{Anchor, Change, CharacterStates, Fact, KnowledgeState, READER};
use longhand_core::story::time::{TimeRef, TimeSpec};
use longhand_core::story::{Event, Span};
use longhand_core::{Project, Slug};

/// A column: someone with changes in any fact.
#[derive(Debug, Clone, PartialEq)]
pub struct Character {
    /// An entity id, or [`READER`].
    pub who: String,
    /// The entity's name, "Reader", or the id if there's no such entity.
    pub name: String,
    /// `who` names no entity (and isn't the reader).
    pub missing: bool,
}

impl Character {
    pub fn is_reader(&self) -> bool {
        self.who == READER
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    Start,
    Scene,
    Event,
    Date,
}

/// A scrubber position as shown.
#[derive(Debug, Clone, PartialEq)]
pub struct StepInfo {
    pub step: Step,
    pub kind: StepKind,
    pub title: String,
    /// Its story time ("14 Thaw 1182 AC", or the time's label).
    pub date: Option<String>,
    /// A placed scene's place in the manuscript: chapter title and its
    /// number in it ("Port Calder · 2").
    pub place: Option<String>,
}

/// The steps of one order, with the facts placed on them.
#[derive(Debug, Clone, Default)]
pub struct OrderSteps {
    pub knowledge: Knowledge,
    pub steps: Vec<StepInfo>,
}

/// Where a change lands in an order.
#[derive(Debug, Clone, PartialEq)]
pub enum Placement {
    At(usize),
    /// Not placed, and why.
    Unplaced(String),
}

struct SceneInfo {
    title: String,
    placed: bool,
    dated: bool,
}

struct EventInfo {
    title: String,
    dated: bool,
    /// Placed scenes that depict it.
    depicted: bool,
}

/// One Fact Group in the matrix, pointing at its member indices in `Matrix.facts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupEntry {
    pub id: Slug,
    pub name: String,
    pub fact_indices: Vec<usize>,
}

/// Everything the matrix shows.
pub struct Matrix {
    /// By id, as the binder lists them.
    pub facts: Vec<Fact>,
    /// Fact groups that have at least one fact, sorted by name.
    pub groups: Vec<GroupEntry>,
    /// By name, the reader last.
    pub characters: Vec<Character>,
    reading: OrderSteps,
    story: OrderSteps,
    scenes: HashMap<Slug, SceneInfo>,
    events: HashMap<Slug, EventInfo>,
    entity_names: HashMap<String, String>,
}

impl Matrix {
    pub fn build(project: &Project) -> Self {
        let timeline = project.timeline();
        let calendars = project.calendars();
        let date = |item: TimeRef, spec: Option<&TimeSpec>| -> Option<String> {
            if let Some(label) = spec.and_then(|s| s.label.as_ref()) {
                return Some(label.clone());
            }
            let span: Span = timeline.span(&item)?;
            Some(calendars.format(&span, spec.and_then(|s| s.calendar.as_ref())))
        };
        let placed: std::collections::HashSet<&Slug> = project.structure.scenes().collect();
        let scenes: HashMap<Slug, SceneInfo> = project
            .scenes()
            .map(|(id, scene)| {
                let dated = timeline.span(&TimeRef::Scene(id.clone())).is_some();
                (id.clone(), SceneInfo { title: scene.meta().title.clone(), placed: placed.contains(id), dated })
            })
            .collect();
        let all_events = project.records::<Event>();
        let events: HashMap<Slug, EventInfo> = all_events
            .iter()
            .map(|(id, event)| {
                let info = EventInfo {
                    title: event.title.clone(),
                    dated: timeline.span(&TimeRef::Event(id.clone())).is_some(),
                    depicted: event.depicted_in.iter().any(|s| placed.contains(s)),
                };
                (id.clone(), info)
            })
            .collect();

        let step_info = |step: &Step| -> StepInfo {
            match step {
                Step::Start => StepInfo {
                    step: step.clone(),
                    kind: StepKind::Start,
                    title: "Start".into(),
                    date: None,
                    place: None,
                },
                Step::Scene(id) => {
                    let scene = project.scene(id);
                    let place = project.chapter_place(id).map(|p| format!("{} · {}", p.section.title, p.scene));
                    StepInfo {
                        step: step.clone(),
                        kind: StepKind::Scene,
                        title: scene.map_or_else(|| id.to_string(), |s| s.meta().title.clone()),
                        date: date(TimeRef::Scene(id.clone()), scene.and_then(|s| s.meta().time.as_ref())),
                        place,
                    }
                }
                Step::Event(id) => {
                    let event = all_events.get(id);
                    StepInfo {
                        step: step.clone(),
                        kind: StepKind::Event,
                        title: event.map_or_else(|| id.to_string(), |e| e.title.clone()),
                        date: date(TimeRef::Event(id.clone()), event.and_then(|e| e.time.as_ref())),
                        place: None,
                    }
                }
                Step::Date { at, calendar } => {
                    let formatted = calendars
                        .span(at, calendar.as_ref())
                        .map_or_else(|_| at.clone(), |s| calendars.format(&s, calendar.as_ref()));
                    StepInfo {
                        step: step.clone(),
                        kind: StepKind::Date,
                        title: formatted.clone(),
                        date: Some(formatted),
                        place: None,
                    }
                }
            }
        };
        let order_steps = |order: Order| {
            let knowledge = project.knowledge(order, &timeline);
            let steps = knowledge.steps.iter().map(step_info).collect();
            OrderSteps { knowledge, steps }
        };

        let facts: Vec<Fact> = project.records::<Fact>().values().cloned().collect();
        let mut groups: Vec<GroupEntry> = project
            .fact_groups()
            .values()
            .filter_map(|g| {
                let fact_indices: Vec<usize> = facts
                    .iter()
                    .enumerate()
                    .filter_map(|(ix, f)| (f.group.as_ref() == Some(&g.id)).then_some(ix))
                    .collect();
                (!fact_indices.is_empty()).then(|| GroupEntry {
                    id: g.id.clone(),
                    name: g.name.clone(),
                    fact_indices,
                })
            })
            .collect();
        groups.sort_by_key(|g| g.name.to_lowercase());
        let entity_names: HashMap<String, String> =
            project.entities().map(|(id, e)| (id.to_string(), e.meta().name.clone())).collect();
        let mut characters: Vec<Character> = knowledge::characters(&facts)
            .into_iter()
            .map(|who| {
                let reader = who == READER;
                let name = entity_names.get(&who).cloned();
                Character {
                    missing: !reader && name.is_none(),
                    name: if reader { "Reader".into() } else { name.unwrap_or_else(|| who.clone()) },
                    who,
                }
            })
            .collect();
        characters.sort_by_cached_key(|c| (c.is_reader(), c.name.to_lowercase(), c.who.clone()));

        Self {
            facts,
            groups,
            characters,
            reading: order_steps(Order::Reading),
            story: order_steps(Order::Story),
            scenes,
            events,
            entity_names,
        }
    }

    pub fn order(&self, order: Order) -> &OrderSteps {
        match order {
            Order::Reading => &self.reading,
            Order::Story => &self.story,
        }
    }

    /// The state of row `fact`, column `character` at `step`; unaware, with
    /// no changes, for a row or column that isn't there.
    pub fn cell(&self, order: Order, fact: usize, character: usize, step: usize) -> Cell {
        match (self.facts.get(fact), self.characters.get(character)) {
            (Some(fact), Some(character)) => self.order(order).knowledge.cell(fact, &character.who, step),
            _ => Cell { state: KnowledgeState::Unaware, change: None, unplaced: 0 },
        }
    }

    /// Rollup completeness summary for `groups[group_ix]` and `characters[col]` at `step`.
    pub fn group_summary(&self, order: Order, group_ix: usize, col: usize, step: usize) -> GroupKnowledgeSummary {
        let Some(group) = self.groups.get(group_ix) else {
            return GroupKnowledgeSummary::from_states(std::iter::empty());
        };
        let states = group.fact_indices.iter().map(|&fi| self.cell(order, fi, col, step).state);
        GroupKnowledgeSummary::from_states(states)
    }

    /// Whether the reader knows or suspects more than the character does
    /// (dramatic irony). Only for characters the fact has states for: the
    /// others aren't involved in it.
    pub fn irony(&self, order: Order, fact: usize, character: usize, step: usize) -> bool {
        let (Some(who), Some(fact)) = (self.characters.get(character), self.facts.get(fact)) else { return false };
        if who.is_reader() || !fact.states.iter().any(|s| s.who == who.who) {
            return false;
        }
        let k = &self.order(order).knowledge;
        let reader = k.cell(fact, READER, step).state;
        let theirs = k.cell(fact, &who.who, step).state;
        rank(reader) > rank(theirs)
    }

    /// Where a character's change lands in an order, or why it can't be
    /// placed.
    pub fn placement(&self, order: Order, fact: usize, who: &str, change: usize) -> Placement {
        let Some(fact) = self.facts.get(fact) else { return Placement::Unplaced("no such fact".into()) };
        let k = &self.order(order).knowledge;
        if let Some(step) = k.change_step(&fact.id, who, change) {
            return Placement::At(step);
        }
        let Some(states) = fact.states.iter().find(|s| s.who == who) else {
            return Placement::Unplaced("no such change".into());
        };
        let reason = match states.changes.get(change).and_then(Change::anchor) {
            None => "it needs exactly one of from = \"start\", at_scene and at_event".to_owned(),
            Some(Anchor::Start) => "the start is always placed".to_owned(),
            Some(Anchor::Scene(id)) => match (self.scenes.get(&id), order) {
                (None, _) => format!("there's no scene {id}"),
                (Some(s), Order::Reading) if !s.placed => "the scene isn't in the manuscript".into(),
                (Some(s), Order::Story) if !s.dated => "the scene has no story time".into(),
                _ => "the scene isn't on this order's steps".into(),
            },
            Some(Anchor::Event(id)) => match (self.events.get(&id), order) {
                (None, _) => format!("there's no event {id}"),
                (Some(e), Order::Reading) if !e.depicted => "no scene in the manuscript depicts the event".into(),
                (Some(e), Order::Story) if !e.dated => "the event has no story time".into(),
                _ => "the event isn't on this order's steps".into(),
            },
            Some(Anchor::Date { at, .. }) => match order {
                Order::Reading => "date-anchored changes only appear in story order".into(),
                Order::Story => format!("the date {at} doesn't resolve"),
            },
        };
        Placement::Unplaced(reason)
    }

    /// "the start", "scene The Letter", "event The Admiral receives Mara".
    pub fn anchor_label(&self, anchor: Option<&Anchor>) -> String {
        match anchor {
            None => "no anchor".into(),
            Some(Anchor::Start) => "from the start".into(),
            Some(Anchor::Scene(id)) => {
                format!("at scene {}", self.scenes.get(id).map_or_else(|| id.to_string(), |s| s.title.clone()))
            }
            Some(Anchor::Event(id)) => {
                format!("at event {}", self.events.get(id).map_or_else(|| id.to_string(), |e| e.title.clone()))
            }
            Some(Anchor::Date { at, calendar }) => match calendar {
                Some(cal) => format!("on {at} ({cal})"),
                None => format!("on {at}"),
            },
        }
    }

    /// A change's `source`: an entity's name, or the text as written.
    pub fn source_label(&self, source: &str) -> String {
        self.entity_names.get(source).cloned().unwrap_or_else(|| source.to_owned())
    }

    pub fn fact_index(&self, id: &Slug) -> Option<usize> {
        self.facts.iter().position(|f| &f.id == id)
    }

    pub fn character_index(&self, who: &str) -> Option<usize> {
        self.characters.iter().position(|c| c.who == who)
    }
}

/// How much a state amounts to knowing: unaware, mistaken and forgotten
/// are nothing; suspecting is something; knowing is all.
fn rank(state: KnowledgeState) -> u8 {
    match state {
        KnowledgeState::Unaware | KnowledgeState::BelievesFalse | KnowledgeState::Forgot => 0,
        KnowledgeState::Suspects => 1,
        KnowledgeState::Knows => 2,
    }
}

/// What a step anchors a new change to.
pub fn anchor_of(step: &Step) -> Anchor {
    match step {
        Step::Start => Anchor::Start,
        Step::Scene(id) => Anchor::Scene(id.clone()),
        Step::Event(id) => Anchor::Event(id.clone()),
        Step::Date { at, calendar } => Anchor::Date { at: at.clone(), calendar: calendar.clone() },
    }
}

/// The index of `who`'s change that takes effect exactly at `step` (the
/// one in effect there), if any.
pub fn change_at(knowledge: &Knowledge, fact: &Fact, who: &str, step: usize) -> Option<usize> {
    let change = knowledge.cell(fact, who, step).change?;
    (knowledge.change_step(&fact.id, who, change) == Some(step)).then_some(change)
}

/// `fact` with `who`'s state set to `state` at `step` of `knowledge`'s
/// order: the change that takes effect at that step gets the new state
/// (keeping its anchor, source and note; its belief only if the new state
/// is one that has a belief), or else a change anchored to the step is
/// added, after the changes placed before it. `None` if nothing would
/// change.
pub fn set_state(fact: &Fact, who: &str, knowledge: &Knowledge, step: usize, state: KnowledgeState) -> Option<Fact> {
    let mut fact = fact.clone();
    if let Some(i) = change_at(knowledge, &fact, who, step) {
        let states = fact.states.iter_mut().find(|s| s.who == who)?;
        let change = states.changes.get_mut(i)?;
        if change.state == state {
            return None;
        }
        change.state = state;
        if !matches!(state, KnowledgeState::Suspects | KnowledgeState::BelievesFalse) {
            change.belief = None;
        }
        return Some(fact);
    }
    if knowledge.cell(&fact, who, step).state == state {
        return None;
    }
    let anchor = anchor_of(knowledge.steps.get(step)?);
    let new = Change::new(state, anchor);
    match fact.states.iter_mut().find(|s| s.who == who) {
        Some(states) => {
            let count = states.changes.len();
            let at = (0..count)
                .find(|&i| knowledge.change_step(&fact.id, who, i).is_some_and(|s| s > step))
                .unwrap_or(count);
            states.changes.insert(at, new);
        }
        None => {
            let states = CharacterStates { who: who.to_owned(), changes: vec![new], extra: toml::Table::new() };
            // The reader stays last.
            let at = fact.states.iter().position(|s| s.who == READER && who != READER).unwrap_or(fact.states.len());
            fact.states.insert(at, states);
        }
    }
    Some(fact)
}

/// `fact` without `who`'s change that takes effect at `step` (and without
/// `who`'s `[[state]]` if that was their last change). `None` if there's
/// no change there.
pub fn remove_change(fact: &Fact, who: &str, knowledge: &Knowledge, step: usize) -> Option<Fact> {
    let i = change_at(knowledge, fact, who, step)?;
    let mut fact = fact.clone();
    let ix = fact.states.iter().position(|s| s.who == who)?;
    let states = fact.states.get_mut(ix)?;
    if i >= states.changes.len() {
        return None;
    }
    states.changes.remove(i);
    if states.changes.is_empty() && states.extra.is_empty() {
        fact.states.remove(ix);
    }
    Some(fact)
}

#[cfg(test)]
mod tests {
    use longhand_core::story::StoryRecord as _;
    use longhand_core::story::knowledge::{Knowledge, Order};
    use longhand_core::story::records::{Anchor, Change, CharacterStates, Fact, KnowledgeState, READER};
    use longhand_core::story::timeline::Timeline;

    use super::{remove_change, set_state};
    use longhand_core::Slug;

    fn slug(s: &str) -> Slug {
        Slug::new(s).unwrap()
    }

    fn fact() -> Fact {
        let mut fact = Fact::new(slug("f"), "Something.");
        let changes = vec![
            Change::new(KnowledgeState::Unaware, Anchor::Start),
            Change::new(KnowledgeState::Knows, Anchor::Scene(slug("c"))),
        ];
        fact.states.push(CharacterStates { who: "ana".into(), changes, extra: toml::Table::new() });
        let reader = vec![Change::new(KnowledgeState::Knows, Anchor::Scene(slug("a")))];
        fact.states.push(CharacterStates { who: READER.into(), changes: reader, extra: toml::Table::new() });
        fact
    }

    fn knowledge(fact: &Fact) -> Knowledge {
        let facts = [(fact.id.clone(), fact.clone())].into();
        Knowledge::build(
            Order::Reading,
            &Timeline::default(),
            &facts,
            &Default::default(),
            &[slug("a"), slug("b"), slug("c")],
            &Default::default(),
        )
    }

    #[test]
    fn setting_adds_in_order_or_replaces() {
        let f = fact();
        let k = knowledge(&f);
        // At b (step 2): added between the start and c.
        let set = set_state(&f, "ana", &k, 2, KnowledgeState::Suspects).unwrap();
        assert_eq!(set.states[0].changes[1], Change::new(KnowledgeState::Suspects, Anchor::Scene(slug("b"))));
        assert_eq!(set.states[0].changes.len(), 3);
        // At c: replaced.
        let set = set_state(&f, "ana", &k, 3, KnowledgeState::Forgot).unwrap();
        assert_eq!(set.states[0].changes[1], Change::new(KnowledgeState::Forgot, Anchor::Scene(slug("c"))));
        // The state already in effect: nothing to do.
        assert_eq!(set_state(&f, "ana", &k, 1, KnowledgeState::Unaware), None);
        // Someone new comes before the reader.
        let set = set_state(&f, "ben", &k, 0, KnowledgeState::Knows).unwrap();
        assert_eq!(set.states[1].who, "ben");
        assert_eq!(set.states[1].changes, [Change::new(KnowledgeState::Knows, Anchor::Start)]);
        assert_eq!(set.states[2].who, READER);
    }

    #[test]
    fn removing_the_last_change_removes_the_character() {
        let f = fact();
        let k = knowledge(&f);
        assert_eq!(remove_change(&f, "ana", &k, 2), None, "no change at b");
        let removed = remove_change(&f, READER, &k, 1).unwrap();
        assert_eq!(removed.states.len(), 1);
        let removed = remove_change(&f, "ana", &k, 3).unwrap();
        assert_eq!(removed.states[0].changes, [Change::new(KnowledgeState::Unaware, Anchor::Start)]);
    }
}
