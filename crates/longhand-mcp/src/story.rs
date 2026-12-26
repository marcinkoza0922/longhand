//! The story tools (`docs/design/agents/milestone-6.md`): the
//! timeline, knowledge and threads, their upserts, and staleness. The rules
//! (references, times, provenance, proposals, source hashes) are enforced
//! by `longhand_core::agent`; this layer reads, explains and records.
//!
//! Each tool has a submodule, the schemas and upserts one each; this file
//! holds what the reading tools share to describe records.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use longhand_core::project::Stored;
use longhand_core::record_suggestion::{RecordSuggestion, Target};
use longhand_core::story::records;
use longhand_core::story::stale::StaleReason;
use longhand_core::story::time::{Span, TimeRef, TimeSpec};
use longhand_core::story::timeline::{Item, Timeline, thread_members};
use longhand_core::story::{Event, RecordKind, RecordRef, StoryRecord, Thread};
use longhand_core::{Project, Slug};

use crate::read::{did_you_mean, one_line, provenance_key, provenance_rule, relative};

mod knowledge;
mod schemas;
mod stale;
mod threads;
mod timeline;
mod writes;

pub use knowledge::get_knowledge;
pub use schemas::{event_properties, fact_properties, sources_schema, thread_properties};
pub use stale::list_stale;
pub use threads::get_threads;
pub use timeline::get_timeline;
pub use writes::{same_entity_but_hashes, sources_arg, sources_note, upsert_event, upsert_fact, upsert_thread};

// ---- Shared reading -----------------------------------------------------------

/// What the story tools need to describe records: the timeline, staleness
/// and thread membership, computed once per call.
struct Story<'a> {
    project: &'a Project,
    timeline: Timeline,
    stale: BTreeMap<RecordRef, Vec<(Slug, StaleReason)>>,
    /// Each thread's member events in order.
    members: BTreeMap<Slug, Vec<Slug>>,
}

impl<'a> Story<'a> {
    fn new(project: &'a Project) -> Self {
        let timeline = project.timeline();
        let stale = project.stale_records().into_iter().map(|s| (s.record, s.scenes)).collect();
        let events = project.records::<Event>();
        let members = (project.records::<Thread>().iter())
            .map(|(id, thread)| (id.clone(), thread_members(thread, events, &timeline)))
            .collect();
        Self { project, timeline, stale, members }
    }

    /// The threads an event is a member of.
    /// A thread's members, in order; none for an unknown thread.
    fn members_of(&self, thread: &Slug) -> &[Slug] {
        self.members.get(thread).map_or(&[], Vec::as_slice)
    }

    fn threads_of_event(&self, event: &Slug) -> Vec<Slug> {
        self.members.iter().filter(|(_, members)| members.contains(event)).map(|(id, _)| id.clone()).collect()
    }

    /// The threads a scene belongs to: its own, and its events'.
    fn threads_of_scene(&self, scene: &Slug) -> Vec<Slug> {
        let mut out: Vec<Slug> = self.project.scene(scene).map(|s| s.meta().threads.clone()).unwrap_or_default();
        for event in self.depicting(scene) {
            for thread in self.threads_of_event(&event) {
                if !out.contains(&thread) {
                    out.push(thread);
                }
            }
        }
        out
    }

    /// The events that list a scene in `depicted_in`.
    fn depicting(&self, scene: &Slug) -> Vec<Slug> {
        let events = self.project.records::<Event>();
        events.iter().filter(|(_, e)| e.depicted_in.contains(scene)).map(|(id, _)| id.clone()).collect()
    }

    fn spec(&self, item: &TimeRef) -> Option<&TimeSpec> {
        match item {
            TimeRef::Event(id) => self.project.record::<Event>(id)?.time.as_ref(),
            TimeRef::Scene(id) => self.project.scene(id)?.meta().time.as_ref(),
        }
    }

    /// An item's date as the writer sees it: in the default calendar, a
    /// label first, the record's own calendar in brackets.
    fn when(&self, item: &TimeRef, span: Option<Span>) -> String {
        let calendars = self.project.calendars();
        let spec = self.spec(item);
        let Some(span) = span else {
            return if self.timeline.unresolved.iter().any(|(i, _)| i == item) {
                "time doesn't resolve".into()
            } else {
                "undated".into()
            };
        };
        let mut text = calendars.format(&span, None);
        if let Some(spec) = spec {
            if spec.reference().is_none()
                && let Some(own) = spec.calendar.as_ref().filter(|c| *c != calendars.default_id())
                && calendars.get(own).is_some()
            {
                // Writing to a `String` can't fail, here and throughout this file.
                write!(text, " [in `{own}`: {}]", calendars.format(&span, Some(own))).ok();
            }
            if let Some(label) = spec.label.as_deref().map(str::trim).filter(|l| !l.is_empty()) {
                text = format!("{label} ({text})");
            }
        }
        text
    }

    fn stale_of(&self, record: &RecordRef) -> Option<String> {
        let scenes = self.stale.get(record).or_else(|| match record {
            RecordRef::Event(id) => self.stale.get(&RecordRef::Entity(id.clone())),
            RecordRef::Entity(_) | RecordRef::Fact(_) | RecordRef::Thread(_) => None,
        })?;
        Some(stale_text(scenes))
    }

    /// An item of the timeline, on two lines: what and when, then details.
    fn write_item(&self, out: &mut String, item: &Item, gap: Option<String>) {
        let date = self.when(&item.item, item.span);
        let gap = gap.map(|g| format!(" ({g})")).unwrap_or_default();
        match &item.item {
            TimeRef::Event(id) => {
                let Some(event) = self.project.record::<Event>(id) else { return };
                write!(
                    out,
                    "- **{date}**{gap}: event `{id}`, \"{}\"; provenance `{}`",
                    event.title,
                    provenance_key(event.provenance)
                ).ok();
                if let Some(stale) = self.stale_of(&RecordRef::Event(id.clone())) {
                    write!(out, "; **stale**: {stale}").ok();
                }
                out.push('\n');
                let mut details = vec![event.time.as_ref().map_or_else(|| "no time".to_owned(), stored_time)];
                ids(&mut details, "participants", &event.participants);
                if let Some(location) = &event.location {
                    details.push(format!("location `{location}`"));
                }
                ids(&mut details, "threads", &self.threads_of_event(id));
                ids(&mut details, "depicted in", &event.depicted_in);
                ids(&mut details, "leads to", &event.leads_to);
                writeln!(out, "  {}", details.join("; ")).ok();
            }
            TimeRef::Scene(id) => {
                let Some(scene) = self.project.scene(id) else { return };
                let meta = scene.meta();
                write!(out, "- **{date}**{gap}: scene `{id}`, \"{}\" ({})", meta.title, self.place(id)).ok();
                out.push('\n');
                let depicting = self.depicting(id);
                let mut details = vec![match &meta.time {
                    Some(spec) => format!("{} (its own, in the frontmatter)", stored_time(spec)),
                    None if !depicting.is_empty() => "no time of its own: dated by the events it depicts".to_owned(),
                    None => "no time".to_owned(),
                }];
                if let Some(pov) = &meta.pov {
                    details.push(format!("POV `{pov}`"));
                }
                ids(&mut details, "threads", &self.threads_of_scene(id));
                ids(&mut details, "depicts", &depicting);
                writeln!(out, "  {}", details.join("; ")).ok();
            }
        }
    }

    /// "chapter 2, scene 1", or "not placed in any chapter".
    fn place(&self, scene: &Slug) -> String {
        match self.project.chapter_place(scene) {
            Some(place) => {
                let level = self.project.level_name(place.section).to_lowercase();
                format!("{level} {}, scene {}", place.number, place.scene)
            }
            None => format!("not placed in any {}", self.project.levels().chapter_level().lower()),
        }
    }

    /// One event on a line, for lists of members: date, id and title.
    fn event_line(&self, id: &Slug) -> String {
        let item = TimeRef::Event(id.clone());
        let title = self.project.record::<Event>(id).map_or("?", |e| e.title.as_str());
        format!("**{}**: event `{id}`, \"{title}\"", self.when(&item, self.timeline.span(&item)))
    }
}

/// `time = { at = "1182-01-14T18:00" }`.
fn stored_time(spec: &TimeSpec) -> String {
    match toml::Value::try_from(spec) {
        Ok(value) => format!("time = {}", inline(&value)),
        Err(_) => "time = ?".into(),
    }
}

/// A TOML value on one line, a time's keys in their usual order.
fn inline(value: &toml::Value) -> String {
    const ORDER: &[&str] = &["at", "from", "to", "after", "before", "event", "scene", "offset", "calendar", "label"];
    match value {
        toml::Value::Table(table) => {
            let mut keys: Vec<&String> = table.keys().collect();
            keys.sort_by_key(|k| ORDER.iter().position(|o| o == k).unwrap_or(ORDER.len()));
            let parts: Vec<String> = keys
                .into_iter()
                .map(|k| {
                    let bare = !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
                    let key = if bare { k.clone() } else { toml::Value::String(k.clone()).to_string() };
                    format!("{key} = {}", inline(&table[k]))
                })
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
        toml::Value::Array(items) => format!("[{}]", items.iter().map(inline).collect::<Vec<_>>().join(", ")),
        other @ (toml::Value::String(_)
        | toml::Value::Integer(_)
        | toml::Value::Float(_)
        | toml::Value::Boolean(_)
        | toml::Value::Datetime(_)) => other.to_string(),
    }
}

/// "participants: `a`, `b`", if there are any.
fn ids(details: &mut Vec<String>, label: &str, ids: &[Slug]) {
    if !ids.is_empty() {
        details.push(format!("{label}: {}", ids.iter().map(|id| format!("`{id}`")).collect::<Vec<_>>().join(", ")));
    }
}

/// "scene `a` changed, scene `b` was deleted".
pub fn stale_text(scenes: &[(Slug, StaleReason)]) -> String {
    let parts: Vec<String> = scenes
        .iter()
        .map(|(scene, reason)| match reason {
            StaleReason::Changed => format!("scene `{scene}` changed"),
            StaleReason::Missing => format!("scene `{scene}` was deleted"),
        })
        .collect();
    parts.join(", ")
}

fn where_listed(kind: RecordKind) -> &'static str {
    match kind {
        RecordKind::Event => "get_timeline lists the events",
        RecordKind::Fact => "get_knowledge lists the facts",
        RecordKind::Thread => "get_threads lists the threads",
    }
}

fn find_record<'a, R: Stored>(project: &'a Project, id: &Slug) -> Result<&'a R, String> {
    project.record::<R>(id).ok_or_else(|| {
        let ids: Vec<Slug> = project.records::<R>().keys().cloned().collect();
        format!("there's no {} `{id}` ({}).{}", R::KIND.key(), where_listed(R::KIND), did_you_mean(id, &ids))
    })
}

/// "File: …", provenance, staleness and open proposals of a record.
fn record_header<R: Stored>(out: &mut String, story: &Story, record: &R) {
    let project = story.project;
    let id = record.id();
    writeln!(out, "File: {}", relative(project, &project.record_path::<R>(id))).ok();
    let provenance = record.provenance();
    writeln!(out, "Provenance: `{}`: {}", provenance_key(provenance), provenance_rule(provenance)).ok();
    let reference = RecordRef::story(R::KIND, id.clone());
    match story.stale_of(&reference) {
        Some(stale) => {
            writeln!(
                out,
                "Stale: {stale} since it was written; re-read and update it with the scene in `sources`."
            ).ok();
        }
        None if !record.source_hashes().is_empty() => {
            let scenes: Vec<String> = record.source_hashes().keys().map(|s| format!("`{s}`")).collect();
            writeln!(out, "Up to date with its sources: {}.", scenes.join(", ")).ok();
        }
        None => {}
    }
    let target = match R::KIND {
        RecordKind::Event => Target::Event(id.clone()),
        RecordKind::Fact => Target::Fact(id.clone()),
        RecordKind::Thread => Target::Thread(id.clone()),
    };
    let proposals: Vec<RecordSuggestion> = project.proposals().0.into_iter().filter(|p| p.target == target).collect();
    for p in &proposals {
        writeln!(out, "Open suggestion `record:{}` by {}: {}", p.id, p.author, one_line(&p.note)).ok();
    }
}

fn record_toml<R: StoryRecord>(record: &R) -> String {
    match records::to_toml(record) {
        Ok(text) => format!("```toml\n{}\n```\n", text.trim_end()),
        Err(e) => format!("(can't be shown as TOML: {e})\n"),
    }
}
