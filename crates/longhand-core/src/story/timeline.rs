//! Story order and reading order of events and scenes
//! (`docs/design/file-formats/story-records.md`, "Story order"), and thread
//! membership.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::calendar::Calendars;
use super::records::{Event, Thread};
use super::time::{Span, TimeRef, TimeSpec};
use crate::Slug;

/// What the timeline needs of a scene.
#[derive(Debug, Clone, Copy)]
pub struct SceneTime<'a> {
    pub id: &'a Slug,
    pub title: &'a str,
    pub time: Option<&'a TimeSpec>,
    /// The scene's frontmatter `threads`.
    pub threads: &'a [Slug],
    pub pov: Option<&'a Slug>,
}

/// An event or a scene on the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub item: TimeRef,
    /// Its story time; `None` if undated (or unresolved).
    pub span: Option<Span>,
    /// Its place in reading order: a scene's index among the placed scenes;
    /// an event's first depicting scene's. `None` if neither.
    pub reading: Option<usize>,
}

/// The resolved timeline of a project.
#[derive(Debug, Clone, Default)]
pub struct Timeline {
    /// Every event and scene: those with a story time in story order (by
    /// start, then end, then reading order, then title), then the undated
    /// ones in reading order (events no scene depicts last, by title).
    pub story: Vec<Item>,
    /// Times that didn't resolve, with why: a bad date, an unknown
    /// calendar, a missing reference, a cycle of relative times.
    pub unresolved: Vec<(TimeRef, String)>,
    spans: BTreeMap<TimeRef, Span>,
}

impl Timeline {
    /// Resolve every event's and scene's time. `reading` is the placed
    /// scenes in reading order; scenes not in it (unplaced) are on the
    /// timeline too, with no reading position. Relative times are resolved
    /// through what they refer to; a cycle leaves each time in it
    /// unresolved.
    ///
    /// A scene's story time is its own `time`, or else the smallest span
    /// covering the events that list it in `depicted_in`.
    pub fn build(
        calendars: &Calendars,
        events: &BTreeMap<Slug, Event>,
        scenes: &[SceneTime<'_>],
        reading: &[Slug],
    ) -> Self {
        let positions = first_positions(reading);
        let mut depicting: BTreeMap<&Slug, Vec<&Slug>> = BTreeMap::new();
        for (id, event) in events {
            for scene in &event.depicted_in {
                depicting.entry(scene).or_default().push(id);
            }
        }
        let mut resolver = Resolver {
            calendars,
            events,
            scenes: scenes.iter().map(|scene| (scene.id, *scene)).collect(),
            depicting,
            results: BTreeMap::new(),
            stack: Vec::new(),
        };

        // Each item with what it sorts by: its kind (a scene before an
        // event on a tie) and title.
        let mut items: Vec<(Item, bool, &str)> = Vec::new();
        for (id, event) in events {
            let item = TimeRef::Event(id.clone());
            let span = resolver.resolve(&item).ok().flatten();
            let reading = event.depicted_in.iter().filter_map(|scene| positions.get(scene).copied()).min();
            items.push((Item { item, span, reading }, true, &event.title));
        }
        let mut seen = HashSet::new();
        for scene in scenes.iter().filter(|scene| seen.insert(scene.id)) {
            let item = TimeRef::Scene(scene.id.clone());
            let span = resolver.resolve(&item).ok().flatten();
            items.push((Item { item, span, reading: positions.get(scene.id).copied() }, false, scene.title));
        }
        items.sort_by(|a, b| sort_key(a).cmp(&sort_key(b)));

        let story: Vec<Item> = items.into_iter().map(|(item, ..)| item).collect();
        let unresolved = story
            .iter()
            .filter_map(|item| match resolver.results.get(&item.item) {
                Some(Err(message)) => Some((item.item.clone(), message.clone())),
                _ => None,
            })
            .collect();
        let spans = story.iter().filter_map(|item| Some((item.item.clone(), item.span?))).collect();
        Self { story, unresolved, spans }
    }

    /// An item's story time.
    pub fn span(&self, item: &TimeRef) -> Option<Span> {
        self.spans.get(item).copied()
    }

    /// The items in reading order: scenes as placed, each followed by the
    /// events whose first depicting scene it is (in story order). Events
    /// no scene depicts and unplaced scenes are left out.
    pub fn reading_order(&self) -> Vec<&Item> {
        let mut placed: Vec<(usize, bool, usize, &Item)> = (self.story.iter().enumerate())
            .filter_map(|(i, item)| Some((item.reading?, matches!(item.item, TimeRef::Event(_)), i, item)))
            .collect();
        placed.sort_by_key(|&(reading, is_event, story, _)| (reading, is_event, story));
        placed.into_iter().map(|(.., item)| item).collect()
    }
}

/// Dated items first, by start, then end; then by reading position
/// (unplaced last), a scene before an event, title, and id.
#[expect(clippy::type_complexity, reason = "a sort key tuple, read field by field above")]
fn sort_key<'k>(
    (item, is_event, title): &'k (Item, bool, &str),
) -> (bool, Option<(i64, i64)>, bool, Option<usize>, bool, &'k str, &'k TimeRef) {
    let span = item.span.map(|s| (s.start, s.end));
    (span.is_none(), span, item.reading.is_none(), item.reading, *is_event, title, &item.item)
}

/// Each scene's index in reading order (its first, if listed twice).
fn first_positions(reading: &[Slug]) -> HashMap<&Slug, usize> {
    let mut positions = HashMap::new();
    for (i, scene) in reading.iter().enumerate() {
        positions.entry(scene).or_insert(i);
    }
    positions
}

/// Resolves story times, each once, following relative times and scenes'
/// depicted events, and finding cycles among them.
struct Resolver<'a> {
    calendars: &'a Calendars,
    events: &'a BTreeMap<Slug, Event>,
    scenes: BTreeMap<&'a Slug, SceneTime<'a>>,
    /// Scene → the events that list it in `depicted_in`.
    depicting: BTreeMap<&'a Slug, Vec<&'a Slug>>,
    /// Each item's story time once known: `Ok(None)` if it has none, an
    /// error if it didn't resolve.
    results: BTreeMap<TimeRef, Result<Option<Span>, String>>,
    /// The items being resolved, innermost last, to find a cycle.
    stack: Vec<TimeRef>,
}

impl Resolver<'_> {
    /// An item's story time (`None` if it has none), or `Err` if it didn't
    /// resolve; the reason is in `results`.
    fn resolve(&mut self, item: &TimeRef) -> Result<Option<Span>, ()> {
        if let Some(result) = self.results.get(item) {
            return result.clone().map_err(drop);
        }
        if let Some(pos) = self.stack.iter().position(|i| i == item) {
            let cycle = self.stack.split_off(pos);
            let path = cycle.iter().chain([item]).map(TimeRef::to_string).collect::<Vec<_>>().join(" → ");
            let message = format!("Its time goes round in a circle: {path}.");
            for in_cycle in &cycle {
                self.results.insert(in_cycle.clone(), Err(message.clone()));
            }
            self.stack.extend(cycle);
            return Err(());
        }
        self.stack.push(item.clone());
        let result = self.compute(item);
        self.stack.pop();
        // An item in a cycle already has the cycle as its reason.
        let result = self.results.entry(item.clone()).or_insert(result);
        result.clone().map_err(drop)
    }

    fn compute(&mut self, item: &TimeRef) -> Result<Option<Span>, String> {
        match item {
            TimeRef::Event(id) => match self.events.get(id).and_then(|event| event.time.as_ref()) {
                Some(spec) => self.resolve_spec(spec).map(Some),
                None => Ok(None),
            },
            TimeRef::Scene(id) => match self.scenes.get(id).and_then(|scene| scene.time) {
                Some(spec) => self.resolve_spec(spec).map(Some),
                None => Ok(self.depicted_hull(id)),
            },
        }
    }

    /// A time, resolving what it's relative to first.
    fn resolve_spec(&mut self, spec: &TimeSpec) -> Result<Span, String> {
        spec.check()?;
        let referenced = match spec.reference() {
            None => None,
            Some(reference) => {
                let exists = match &reference {
                    TimeRef::Event(id) => self.events.contains_key(id),
                    TimeRef::Scene(id) => self.scenes.contains_key(id),
                };
                if !exists {
                    return Err(format!("It's relative to {reference}, which doesn't exist."));
                }
                match self.resolve(&reference) {
                    Ok(Some(span)) => Some(span),
                    Ok(None) => return Err(format!("It's relative to {reference}, which has no time.")),
                    Err(()) => return Err(format!("It's relative to {reference}, whose time didn't resolve.")),
                }
            }
        };
        spec.resolve(self.calendars, referenced.as_ref())
    }

    /// The smallest span covering the dated events that depict a scene.
    fn depicted_hull(&mut self, scene: &Slug) -> Option<Span> {
        let events: Vec<Slug> = self.depicting.get(scene).into_iter().flatten().map(|&id| id.clone()).collect();
        events
            .into_iter()
            .filter_map(|event| self.resolve(&TimeRef::Event(event)).ok().flatten())
            .reduce(|a, b| a.hull(&b))
    }
}

/// A thread's member events in thread order: those in its `events` list as
/// listed (if they exist), then the other events that name the thread, in
/// story order (`timeline.story`).
pub fn thread_members(thread: &Thread, events: &BTreeMap<Slug, Event>, timeline: &Timeline) -> Vec<Slug> {
    let mut members = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |id: &Slug| {
        if seen.insert(id.clone()) {
            members.push(id.clone());
        }
    };
    for id in thread.events.iter().filter(|id| events.contains_key(*id)) {
        add(id);
    }
    let names_thread = |id: &Slug| events.get(id).is_some_and(|event| event.threads.contains(&thread.id));
    for item in &timeline.story {
        if let TimeRef::Event(id) = &item.item
            && names_thread(id)
        {
            add(id);
        }
    }
    // Events the timeline was built without, if any.
    for id in events.keys().filter(|id| names_thread(id)) {
        add(id);
    }
    members
}

#[cfg(test)]
mod tests;
