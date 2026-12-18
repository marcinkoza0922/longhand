//! What a record sheet (and the panel that chooses a date,
//! `crate::date_panel`) needs of the project, taken when it opens and each
//! time the project changes: names for references, choices for pickers,
//! enough of the timeline to resolve a time as it's typed, staleness.

use longhand_core::story::records::READER;
use longhand_core::story::stale::StaleReason;
use longhand_core::story::time::{Span, TimeRef, TimeSpec};
use longhand_core::story::timeline::Timeline;
use longhand_core::story::{Calendars, Event, PredicateCatalog, RecordRef, Thread};
use longhand_core::{Project, Slug};

use crate::create::Types;

/// What a reference points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    Entity,
    Scene,
    Event,
    Thread,
}

impl Target {
    pub fn noun(self) -> &'static str {
        match self {
            Self::Entity => "entry",
            Self::Scene => "scene",
            Self::Event => "event",
            Self::Thread => "thread",
        }
    }
}

/// Something a reference can point to: its id, the name to show, and a
/// detail (an entity's type, a scene's chapter, an event's date).
#[derive(Debug, Clone, PartialEq)]
pub struct Named {
    pub id: Slug,
    pub name: String,
    pub detail: String,
}

/// A snapshot of the project for one record's sheet.
#[derive(Debug, Clone, Default)]
pub struct Lookup {
    /// By name.
    pub entities: Vec<Named>,
    /// In reading order, then unplaced ones by title.
    pub scenes: Vec<Named>,
    /// In story order.
    pub events: Vec<Named>,
    /// By title.
    pub threads: Vec<Named>,
    /// Fact groups by name.
    pub fact_groups: Vec<Named>,
    pub predicates: PredicateCatalog,
    pub types: Types,
    calendars: Calendars,
    timeline: Timeline,
    /// The scenes that make the record stale, with their titles.
    pub stale: Vec<(Slug, String, StaleReason)>,
    /// For a thread: the events that name it, in story order.
    pub naming: Vec<Slug>,
}

impl Lookup {
    /// For the record `record` (which may not exist yet), if it's for one.
    pub fn new(project: &Project, record: Option<&RecordRef>) -> Self {
        let timeline = project.timeline();
        let calendars = project.calendars().clone();

        let mut entities: Vec<Named> = (project.entities())
            .map(|(id, entity)| {
                let meta = entity.meta();
                let ty = project.entity_type(&meta.kind).map_or(meta.kind.to_string(), |t| t.name.clone());
                Named { id: id.clone(), name: meta.name.clone(), detail: ty }
            })
            .collect();
        entities.sort_by_key(|e| e.name.to_lowercase());

        let structure = &project.structure;
        let mut scenes: Vec<Named> = structure
            .scenes()
            .filter_map(|id| {
                let scene = project.scene(id)?;
                let chapter = structure.section_of(id).map(|c| c.title.clone()).unwrap_or_default();
                Some(Named { id: id.clone(), name: scene.meta().title.clone(), detail: chapter })
            })
            .collect();
        let mut unplaced: Vec<Named> = (project.unplaced_scenes().into_iter())
            .filter_map(|id| {
                let title = project.scene(id)?.meta().title.clone();
                Some(Named { id: id.clone(), name: title, detail: "Unplaced".into() })
            })
            .collect();
        unplaced.sort_by_key(|s| s.name.to_lowercase());
        scenes.extend(unplaced);

        let records = project.records::<Event>();
        let mut events: Vec<Named> = Vec::new();
        for item in &timeline.story {
            if let TimeRef::Event(id) = &item.item
                && let Some(event) = records.get(id)
            {
                let detail = match (&event.time, item.span) {
                    (Some(time), Some(span)) => shown(&calendars, time, &span),
                    (Some(_), None) => "time doesn't resolve".into(),
                    (None, _) => "undated".into(),
                };
                events.push(Named { id: id.clone(), name: event.title.clone(), detail });
            }
        }

        let mut threads: Vec<Named> = (project.records::<Thread>().values())
            .map(|t| Named { id: t.id.clone(), name: t.title.clone(), detail: t.kind.label().into() })
            .collect();
        threads.sort_by_key(|t| t.name.to_lowercase());

        let mut fact_groups: Vec<Named> = project
            .fact_groups()
            .values()
            .map(|g| Named { id: g.id.clone(), name: g.name.clone(), detail: g.description.clone() })
            .collect();
        fact_groups.sort_by_key(|g| g.name.to_lowercase());

        let stale = record
            .and_then(|record| project.staleness(record))
            .map(|stale| stale.scenes)
            .unwrap_or_default()
            .into_iter()
            .map(|(scene, reason)| {
                let title = project.scene(&scene).map_or_else(|| scene.to_string(), |s| s.meta().title.clone());
                (scene, title, reason)
            })
            .collect();

        let naming = match record {
            Some(RecordRef::Thread(thread)) => events
                .iter()
                .filter(|e| records.get(&e.id).is_some_and(|event| event.threads.contains(thread)))
                .map(|e| e.id.clone())
                .collect(),
            Some(RecordRef::Entity(_) | RecordRef::Event(_) | RecordRef::Fact(_)) | None => Vec::new(),
        };

        let predicates = project.predicates().clone();
        let types = Types::of(project);
        Self { entities, scenes, events, threads, fact_groups, predicates, types, calendars, timeline, stale, naming }
    }

    pub fn list(&self, target: Target) -> &[Named] {
        match target {
            Target::Entity => &self.entities,
            Target::Scene => &self.scenes,
            Target::Event => &self.events,
            Target::Thread => &self.threads,
        }
    }

    pub fn get(&self, target: Target, id: &str) -> Option<&Named> {
        self.list(target).iter().find(|n| n.id.as_str() == id)
    }

    /// The name to show for a reference, and whether it exists.
    pub fn label(&self, target: Target, id: &str) -> (String, bool) {
        match self.get(target, id) {
            Some(named) => (named.name.clone(), true),
            None => (format!("{id} (missing)"), false),
        }
    }

    /// A fact's `who`: an entity, or the reader.
    pub fn who_label(&self, who: &str) -> (String, bool) {
        if who == READER { ("The reader".into(), true) } else { self.label(Target::Entity, who) }
    }

    /// Whether a bare id in a relative time is a scene: a scene has it
    /// (as `story::time_text` decides).
    pub fn is_scene(&self, id: &str) -> bool {
        self.get(Target::Scene, id).is_some()
    }

    pub fn calendars(&self) -> &Calendars {
        &self.calendars
    }

    /// Resolve the time of `own` as the project would
    /// (`Project::resolve_time`), with the other records as they were when
    /// the snapshot was taken.
    pub fn resolve(&self, spec: &TimeSpec, own: Option<&TimeRef>) -> Result<Span, String> {
        spec.check()?;
        if let Some(calendar) = &spec.calendar
            && self.calendars.get(calendar).is_none()
        {
            let all: Vec<String> = self.calendars.iter().map(|(id, _)| id.to_string()).collect();
            return Err(format!("There's no calendar {calendar}; the calendars are {}.", all.join(", ")));
        }
        let referenced = match spec.reference() {
            None => None,
            Some(reference) => {
                let (what, id, target) = match &reference {
                    TimeRef::Event(id) => ("event", id, Target::Event),
                    TimeRef::Scene(id) => ("scene", id, Target::Scene),
                };
                if Some(&reference) == own {
                    let article = if target == Target::Event { "An" } else { "A" };
                    return Err(format!("{article} {what} can't be placed relative to itself."));
                }
                if self.get(target, id.as_str()).is_none() {
                    return Err(format!("There's no {what} {id}."));
                }
                let span = self.timeline.span(&reference);
                Some(span.ok_or_else(|| format!("The {what} {id} has no time (or one that doesn't resolve)."))?)
            }
        };
        spec.resolve(&self.calendars, referenced.as_ref())
    }

    /// A time as the writer reads it: resolved and in the default
    /// calendar, with its own calendar in brackets when that's another;
    /// or what's wrong.
    pub fn describe(&self, spec: &TimeSpec, own: Option<&TimeRef>) -> Result<String, String> {
        let span = self.resolve(spec, own).map_err(|e| capitalized(&e))?;
        let mut shown = self.calendars.format(&span, None);
        if let Some(calendar) = spec.calendar.as_ref().filter(|c| *c != self.calendars.default_id()) {
            shown.push_str(&format!(" ({})", self.calendars.format(&span, Some(calendar))));
        }
        Ok(shown)
    }

    /// The calendars' ids, the default first.
    pub fn calendar_ids(&self) -> Vec<Slug> {
        self.calendars.iter().map(|(id, _)| id.clone()).collect()
    }
}

/// A resolved time for a list: its label if it has one, else its dates.
fn shown(calendars: &Calendars, time: &TimeSpec, span: &Span) -> String {
    match &time.label {
        Some(label) => label.clone(),
        None => calendars.format(span, None),
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
