//! What the records add up to: the timeline, knowledge, and story times
//! resolved against them.

use crate::scene::SceneMeta;
use crate::story::knowledge::{Knowledge, Order};
use crate::story::time::{Span, TimeRef, TimeSpec};
use crate::story::timeline::{SceneTime, Timeline};
use crate::{Project, Slug};

impl Project {
    /// Every event's and scene's story time, in story order.
    pub fn timeline(&self) -> Timeline {
        self.timeline_in(&self.reading_order(), None)
    }

    /// Include a scene's pending details while editing its date.
    pub fn timeline_with_scene(&self, meta: &SceneMeta) -> Timeline {
        self.timeline_in(&self.reading_order(), Some(meta))
    }

    pub(crate) fn timeline_in(&self, reading: &[Slug], pending: Option<&SceneMeta>) -> Timeline {
        let scenes: Vec<SceneTime<'_>> = (self.scenes.iter())
            .map(|(id, scene)| {
                let meta = pending.filter(|m| &m.id == id).unwrap_or_else(|| scene.meta());
                SceneTime {
                    id,
                    title: &meta.title,
                    time: meta.time.as_ref(),
                    threads: &meta.threads,
                    pov: meta.pov.as_ref(),
                }
            })
            .collect();
        Timeline::build(&self.story.calendars, &self.story.events, &scenes, reading)
    }

    /// Facts placed on the steps of an order.
    pub fn knowledge(&self, order: Order, timeline: &Timeline) -> Knowledge {
        Knowledge::build(order, timeline, &self.story.facts, &self.story.events, &self.reading_order())
    }

    /// Resolve a time as it would be in a record now (a relative time
    /// through the current timeline). Fails, in words, on a bad shape, an
    /// unknown calendar, a missing reference or one without a time, or a
    /// date the calendar doesn't have.
    pub fn resolve_time(&self, spec: &TimeSpec) -> Result<Span, String> {
        spec.check()?;
        if let Some(calendar) = &spec.calendar
            && self.calendars().get(calendar).is_none()
        {
            return Err(format!("there's no calendar {calendar}; the calendars are {}", self.calendar_list()));
        }
        let referenced = match spec.reference() {
            None => None,
            Some(reference) => {
                let (what, id, exists) = match &reference {
                    TimeRef::Event(id) => ("event", id, self.story.events.contains_key(id)),
                    TimeRef::Scene(id) => ("scene", id, self.scenes.contains_key(id)),
                };
                if !exists {
                    return Err(format!("the time is relative to the {what} {id}, which doesn't exist"));
                }
                let span = self.timeline().span(&reference);
                let span = span.ok_or_else(|| {
                    format!("the time is relative to the {what} {id}, which has no time (or one that doesn't resolve)")
                })?;
                Some(span)
            }
        };
        spec.resolve(&self.story.calendars, referenced.as_ref())
    }

    /// The calendars' ids for a message, the default first.
    pub(crate) fn calendar_list(&self) -> String {
        self.calendars().iter().map(|(id, _)| id.to_string()).collect::<Vec<_>>().join(", ")
    }

    /// The placed scenes that exist, in reading order.
    pub(crate) fn reading_order(&self) -> Vec<Slug> {
        self.structure.scenes().filter(|s| self.scenes.contains_key(*s)).cloned().collect()
    }
}
