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
        Knowledge::build(
            order,
            timeline,
            &self.story.facts,
            &self.story.events,
            &self.reading_order(),
            &self.story.calendars,
        )
    }

    /// Direct, inherited (from enclosing sections), and event-derived threads for `scene_id`.
    pub fn scene_effective_threads(&self, scene_id: &Slug) -> (Vec<Slug>, Vec<Slug>, Vec<Slug>) {
        let direct = self.scene(scene_id).map(|s| s.meta().threads.clone()).unwrap_or_default();
        let mut inherited = Vec::new();
        if let Some(sec) = self.structure.section_of(scene_id) {
            let parents = self.structure.parents();
            let mut cur = self.structure.section_index(&sec.id);
            while let Some(ix) = cur {
                if let Some(section) = self.structure.sections.get(ix) {
                    for t in &section.threads {
                        if !inherited.contains(t) && !direct.contains(t) {
                            inherited.push(t.clone());
                        }
                    }
                }
                cur = parents.get(ix).copied().flatten();
            }
        }
        let mut from_events = Vec::new();
        for event in self.story.events.values() {
            if event.depicted_in.contains(scene_id) {
                for t in &event.threads {
                    if !from_events.contains(t) && !direct.contains(t) && !inherited.contains(t) {
                        from_events.push(t.clone());
                    }
                }
            }
        }
        for thread in self.story.threads.values() {
            let has = thread.events.iter().any(|ev| {
                self.story.events.get(ev).is_some_and(|e| e.depicted_in.contains(scene_id))
            });
            if has && !from_events.contains(&thread.id) && !direct.contains(&thread.id) && !inherited.contains(&thread.id) {
                from_events.push(thread.id.clone());
            }
        }
        (direct, inherited, from_events)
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

    /// The non-excluded placed documents that exist, in reading order.
    pub fn reading_order(&self) -> Vec<Slug> {
        self.structure
            .included_scenes()
            .into_iter()
            .filter(|s| self.scenes.contains_key(*s))
            .cloned()
            .collect()
    }
}
