//! Story order and reading order of events and documents
//! (`docs/design/file-formats/story-records.md`, "Story order"), and thread
//! membership.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::calendar::Calendars;
use super::records::{Event, Thread};
use super::time::{Span, TimeRef, TimeSpec};
use crate::Slug;

/// A document's timeline data, keyed by the ID of its prose file.
#[derive(Debug, Clone, Copy)]
pub struct DocumentTime<'a> {
    pub id: &'a Slug,
    pub title: &'a str,
    pub time: Option<&'a TimeSpec>,
    /// The document's `threads` field.
    pub threads: &'a [Slug],
    pub pov: Option<&'a Slug>,
}

/// An event or a document on the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub item: TimeRef,
    /// Its story time; `None` if undated (or unresolved).
    pub span: Option<Span>,
    /// The document's index in reading order. An event takes the earliest
    /// index of any document depicting it. Either can lack a reading position.
    pub reading: Option<usize>,
}

/// The resolved timeline of a project.
#[derive(Debug, Clone, Default)]
pub struct Timeline {
    /// All documents and events, dated items first. See `sort_key` for ties.
    pub story: Vec<Item>,
    /// Times that didn't resolve, with why: a bad date, an unknown
    /// calendar, a missing reference, a cycle of relative times.
    pub unresolved: Vec<(TimeRef, String)>,
    spans: BTreeMap<TimeRef, Span>,
}

impl Timeline {
    /// Resolve document and event times. The project supplies active draft
    /// IDs in `reading`. Excluded and unplaced documents still appear on
    /// the timeline without reading positions (docs/spec/story.md#story-005).
    /// A cycle of relative times leaves every member unresolved.
    ///
    /// An explicit document time takes precedence even if it fails to
    /// resolve. Only documents without a time inherit the smallest span
    /// covering the dated events they depict (docs/spec/story.md#story-004).
    pub fn build(
        calendars: &Calendars,
        events: &BTreeMap<Slug, Event>,
        documents: &[DocumentTime<'_>],
        reading: &[Slug],
    ) -> Self {
        let positions = first_positions(reading);
        let mut depicting: BTreeMap<&Slug, Vec<&Slug>> = BTreeMap::new();
        for (id, event) in events {
            for document_id in &event.depicted_in {
                depicting.entry(document_id).or_default().push(id);
            }
        }
        let mut resolver = Resolver {
            calendars,
            events,
            scenes: documents.iter().map(|doc| (doc.id, *doc)).collect(),
            depicting,
            results: BTreeMap::new(),
            stack: Vec::new(),
        };

        // Keep the kind (document before event on a tie) and title for sorting.
        let mut items: Vec<(Item, bool, &str)> = Vec::new();
        for (id, event) in events {
            let item = TimeRef::Event(id.clone());
            let span = resolver.resolve(&item).ok().flatten();
            let reading = event.depicted_in.iter().filter_map(|id| positions.get(id).copied()).min();
            items.push((Item { item, span, reading }, true, &event.title));
        }
        let mut seen = HashSet::new();
        for doc in documents.iter().filter(|doc| seen.insert(doc.id)) {
            let item = TimeRef::Scene(doc.id.clone());
            let span = resolver.resolve(&item).ok().flatten();
            items.push((Item { item, span, reading: positions.get(doc.id).copied() }, false, doc.title));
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

    /// Each document in reading order followed by the events it first
    /// depicts, in story order. Omit items without a reading position.
    pub fn reading_order(&self) -> Vec<&Item> {
        let mut placed: Vec<(usize, bool, usize, &Item)> = (self.story.iter().enumerate())
            .filter_map(|(i, item)| Some((item.reading?, matches!(item.item, TimeRef::Event(_)), i, item)))
            .collect();
        placed.sort_by_key(|&(reading, is_event, story, _)| (reading, is_event, story));
        placed.into_iter().map(|(.., item)| item).collect()
    }
}

/// Sort dated items first by start and end. Break ties by reading position
/// (missing last), document before event, title and ID.
#[expect(clippy::type_complexity, reason = "a sort key tuple, read field by field above")]
fn sort_key<'k>(
    (item, is_event, title): &'k (Item, bool, &str),
) -> (bool, Option<(i64, i64)>, bool, Option<usize>, bool, &'k str, &'k TimeRef) {
    let span = item.span.map(|s| (s.start, s.end));
    (span.is_none(), span, item.reading.is_none(), item.reading, *is_event, title, &item.item)
}

/// Each document's first index in reading order.
fn first_positions(reading: &[Slug]) -> HashMap<&Slug, usize> {
    let mut positions = HashMap::new();
    for (i, id) in reading.iter().enumerate() {
        positions.entry(id).or_insert(i);
    }
    positions
}

/// Resolve each story time once, detecting cycles through relative times
/// and the events a document depicts.
struct Resolver<'a> {
    calendars: &'a Calendars,
    events: &'a BTreeMap<Slug, Event>,
    scenes: BTreeMap<&'a Slug, DocumentTime<'a>>,
    /// Document ID → events that list it in `depicted_in`.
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
            TimeRef::Scene(id) => match self.scenes.get(id).and_then(|doc| doc.time) {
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

    /// The smallest span covering the dated events depicted in this document.
    fn depicted_hull(&mut self, document_id: &Slug) -> Option<Span> {
        let events: Vec<Slug> = self.depicting.get(document_id).into_iter().flatten().map(|&id| id.clone()).collect();
        events
            .into_iter()
            .filter_map(|event| self.resolve(&TimeRef::Event(event)).ok().flatten())
            .reduce(|a, b| a.hull(&b))
    }
}

/// Only reciprocal links establish membership (docs/spec/story.md#story-007).
pub fn thread_members(thread: &Thread, events: &BTreeMap<Slug, Event>) -> Vec<Slug> {
    let mut seen = HashSet::new();
    thread.events.iter()
        .filter(|id| seen.insert(*id) && events.get(*id).is_some_and(|e| e.threads.contains(&thread.id)))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests;
