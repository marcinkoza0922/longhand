//! Story order and reading order of events and scenes (`docs/design.md`
//! §3, "Story order"), and thread membership.

use std::collections::BTreeMap;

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
        // Placeholder until the real one: nothing on the timeline.
        let _ = (calendars, events, scenes, reading);
        Self::default()
    }

    /// An item's story time.
    pub fn span(&self, item: &TimeRef) -> Option<Span> {
        self.spans.get(item).copied()
    }

    /// The items in reading order: scenes as placed, each followed by the
    /// events whose first depicting scene it is (in story order). Events
    /// no scene depicts and unplaced scenes are left out.
    pub fn reading_order(&self) -> Vec<&Item> {
        todo!("milestone 6: Timeline::reading_order")
    }
}

/// A thread's member events in thread order: those in its `events` list as
/// listed (if they exist), then the other events that name the thread, in
/// story order (`timeline.story`).
pub fn thread_members(thread: &Thread, events: &BTreeMap<Slug, Event>, timeline: &Timeline) -> Vec<Slug> {
    let _ = (thread, events, timeline);
    todo!("milestone 6: thread_members")
}
