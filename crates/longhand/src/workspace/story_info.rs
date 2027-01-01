//! What the inspector, the binder, Review and the entity sheet show of the
//! story records (`docs/design/ui/views/README.md`): a
//! document's time, threads, events and the records based on it; a record's
//! summary and what refers to it; and staleness, kept as a set so the views
//! follow it without rebuilding on every save.

use std::collections::HashSet;
use std::rc::Rc;

use longhand_core::Slug;
use longhand_core::project::{StoryReference, StoryTarget};
use longhand_core::scene::DocumentMeta;
use longhand_core::story::records::RecordRef;
use longhand_core::story::time::{Span, TimeRef, TimeSpec};
use longhand_core::story::timeline::{Timeline, thread_members};
use longhand_core::story::{Event, Fact, RecordKind, Thread};

use super::{Doc, Workspace};
use crate::binder::BinderRef;
use crate::inspector::{Link, RecordInfo, TimeShown};

mod stale;

/// A document's story parts, for [`crate::inspector::DocumentInfo`].
pub(super) struct DocumentStory {
    pub time: TimeShown,
    pub threads: Vec<(Slug, String)>,
    pub inherited_threads: Vec<Slug>,
    pub event_threads: Vec<Slug>,
    pub depicted: Vec<(Slug, String)>,
    pub based_on: Vec<(BinderRef, String, String, bool)>,
    pub continuity: Rc<crate::inspector::continuity::DocumentContinuity>,
    pub scenes: Rc<HashSet<Slug>>,
}

impl Workspace {
    // ---- Inspecting -------------------------------------------------------

    /// What the inspector shows: the open document, or what is selected in
    /// the open story view.
    pub(super) fn inspected(&self) -> Option<BinderRef> {
        let open = self.pane.open.as_ref()?;
        match &open.doc {
            Doc::Timeline(_) | Doc::Knowledge(_) | Doc::Manuscript(_) => {
                self.pane.story_selection.clone().or_else(|| {
                    matches!(open.target, BinderRef::Section(_)).then(|| open.target.clone())
                })
            }
            Doc::Issues(_) => None,
            Doc::Document(_)
            | Doc::Entity(_)
            | Doc::Note(_)
            | Doc::Record(_)
            | Doc::Calendar(_)
            | Doc::Research(_) | Doc::Manual(_)
            | Doc::History(_)
            | Doc::Progress(_)
            | Doc::Import(_) => Some(open.target.clone()),
        }
    }

    /// The document whose metadata the inspector edits: the open document, or the
    /// document selected in the open story view.
    pub(super) fn inspected_document(&self) -> Option<Slug> {
        match self.inspected()? {
            BinderRef::Document(id) => Some(id),
            BinderRef::Group(_)
            | BinderRef::Section(_)
            | BinderRef::EntityType(_)
            | BinderRef::Entity(_)
            | BinderRef::View(_)
            | BinderRef::Manuscript(_)
            | BinderRef::Issue(_)
            | BinderRef::Calendar(_)
            | BinderRef::Event(_)
            | BinderRef::Fact(_)
            | BinderRef::Thread(_)
            | BinderRef::Manual
            | BinderRef::Settings
            | BinderRef::History
            | BinderRef::Import
            | BinderRef::Note(_)
            | BinderRef::Research(_) | BinderRef::ResearchFolder(_) | BinderRef::NoteFolder(_) => None,
        }
    }

    /// A document's time, threads, events and the records based on it, with
    /// `meta` as the inspector has it (perhaps not saved yet).
    pub(super) fn document_story(&self, id: &Slug, meta: &DocumentMeta) -> DocumentStory {
        let saved = self.project.document(id).and_then(|s| s.meta().time.as_ref());
        let same_time = meta.time.as_ref() == saved;
        let cached = self.story_cache();
        let owned_timeline;
        let timeline = if same_time {
            &cached.timeline
        } else {
            owned_timeline = self.project.timeline_with_document(meta);
            &owned_timeline
        };
        let events = self.project.records::<Event>();
        let mut depicting: Vec<&Event> = events.values().filter(|e| e.depicted_in.contains(id)).collect();
        depicting.sort_by_key(|e| story_position(timeline, &TimeRef::Event(e.id.clone())));

        let time = match &meta.time {
            None => {
                let hull = (depicting.iter())
                    .filter_map(|e| timeline.span(&TimeRef::Event(e.id.clone())))
                    .reduce(|a, b| a.hull(&b));
                match hull {
                    Some(span) => TimeShown::FromEvents(self.show_span(&span, None)),
                    None => TimeShown::Undated,
                }
            }
            Some(spec) if same_time => {
                let item = TimeRef::Scene(id.clone());
                match timeline.span(&item) {
                    Some(span) => TimeShown::Own(self.show_span(&span, Some(spec))),
                    None => TimeShown::Wrong(unresolved(timeline, &item)),
                }
            }
            Some(spec) => match self.project.resolve_time(spec) {
                Ok(span) => TimeShown::Own(self.show_span(&span, Some(spec))),
                Err(why) => TimeShown::Wrong(capitalize(&why)),
            },
        };

        let mut inherited_threads: Vec<Slug> = Vec::new();
        if let Some(sec) = self.project.structure.section_of(id) {
            for t in self.project.structure.ancestors(&sec.id).into_iter().chain([sec]).flat_map(|s| &s.threads) {
                if !meta.threads.contains(t) && !inherited_threads.contains(t) {
                    inherited_threads.push(t.clone());
                }
            }
        }
        let mut event_threads: Vec<Slug> = Vec::new();
        for t in depicting.iter().flat_map(|e| self.project.event_threads(e)) {
            if !meta.threads.contains(t) && !inherited_threads.contains(t) && !event_threads.contains(t) {
                event_threads.push(t.clone());
            }
        }
        let based_on = (self.project.based_on(id).into_iter())
            .map(|record| {
                let (name, kind, target) = self.describe_record(&record);
                let stale = self.stale.iter().any(|s| s.record == record);
                (target.unwrap_or(BinderRef::Document(id.clone())), name, kind, stale)
            })
            .collect();
        let cached_orders = same_time.then(|| {
            cached.continuity.get_or_init(|| {
                longhand_core::story::continuity::Continuity::new(&self.project, &cached.timeline)
            })
        });
        DocumentStory {
            time,
            threads: self.project.records::<Thread>().values().map(|t| (t.id.clone(), t.title.clone())).collect(),
            inherited_threads,
            event_threads,
            depicted: depicting.iter().map(|e| (e.id.clone(), e.title.clone())).collect(),
            based_on,
            continuity: Rc::new(self.document_continuity(meta, timeline, &cached.reading, cached_orders)),
            scenes: Rc::new(self.project.documents().map(|(id, _)| id.clone()).collect()),
        }
    }

    /// A span as the writer reads it: in the default calendar, with the
    /// time's own calendar in brackets when it's another.
    fn show_span(&self, span: &Span, spec: Option<&TimeSpec>) -> String {
        let calendars = self.project.calendars();
        let shown = calendars.format(span, None);
        match spec.and_then(|s| s.calendar.as_ref()) {
            Some(own) if own != calendars.default_id() && calendars.get(own).is_some() => {
                format!("{shown} ({})", calendars.format(span, Some(own)))
            }
            _ => shown,
        }
    }

    /// An event, fact or thread for the inspector.
    pub(super) fn record_info(&self, target: &BinderRef, cx: &gpui_kit::App) -> Option<RecordInfo> {
        let cached = self.story_cache();
        let timeline = &cached.timeline;
        let (record, story_target, kind, title, provenance, summary, details) = match target {
            BinderRef::Event(id) => {
                let e = self.project.record::<Event>(id)?;
                let item = TimeRef::Event(id.clone());
                let when = match (&e.time, timeline.span(&item)) {
                    (None, _) => Link::text("Undated"),
                    (Some(spec), Some(span)) => {
                        let dates = self.show_span(&span, Some(spec));
                        Link::text(match &spec.label {
                            Some(label) => format!("{label} ({dates})"),
                            None => dates,
                        })
                    }
                    (Some(_), None) => Link::text(format!("Doesn't resolve: {}", unresolved(timeline, &item))),
                };
                let details = vec![
                    ("When", vec![when]),
                    ("Participants", e.participants.iter().map(|p| self.entity_link(p)).collect()),
                    ("Location", e.location.iter().map(|p| self.entity_link(p)).collect()),
                    ("Threads", self.project.event_threads(e).map(|t| self.record_link(RecordKind::Thread, t)).collect()),
                    ("Shown in", e.depicted_in.iter().map(|s| self.scene_link(s)).collect()),
                    ("Leads to", e.leads_to.iter().map(|l| self.record_link(RecordKind::Event, l)).collect()),
                ];
                let r = RecordRef::Event(id.clone());
                (r, StoryTarget::Event(id.clone()), "Event", e.title.clone(), e.provenance, e.summary.clone(), details)
            }
            BinderRef::Fact(id) => {
                let f = self.project.record::<Fact>(id)?;
                let truth = if f.truth { "True" } else { "False (believed by some)" };
                let matrix = self.pane.open.as_ref().and_then(|open| {
                    let Doc::Knowledge(view) = &open.doc else { return None };
                    Some(view.read(cx))
                });
                let who = (f.states.iter())
                    .map(|s| {
                        let state = match matrix {
                            Some(view) => Some(view.state_at_scrubber(f, &s.who)),
                            None => s.changes.last().map(|c| c.state),
                        };
                        let now = state.map(|s| s.label().to_lowercase()).unwrap_or_default();
                        let name = |n: String| if now.is_empty() { n } else { format!("{n} ({now})") };
                        match Slug::new(&s.who).ok().filter(|id| self.project.entity(id).is_some()) {
                            Some(entity) => {
                                let link = self.entity_link(&entity);
                                Link { label: name(link.label), ..link }
                            }
                            None if s.who == longhand_core::story::records::READER => {
                                Link::text(name("The reader".into()))
                            }
                            None => Link::text(name(format!("{} (missing)", s.who))),
                        }
                    })
                    .collect();
                let details = vec![("Truth", vec![Link::text(truth)]), ("Characters", who)];
                let r = RecordRef::Fact(id.clone());
                (r, StoryTarget::Fact(id.clone()), "Fact", f.statement.clone(), f.provenance, String::new(), details)
            }
            BinderRef::Thread(id) => {
                let t = self.project.record::<Thread>(id)?;
                let members = thread_members(t, self.project.records::<Event>());
                let details = vec![
                    ("Kind", vec![Link::text(t.kind.label())]),
                    ("Events", members.iter().map(|e| self.record_link(RecordKind::Event, e)).collect()),
                ];
                let r = RecordRef::Thread(id.clone());
                (
                    r,
                    StoryTarget::Thread(id.clone()),
                    "Thread",
                    t.title.clone(),
                    t.provenance,
                    t.summary.clone(),
                    details,
                )
            }
            BinderRef::Group(_) | BinderRef::Section(_) | BinderRef::Document(_) | BinderRef::EntityType(_)
            | BinderRef::Entity(_) | BinderRef::View(_) | BinderRef::Manuscript(_) | BinderRef::Issue(_)
            | BinderRef::Calendar(_) | BinderRef::Manual
            | BinderRef::Settings | BinderRef::History | BinderRef::Import | BinderRef::Note(_) | BinderRef::Research(_)
            | BinderRef::ResearchFolder(_) | BinderRef::NoteFolder(_) => return None,
        };
        Some(RecordInfo {
            target: target.clone(),
            kind,
            title,
            provenance,
            details,
            summary,
            stale: self.stale_documents(&record),
            referenced_by: self.story_references(&story_target),
        })
    }

    fn entity_link(&self, id: &Slug) -> Link {
        match self.project.entity(id) {
            Some(e) => Link::to(BinderRef::Entity(id.clone()), e.meta().name.clone()),
            None => Link::text(format!("{id} (missing)")),
        }
    }

    fn scene_link(&self, id: &Slug) -> Link {
        match self.project.document(id) {
            Some(s) => Link::to(BinderRef::Document(id.clone()), s.meta().title.clone()),
            None => Link::text(format!("{id} (missing)")),
        }
    }

    fn record_link(&self, kind: RecordKind, id: &Slug) -> Link {
        let target = BinderRef::story(kind, id.clone());
        match self.title_of(&target) {
            Some(title) if self.exists(&target) => Link::to(target, title),
            _ => Link::text(format!("{id} (missing)")),
        }
    }

    /// What refers to a record or an entity from story records and documents:
    /// where to go, its name, and how ("event · participants").
    pub(super) fn story_references(&self, target: &StoryTarget) -> Vec<(BinderRef, String, String)> {
        (self.project.story_references_to(target).into_iter())
            .filter_map(|reference| {
                let (item, kind, field) = match reference {
                    StoryReference::Event { event, field } => (BinderRef::Event(event), "event", field.to_owned()),
                    StoryReference::Fact { fact, field } => (BinderRef::Fact(fact), "fact", field.to_owned()),
                    StoryReference::Thread { thread, field } => (BinderRef::Thread(thread), "thread", field.to_owned()),
                    StoryReference::Issue { finding, field } => (BinderRef::Issue(finding), "issue", field.to_owned()),
                    StoryReference::Scene { scene, field } => (BinderRef::Document(scene), "scene", field.to_owned()),
                    StoryReference::Section(id) => (BinderRef::Section(id), "section", "custom".into()),
                    StoryReference::Entity { entity, field } => (BinderRef::Entity(entity), "entry", field),
                    StoryReference::Calendar { calendar, field } => {
                        (BinderRef::Calendar(calendar), "calendar", field.to_owned())
                    }
                    StoryReference::Manifest => return None,
                };
                let name = self.title_of(&item).unwrap_or_else(|| item.id().to_string());
                Some((item, name, format!("{kind} · {}", field_label(&field))))
            })
            .collect()
    }
}

/// The binder item of a record.
pub(super) fn binder_ref(record: &RecordRef) -> BinderRef {
    match record {
        RecordRef::Entity(id) => BinderRef::Entity(id.clone()),
        RecordRef::Event(id) => BinderRef::Event(id.clone()),
        RecordRef::Fact(id) => BinderRef::Fact(id.clone()),
        RecordRef::Thread(id) => BinderRef::Thread(id.clone()),
    }
}

/// The record a binder item is, if it can be stale.
pub(super) fn record_ref(item: &BinderRef) -> Option<RecordRef> {
    Some(match item {
        BinderRef::Entity(id) => RecordRef::Entity(id.clone()),
        BinderRef::Event(id) => RecordRef::Event(id.clone()),
        BinderRef::Fact(id) => RecordRef::Fact(id.clone()),
        BinderRef::Thread(id) => RecordRef::Thread(id.clone()),
        BinderRef::Group(_) | BinderRef::Section(_) | BinderRef::Document(_) | BinderRef::EntityType(_)
        | BinderRef::View(_) | BinderRef::Manuscript(_) | BinderRef::Issue(_) | BinderRef::Calendar(_)
        | BinderRef::Manual | BinderRef::Settings | BinderRef::History
        | BinderRef::Import | BinderRef::Note(_) | BinderRef::Research(_)
        | BinderRef::ResearchFolder(_) | BinderRef::NoteFolder(_) => return None,
    })
}

/// An item's place in story order (undated ones at the end, as there).
fn story_position(timeline: &Timeline, item: &TimeRef) -> usize {
    timeline.story.iter().position(|i| &i.item == item).unwrap_or(usize::MAX)
}

/// Why an item's time didn't resolve.
fn unresolved(timeline: &Timeline, item: &TimeRef) -> String {
    (timeline.unresolved.iter())
        .find(|(i, _)| i == item)
        .map_or_else(|| "Its time doesn't resolve.".to_owned(), |(_, why)| why.clone())
}

/// A reference's field as words: `depicted_in` → "depicted in".
fn field_label(field: &str) -> String {
    match field {
        "source_hashes" => "derived from it".into(),
        "time" => "time relative to it".into(),
        "who" => "who knows".into(),
        other => other.replace('_', " "),
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}
