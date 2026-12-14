//! The story tools (`docs/design.md` §4, "In the app (milestone 6)"): the
//! timeline, knowledge and threads, their upserts, and staleness. The rules
//! (references, times, provenance, proposals, source hashes) are enforced
//! by `longhand_core::agent`; this layer reads, explains and records.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use longhand_core::agent::{RecordInput, WriteOutcome};
use longhand_core::entity::EntityFile;
use longhand_core::project::Stored;
use longhand_core::proposal::{Proposal, Target};
use longhand_core::story::calendar::{Calendar, GREGORIAN_TOML};
use longhand_core::story::knowledge::{Order, Step};
use longhand_core::story::records::{self, Anchor, Change, KnowledgeState, READER, SourceHashes, THREAD_COLORS};
use longhand_core::story::stale::StaleReason;
use longhand_core::story::time::{Span, TimeRef, TimeSpec};
use longhand_core::story::timeline::{Item, Timeline, thread_members};
use longhand_core::story::{Event, Fact, RecordKind, RecordRef, StoryRecord, Thread};
use longhand_core::{Project, Slug};
use serde_json::{Map, Value, json};

use crate::read::{
    did_you_mean, find_entity, find_scene, one_line, provenance_key, provenance_rule, reading_order, relative,
};
use crate::server::{Server, plural};
use crate::tools::{Args, ToolResult};
use crate::write::{outcome_id, own_proposals, refused, report};

// ---- Schemas ----------------------------------------------------------------

pub fn sources_schema() -> Value {
    json!({
        "type": "array",
        "items": { "type": "string" },
        "description": "Ids of the scenes you based this write on. Each is stamped with a hash of the scene's prose \
            as it is now, so the record shows as stale once the scene changes; sources already on the record stay. \
            Naming a scene that has since been deleted drops it from the record.",
    })
}

fn note_schema() -> Value {
    json!({ "type": "string", "description": "Why you made the change, citing the scene. Shown to the writer with a proposal." })
}

fn id_schema(kind: &str, example: &str) -> Value {
    json!({
        "type": "string",
        "description": format!("The {kind}'s id, e.g. `{example}`, to change an existing one. Omit to create: the id is made from the {}.", if kind == "fact" { "statement" } else { "title" }),
    })
}

fn nullable_text(description: &str) -> Value {
    json!({ "type": ["string", "null"], "description": description })
}

fn id_list(description: &str) -> Value {
    json!({ "type": ["array", "null"], "items": { "type": "string" }, "description": description })
}

fn time_schema() -> Value {
    let relative = json!({
        "type": "object",
        "properties": {
            "event": { "type": "string", "description": "The id of the event it's relative to." },
            "scene": { "type": "string", "description": "The id of the scene it's relative to (instead of an event)." },
            "offset": { "type": "string", "description": "How far from it: amounts with units w, d, h, m, s, e.g. \"2d\" or \"1d 6h\". Leave out for the same time." },
        },
        "additionalProperties": false,
    });
    json!({
        "type": ["string", "object", "null"],
        "description": "When it happens: a date string such as \"1182-03-14\", or an object (see the description of the tool). null removes it.",
        "properties": {
            "at": { "type": "string", "description": "A date: \"1182\", \"1182-03\", \"1182-03-14\" or \"1182-03-14T18:00\"." },
            "from": { "type": "string", "description": "The start of a range: a date." },
            "to": { "type": "string", "description": "The end of a range: a date, whose whole unit is included." },
            "after": relative.clone(),
            "before": relative,
            "calendar": { "type": "string", "description": "The id of the calendar the dates are in, if not the default." },
            "label": { "type": "string", "description": "Words to show instead of the dates, e.g. \"the summer of 1157\"." },
        },
        "additionalProperties": false,
    })
}

fn change_schema() -> Value {
    let states: Vec<&str> = KnowledgeState::ALL.iter().map(|s| s.key()).collect();
    json!({
        "type": "object",
        "properties": {
            "state": { "type": "string", "enum": states },
            "from": { "type": "string", "enum": ["start"], "description": "From the start of the story." },
            "at_scene": { "type": "string", "description": "From this scene on: a scene id." },
            "at_event": { "type": "string", "description": "From this event on: an event id." },
            "belief": { "type": "string", "description": "What they believe instead (believes_false), or what they suspect." },
            "source": { "type": "string", "description": "Who or what they learned it from: an entity id, or words." },
            "note": { "type": "string" },
        },
        "required": ["state"],
        "additionalProperties": false,
    })
}

pub fn event_properties() -> Value {
    json!({
        "id": id_schema("event", "the-wedding"),
        "title": { "type": "string", "description": "A short title, e.g. \"Lira and Tobin marry\". Required when creating." },
        "time": time_schema(),
        "summary": nullable_text("What happens, in a few sentences."),
        "participants": id_list("Ids of the entities taking part."),
        "location": nullable_text("The id of the entity (a location) where it happens."),
        "threads": id_list("Ids of the threads the event belongs to."),
        "depicted_in": id_list("Ids of the scenes that show the event on the page."),
        "leads_to": id_list("Ids of the events this one causes."),
        "sources": sources_schema(),
        "note": note_schema(),
    })
}

pub fn fact_properties() -> Value {
    json!({
        "id": id_schema("fact", "admiral-is-maras-father"),
        "statement": { "type": "string", "description": "The fact, as a sentence, e.g. \"Admiral Hale is Mara's father.\" Required when creating." },
        "truth": { "type": ["boolean", "null"], "description": "Whether the statement is true (default true)." },
        "states": {
            "type": "object",
            "description": "Character entity id (or \"@reader\") → that character's complete list of changes, in story order. null removes the character.",
            "additionalProperties": { "type": ["array", "null"], "items": change_schema() },
        },
        "sources": sources_schema(),
        "note": note_schema(),
    })
}

pub fn thread_properties() -> Value {
    json!({
        "id": id_schema("thread", "the-inheritance"),
        "title": { "type": "string", "description": "The thread's title, e.g. \"The Inheritance\". Required when creating." },
        "kind": { "type": "string", "enum": ["main", "subplot", "arc"], "description": "main (the main plot), subplot (default) or arc (a character arc)." },
        "color": { "type": "string", "enum": THREAD_COLORS, "description": "Its color in the views. By default the first one no thread has." },
        "summary": nullable_text("What the thread is about."),
        "events": id_list("Ids of the thread's events, in the thread's order."),
        "sources": sources_schema(),
        "note": note_schema(),
    })
}

// ---- Writes -------------------------------------------------------------------

pub fn upsert_event(server: &mut Server, args: &Args) -> ToolResult {
    upsert::<Event>(server, args)
}

pub fn upsert_fact(server: &mut Server, args: &Args) -> ToolResult {
    upsert::<Fact>(server, args)
}

pub fn upsert_thread(server: &mut Server, args: &Args) -> ToolResult {
    upsert::<Thread>(server, args)
}

fn upsert<R: Stored>(server: &mut Server, args: &Args) -> ToolResult {
    let kind = R::KIND.key();
    let title_key = if R::KIND == RecordKind::Fact { "statement" } else { "title" };
    let id = args.slug("id")?;
    let note = args.str("note")?.unwrap_or_default().trim().to_owned();
    let current: Option<R> = id.as_ref().and_then(|id| server.project.record::<R>(id)).cloned();
    let sources = sources_arg(&server.project, args, current.as_ref().map(|r| r.source_hashes()))?;
    let fields: Map<String, Value> = (args.raw().iter())
        .filter(|(key, _)| !matches!(key.as_str(), "id" | "sources" | "note"))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let has_title = fields.get(title_key).is_some_and(|v| !v.is_null());
    match &id {
        None if !has_title => {
            return Err(format!(
                "to create a{} {kind}, give its `{title_key}`; to change one, give its `id` ({})",
                if kind == "event" { "n" } else { "" },
                where_listed(R::KIND)
            ));
        }
        Some(id) if current.is_none() && !has_title => {
            let ids: Vec<Slug> = server.project.records::<R>().keys().cloned().collect();
            return Err(format!(
                "there's no {kind} `{id}` ({}).{} To create one with that id, give its `{title_key}` too.",
                where_listed(R::KIND),
                did_you_mean(id, &ids)
            ));
        }
        _ => {}
    }

    let before = own_proposals(server);
    let input = RecordInput { kind: R::KIND, id, fields, sources: sources.clone(), note };
    let outcome = server.project.agent_upsert_record(&server.agent, input).map_err(refused)?;
    let sources_only = match (&outcome, &current) {
        (WriteOutcome::Updated { id, .. }, Some(old)) => {
            server.project.record::<R>(id).is_some_and(|new| same_record_but_hashes(old, new))
        }
        _ => false,
    };
    let id = outcome_id(&outcome).clone();
    let proposed = matches!(outcome, WriteOutcome::Proposed { .. });
    let written = matches!(outcome, WriteOutcome::Created { .. } | WriteOutcome::Updated { .. });
    let mut text = report(server, outcome, kind, before, sources_only);
    if R::KIND == RecordKind::Event
        && written
        && !sources_only
        && let Some(event) = server.project.record::<Event>(&id)
        && event.time.is_some()
    {
        let story = Story::new(&server.project);
        let item = TimeRef::Event(id.clone());
        let _ = write!(text, " Its time shows as: {}.", story.when(&item, story.timeline.span(&item)));
    }
    text.push_str(&sources_note(&server.project, &RecordRef::story(R::KIND, id), &sources, proposed));
    Ok(text)
}

/// The `sources` argument: scene ids that exist, or that are among the
/// record's current sources (a deleted scene, to drop).
pub fn sources_arg(project: &Project, args: &Args, existing: Option<&SourceHashes>) -> Result<Vec<Slug>, String> {
    let Some(items) = args.array("sources")? else { return Ok(Vec::new()) };
    let mut out: Vec<Slug> = Vec::new();
    for item in items {
        let Some(text) = item.as_str() else {
            return Err(format!("`sources` takes scene ids (strings), not {item}"));
        };
        let id = Slug::new(text.trim()).map_err(|e| format!("`sources`: {e}"))?;
        let known = project.scene(&id).is_some() || existing.is_some_and(|hashes| hashes.contains_key(&id));
        if !known {
            find_scene(project, &id).map_err(|e| format!("`sources`: {e} Nothing was written."))?;
        }
        if !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

/// What happened to the sources of a write, and whether the record is
/// still stale.
pub fn sources_note(project: &Project, record: &RecordRef, sources: &[Slug], proposed: bool) -> String {
    let mut out = String::new();
    let (stamped, dropped): (Vec<&Slug>, Vec<&Slug>) = sources.iter().partition(|s| project.scene(s).is_some());
    let list = |ids: &[&Slug]| ids.iter().map(|id| format!("`{id}`")).collect::<Vec<_>>().join(", ");
    let whose = if proposed { "the proposal's" } else { "its" };
    if !stamped.is_empty() {
        let _ = write!(out, " Stamped {whose} sources with the current text of {}.", list(&stamped));
    }
    if !dropped.is_empty() {
        let _ = write!(out, " Dropped {} from {whose} sources (deleted scenes).", list(&dropped));
    }
    if !proposed && let Some(stale) = project.staleness(record) {
        let _ = write!(
            out,
            " It is still stale: {}. Re-read those scenes and pass them in `sources`.",
            stale_text(&stale.scenes)
        );
    }
    out
}

/// The same entity but for its source hashes.
pub fn same_entity_but_hashes(a: &EntityFile, b: &EntityFile) -> bool {
    let strip = |e: &EntityFile| {
        let mut meta = e.meta().clone();
        meta.source_hashes.clear();
        (serde_json::to_value(&meta).ok(), e.prose().to_owned())
    };
    strip(a) == strip(b)
}

fn same_record_but_hashes<R: StoryRecord>(a: &R, b: &R) -> bool {
    let strip = |r: &R| {
        let mut r = r.clone();
        r.source_hashes_mut().clear();
        toml::Value::try_from(&r).ok()
    };
    strip(a) == strip(b)
}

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
                let _ = write!(text, " [in `{own}`: {}]", calendars.format(&span, Some(own)));
            }
            if let Some(label) = spec.label.as_deref().map(str::trim).filter(|l| !l.is_empty()) {
                text = format!("{label} ({text})");
            }
        }
        text
    }

    fn stale_of(&self, record: &RecordRef) -> Option<String> {
        self.stale.get(record).map(|scenes| stale_text(scenes))
    }

    /// An item of the timeline, on two lines: what and when, then details.
    fn write_item(&self, out: &mut String, item: &Item, gap: Option<String>) {
        let date = self.when(&item.item, item.span);
        let gap = gap.map(|g| format!(" ({g})")).unwrap_or_default();
        match &item.item {
            TimeRef::Event(id) => {
                let Some(event) = self.project.record::<Event>(id) else { return };
                let _ = write!(
                    out,
                    "- **{date}**{gap}: event `{id}`, \"{}\"; provenance `{}`",
                    event.title,
                    provenance_key(event.provenance)
                );
                if let Some(stale) = self.stale_of(&RecordRef::Event(id.clone())) {
                    let _ = write!(out, "; **stale**: {stale}");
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
                let _ = writeln!(out, "  {}", details.join("; "));
            }
            TimeRef::Scene(id) => {
                let Some(scene) = self.project.scene(id) else { return };
                let meta = scene.meta();
                let _ = write!(out, "- **{date}**{gap}: scene `{id}`, \"{}\" ({})", meta.title, self.place(id));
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
                let _ = writeln!(out, "  {}", details.join("; "));
            }
        }
    }

    /// "chapter 2, scene 1", or "not placed in any chapter".
    fn place(&self, scene: &Slug) -> String {
        match self.project.structure.position(scene) {
            Some((c, s)) => format!("chapter {}, scene {}", c + 1, s + 1),
            None => "not placed in any chapter".into(),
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
        other => other.to_string(),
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
    let _ = writeln!(out, "File: {}", relative(project, &project.record_path::<R>(id)));
    let provenance = record.provenance();
    let _ = writeln!(out, "Provenance: `{}`: {}", provenance_key(provenance), provenance_rule(provenance));
    let reference = RecordRef::story(R::KIND, id.clone());
    match story.stale_of(&reference) {
        Some(stale) => {
            let _ = writeln!(
                out,
                "Stale: {stale} since it was written; re-read and update it with the scene in `sources`."
            );
        }
        None if !record.source_hashes().is_empty() => {
            let scenes: Vec<String> = record.source_hashes().keys().map(|s| format!("`{s}`")).collect();
            let _ = writeln!(out, "Up to date with its sources: {}.", scenes.join(", "));
        }
        None => {}
    }
    let target = match R::KIND {
        RecordKind::Event => Target::Event(id.clone()),
        RecordKind::Fact => Target::Fact(id.clone()),
        RecordKind::Thread => Target::Thread(id.clone()),
    };
    let proposals: Vec<Proposal> = project.proposals().0.into_iter().filter(|p| p.target == target).collect();
    for p in &proposals {
        let _ = writeln!(out, "Open proposal `{}` by {}: {}", p.id, p.author, one_line(&p.note));
    }
}

fn record_toml<R: StoryRecord>(record: &R) -> String {
    match records::to_toml(record) {
        Ok(text) => format!("```toml\n{}\n```\n", text.trim_end()),
        Err(e) => format!("(can't be shown as TOML: {e})\n"),
    }
}

// ---- get_timeline -------------------------------------------------------------

pub fn get_timeline(server: &mut Server, args: &Args) -> ToolResult {
    let project = &server.project;
    let order = match args.str("order")?.map(str::trim) {
        None | Some("story") => Order::Story,
        Some("reading") => Order::Reading,
        Some(other) => return Err(format!("`order` is \"story\" or \"reading\", not \"{other}\"")),
    };
    let thread = args.slug("thread")?;
    let who = args.slug("who")?;
    let id = args.slug("id")?;
    let full_calendars = args.bool("calendars")?;
    if let Some(thread) = &thread {
        find_record::<Thread>(project, thread)?;
    }
    if let Some(who) = &who {
        find_entity(project, who)?;
    }
    let story = Story::new(project);
    if let Some(id) = id {
        if project.record::<Event>(&id).is_none() && project.scene(&id).is_some() {
            return Err(format!("`{id}` is a scene, not an event: read_scene shows it, and get_timeline lists it"));
        }
        let event = find_record::<Event>(project, &id)?;
        return Ok(event_in_full(&story, event));
    }

    let members = thread.as_ref().and_then(|t| story.members.get(t));
    let keep = |item: &TimeRef| match item {
        TimeRef::Event(id) => {
            let event = project.record::<Event>(id);
            members.is_none_or(|m| m.contains(id))
                && who.as_ref().is_none_or(|w| event.is_some_and(|e| e.participants.contains(w)))
        }
        TimeRef::Scene(id) => {
            let pov = project.scene(id).and_then(|s| s.meta().pov.as_ref());
            thread.as_ref().is_none_or(|t| story.threads_of_scene(id).contains(t))
                && who.as_ref().is_none_or(|w| pov == Some(w))
        }
    };
    let shown: Vec<&Item> = story.timeline.story.iter().filter(|item| keep(&item.item)).collect();

    let calendars = project.calendars();
    let default = calendars.default_calendar();
    let mut out = format!("# Timeline in {} order\n\n", if order == Order::Story { "story" } else { "reading" });
    let events = shown.iter().filter(|i| matches!(i.item, TimeRef::Event(_))).count();
    let scenes = shown.len() - events;
    let stale = (shown.iter())
        .filter(|i| matches!(&i.item, TimeRef::Event(id) if story.stale.contains_key(&RecordRef::Event(id.clone()))))
        .count();
    let mut narrowed = Vec::new();
    if let Some(thread) = &thread {
        narrowed.push(format!("thread `{thread}`"));
    }
    if let Some(who) = &who {
        narrowed.push(format!("`{who}` (events they take part in, scenes from their POV)"));
    }
    if !narrowed.is_empty() {
        let _ = writeln!(out, "Only {}.", narrowed.join(" and "));
    }
    let _ = writeln!(
        out,
        "{events} event{}, {scenes} scene{}{}. Dates are shown in the default calendar, {} (`{}`), then as stored \
         (the `time` upsert_event takes).",
        plural(events),
        plural(scenes),
        if stale > 0 { format!("; {stale} stale event{} (list_stale)", plural(stale)) } else { String::new() },
        default.name,
        calendars.default_id()
    );

    match order {
        Order::Story => {
            out.push_str("\n## Dated, in story order\n\n");
            let dated: Vec<&&Item> = shown.iter().filter(|i| i.span.is_some()).collect();
            if dated.is_empty() {
                out.push_str("Nothing dated yet.\n");
            }
            let mut previous: Option<i64> = None;
            for item in dated {
                let start = item.span.expect("dated").start;
                let gap = previous.filter(|p| *p != start).map(|p| calendars.gap(p, start));
                story.write_item(&mut out, item, gap);
                previous = Some(start);
            }
            let undated: Vec<&&Item> = shown.iter().filter(|i| i.span.is_none()).collect();
            if !undated.is_empty() {
                out.push_str("\n## Undated, in reading order\n\n");
                for item in undated {
                    story.write_item(&mut out, item, None);
                }
            }
        }
        Order::Reading => {
            out.push_str("\n## In reading order (each event after the first scene that depicts it)\n\n");
            let placed: Vec<&Item> = story.timeline.reading_order().into_iter().filter(|i| keep(&i.item)).collect();
            if placed.is_empty() {
                out.push_str("Nothing.\n");
            }
            for item in &placed {
                story.write_item(&mut out, item, None);
            }
            let rest: Vec<&&Item> = shown.iter().filter(|i| i.reading.is_none()).collect();
            if !rest.is_empty() {
                out.push_str("\n## Not in reading order (unplaced scenes, events no placed scene depicts)\n\n");
                for item in rest {
                    story.write_item(&mut out, item, None);
                }
            }
        }
    }

    let unresolved: Vec<&(TimeRef, String)> = story.timeline.unresolved.iter().filter(|(i, _)| keep(i)).collect();
    if !unresolved.is_empty() {
        out.push_str("\n## Times that didn't resolve\n\n");
        for (item, why) in unresolved {
            let what = match item {
                TimeRef::Event(id) => format!("event `{id}`"),
                TimeRef::Scene(id) => format!("scene `{id}`"),
            };
            let stored = story.spec(item).map(stored_time).unwrap_or_default();
            let _ = writeln!(out, "- {what} ({stored}): {why}");
        }
    }

    out.push_str("\n## Calendars\n\n");
    for (id, calendar) in calendars.iter() {
        let _ = writeln!(out, "- {}", describe_calendar(project, id, calendar));
        if full_calendars {
            let text = match project.calendar_text(id) {
                Some(text) => text.to_owned(),
                None => GREGORIAN_TOML.to_owned(),
            };
            let _ = writeln!(out, "\n```toml\n{}\n```\n", text.trim_end());
        }
    }
    if !full_calendars {
        out.push_str("\n(`calendars: true` shows each calendar in full.)\n");
    }
    Ok(out)
}

/// One line about a calendar: name, months, leap rule, epoch.
fn describe_calendar(project: &Project, id: &Slug, calendar: &Calendar) -> String {
    let calendars = project.calendars();
    let mut out = format!("`{id}`: {}", calendar.name);
    if id == calendars.default_id() {
        out.push_str(" (the default)");
    }
    if project.calendar_text(id).is_none() {
        out.push_str(" (built in)");
    }
    if !calendar.epoch_label.is_empty() {
        let _ = write!(out, "; years are written \"1182 {}\"", calendar.epoch_label);
    }
    let months: Vec<String> =
        calendar.months.iter().enumerate().map(|(n, m)| format!("{} {} ({})", n + 1, m.name, m.days)).collect();
    let _ = write!(out, "; months: {}", months.join(", "));
    if let Some(leap) = &calendar.leap {
        let _ = write!(out, "; leap years every {}", leap.every);
        if let Some(except) = leap.except_every {
            let _ = write!(out, " except every {except}");
            if let Some(but) = leap.but_every {
                let _ = write!(out, " but every {but}");
            }
        }
        let _ =
            write!(out, ", when {} has {} more day{}", leap.month, leap.extra_days, plural(leap.extra_days as usize));
    }
    if calendar.hours_per_day != 24 {
        let _ = write!(out, "; {}-hour days", calendar.hours_per_day);
    }
    if !calendar.weekdays.is_empty() {
        let _ = write!(out, "; weekdays: {}", calendar.weekdays.join(", "));
    }
    if let Some(epoch) = &calendar.epoch {
        let _ = write!(out, "; its 1-01-01 is {} in `{}`", epoch.at, epoch.calendar);
    }
    out
}

fn event_in_full(story: &Story, event: &Event) -> String {
    let project = story.project;
    let id = &event.id;
    let item = TimeRef::Event(id.clone());
    let mut out = format!("# Event `{id}`: {}\n\n", event.title);
    let when = story.when(&item, story.timeline.span(&item));
    match &event.time {
        Some(spec) => {
            let _ = writeln!(out, "When: {when} ({})", stored_time(spec));
        }
        None => out.push_str("When: undated (no `time`)\n"),
    }
    if let Some((_, why)) = story.timeline.unresolved.iter().find(|(i, _)| *i == item) {
        let _ = writeln!(out, "Its time doesn't resolve: {why}");
    }
    record_header(&mut out, story, event);
    for thread in story.threads_of_event(id) {
        let members = &story.members[&thread];
        let at = members.iter().position(|m| m == id).map_or(0, |i| i + 1);
        let _ = writeln!(out, "In thread `{thread}`: {at} of {} events.", members.len());
    }
    let causes: Vec<String> = (project.records::<Event>().iter())
        .filter(|(_, e)| e.leads_to.contains(id))
        .map(|(other, _)| format!("`{other}`"))
        .collect();
    if !causes.is_empty() {
        let _ = writeln!(out, "Caused by: {}.", causes.join(", "));
    }
    let _ = write!(out, "\n{}", record_toml(event));
    out
}

// ---- get_knowledge ------------------------------------------------------------

pub fn get_knowledge(server: &mut Server, args: &Args) -> ToolResult {
    let project = &server.project;
    let only_fact = args.slug("fact")?;
    let who = args.str("who")?.map(|w| w.trim().to_owned()).filter(|w| !w.is_empty());
    let at_scene = args.slug("at_scene")?;
    if let Some(fact) = &only_fact {
        find_record::<Fact>(project, fact)?;
    }
    if let Some(who) = who.as_deref().filter(|w| *w != READER) {
        let id = Slug::new(who).map_err(|e| format!("`who`: {e}"))?;
        find_entity(project, &id)?;
    }
    let story = Story::new(project);
    let knowledge = project.knowledge(Order::Reading, &story.timeline);
    let step = match &at_scene {
        Some(scene) => {
            let title = find_scene(project, scene)?.meta().title.clone();
            let step = knowledge.step_of(&Step::Scene(scene.clone())).ok_or_else(|| {
                format!("scene `{scene}` isn't placed in any chapter, so it has no place in reading order")
            })?;
            Some((scene, title, step))
        }
        None => None,
    };

    let facts: Vec<&Fact> = (project.records::<Fact>().values())
        .filter(|f| only_fact.as_ref().is_none_or(|id| &f.id == id))
        .filter(|f| only_fact.is_some() || who.as_ref().is_none_or(|w| f.states.iter().any(|s| &s.who == w)))
        .collect();

    let mut out = match &step {
        Some((scene, title, step)) => format!(
            "# Knowledge as of scene `{scene}` ({title}), scene {step} of {} in reading order\n\n",
            knowledge.steps.len() - 1
        ),
        None => "# Knowledge: who knows what, when\n\n".to_owned(),
    };
    let total = project.records::<Fact>().len();
    let _ = writeln!(
        out,
        "{} of {total} fact{}{}. States: {}. A character is unaware before their first change.",
        facts.len(),
        plural(total),
        who.as_ref().map(|w| format!(", only `{w}`")).unwrap_or_default(),
        KnowledgeState::ALL.map(KnowledgeState::key).join(", ")
    );
    if facts.is_empty() {
        out.push_str(if total == 0 { "\nNo facts yet. Create them with upsert_fact.\n" } else { "\nNone.\n" });
    }
    for fact in facts {
        let _ = writeln!(out, "\n## `{}`: {}\n", fact.id, fact.statement.trim());
        let mut about = vec![if fact.truth { "True".to_owned() } else { "**Not true** (`truth = false`)".to_owned() }];
        about.push(format!("provenance `{}`", provenance_key(fact.provenance)));
        if let Some(stale) = story.stale_of(&RecordRef::Fact(fact.id.clone())) {
            about.push(format!("**stale**: {stale}"));
        }
        if only_fact.is_none() {
            let proposals = project.proposals().0.into_iter().filter(|p| p.target == Target::Fact(fact.id.clone()));
            for p in proposals {
                about.push(format!("open proposal `{}` by {}", p.id, p.author));
            }
        }
        let _ = writeln!(out, "{}.", about.join("; "));
        let mut listed = 0;
        for states in &fact.states {
            if who.as_ref().is_some_and(|w| &states.who != w) {
                continue;
            }
            listed += 1;
            let name = who_name(project, &states.who);
            match &step {
                Some((_, _, step)) => {
                    let cell = knowledge.cell(fact, &states.who, *step);
                    let now = match cell.change.and_then(|i| states.changes.get(i)) {
                        Some(change) => {
                            let since = match change.anchor() {
                                Some(Anchor::Start) => "from the start".to_owned(),
                                Some(Anchor::Scene(s)) => format!("since scene `{s}`"),
                                Some(Anchor::Event(e)) => format!("since event `{e}`"),
                                None => String::new(),
                            };
                            format!("**{}**, {since}{}", change.state.key(), change_notes(change))
                        }
                        None => "**unaware** (no change yet)".to_owned(),
                    };
                    let _ = write!(out, "- `{}`{name}: {now}", states.who);
                    if cell.unplaced > 0 {
                        let _ = write!(
                            out,
                            "; {} change{} can't be placed in reading order",
                            cell.unplaced,
                            plural(cell.unplaced)
                        );
                    }
                    out.push('\n');
                }
                None => {
                    let changes: Vec<String> = (states.changes.iter().enumerate())
                        .map(|(i, change)| {
                            let mut text = change_text(change);
                            if knowledge.change_step(&fact.id, &states.who, i).is_none() {
                                text.push_str(" [can't be placed in reading order]");
                            }
                            text
                        })
                        .collect();
                    let changes = if changes.is_empty() { "no changes".to_owned() } else { changes.join("; ") };
                    let _ = writeln!(out, "- `{}`{name}: {changes}", states.who);
                }
            }
        }
        if listed == 0 {
            out.push_str("No character's states recorded.\n");
        }
        if only_fact.is_some() {
            out.push('\n');
            record_header(&mut out, &story, fact);
            let _ = write!(out, "\n{}", record_toml(fact));
        }
    }
    Ok(out)
}

/// " (Mara Voss)", " (the reader)", or nothing for an unknown id.
fn who_name(project: &Project, who: &str) -> String {
    if who == READER {
        return " (the reader)".into();
    }
    Slug::new(who).ok().and_then(|id| project.entity(&id)).map_or(String::new(), |e| format!(" ({})", e.meta().name))
}

/// "knows at scene `the-letter` (source: her mother's letter)".
fn change_text(change: &Change) -> String {
    let anchor = match change.anchor() {
        Some(Anchor::Start) => " from the start".to_owned(),
        Some(Anchor::Scene(scene)) => format!(" at scene `{scene}`"),
        Some(Anchor::Event(event)) => format!(" at event `{event}`"),
        None => " (needs exactly one of from = \"start\", at_scene and at_event)".to_owned(),
    };
    format!("{}{anchor}{}", change.state.key(), change_notes(change))
}

/// " (belief: …; source: …; note: …)", if any.
fn change_notes(change: &Change) -> String {
    let notes: Vec<String> = [("belief", &change.belief), ("source", &change.source), ("note", &change.note)]
        .into_iter()
        .filter_map(|(key, value)| Some(format!("{key}: {}", one_line(value.as_deref()?))))
        .collect();
    if notes.is_empty() { String::new() } else { format!(" ({})", notes.join("; ")) }
}

// ---- get_threads --------------------------------------------------------------

pub fn get_threads(server: &mut Server, args: &Args) -> ToolResult {
    let project = &server.project;
    let only = args.slug("id")?;
    if let Some(id) = &only {
        find_record::<Thread>(project, id)?;
    }
    let story = Story::new(project);
    let threads = project.records::<Thread>();
    let mut out = String::new();
    if only.is_none() {
        out.push_str("# Threads\n\n");
        let n = threads.len();
        let _ = writeln!(
            out,
            "{n} thread{}. A thread's members are the events its `events` lists, in that order, then the other \
             events that name it in their `threads`, in story order.",
            plural(n)
        );
        if threads.is_empty() {
            out.push_str("\nNo threads yet. Create them with upsert_thread.\n");
        }
    }
    for (id, thread) in threads.iter().filter(|(id, _)| only.as_ref().is_none_or(|o| o == *id)) {
        match &only {
            Some(_) => _ = writeln!(out, "# Thread `{id}`: {}\n", thread.title),
            None => _ = writeln!(out, "\n## {} (`{id}`)\n", thread.title),
        }
        let mut about = vec![
            format!("{} (`{}`)", thread.kind.label(), thread.kind.key()),
            format!("color `{}`", thread.color.as_deref().unwrap_or("none")),
            format!("provenance `{}`", provenance_key(thread.provenance)),
        ];
        if only.is_none()
            && let Some(stale) = story.stale_of(&RecordRef::Thread(id.clone()))
        {
            about.push(format!("**stale**: {stale}"));
        }
        let _ = writeln!(out, "{}.", about.join("; "));
        if !thread.summary.trim().is_empty() {
            let _ = writeln!(out, "{}", one_line(&thread.summary));
        }
        let members = &story.members[id];
        out.push('\n');
        if members.is_empty() {
            out.push_str("No events yet.\n");
        }
        for (n, event_id) in members.iter().enumerate() {
            let _ = write!(out, "{}. {}", n + 1, story.event_line(event_id));
            if let Some(event) = project.record::<Event>(event_id) {
                if !event.depicted_in.is_empty() {
                    let scenes: Vec<String> = event.depicted_in.iter().map(|s| format!("`{s}`")).collect();
                    let _ = write!(out, "; in scene{} {}", plural(scenes.len()), scenes.join(", "));
                }
                if !event.leads_to.is_empty() {
                    let next: Vec<String> = event.leads_to.iter().map(|s| format!("`{s}`")).collect();
                    let _ = write!(out, "; leads to {}", next.join(", "));
                }
            }
            out.push('\n');
        }
        let depicting: Vec<&Slug> =
            (members.iter()).filter_map(|m| project.record::<Event>(m)).flat_map(|e| e.depicted_in.iter()).collect();
        let own: Vec<String> = reading_order(project)
            .into_iter()
            .filter(|s| !depicting.contains(&s))
            .filter(|s| project.scene(s).is_some_and(|scene| scene.meta().threads.contains(id)))
            .map(|s| format!("`{s}`"))
            .collect();
        if !own.is_empty() {
            let _ = writeln!(out, "\nScenes also in this thread (by their own `threads`): {}.", own.join(", "));
        }
        if only.is_some() {
            out.push('\n');
            record_header(&mut out, &story, thread);
            let _ = write!(out, "\n{}", record_toml(thread));
        }
    }
    if only.is_some() {
        return Ok(out);
    }

    let events = project.records::<Event>();
    let mut links = Vec::new();
    for (id, event) in events {
        let from = story.threads_of_event(id);
        for next in &event.leads_to {
            let to = story.threads_of_event(next);
            if from != to && !(from.is_empty() && to.is_empty()) {
                let names = |threads: &[Slug]| match threads {
                    [] => "no thread".to_owned(),
                    _ => threads.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", "),
                };
                links.push(format!("- `{id}` ({}) leads to `{next}` ({})", names(&from), names(&to)));
            }
        }
    }
    if !links.is_empty() {
        let _ = writeln!(out, "\n## Links between threads\n\n{}", links.join("\n"));
    }
    let loose: Vec<String> = (events.keys())
        .filter(|id| story.threads_of_event(id).is_empty())
        .map(|id| format!("- {}", story.event_line(id)))
        .collect();
    if !loose.is_empty() {
        let _ = writeln!(out, "\n## Events in no thread\n\n{}", loose.join("\n"));
    }
    Ok(out)
}

// ---- list_stale ---------------------------------------------------------------

pub fn list_stale(server: &mut Server) -> ToolResult {
    let project = &server.project;
    let stale = project.stale_records();
    if stale.is_empty() {
        return Ok("No stale records: every record is up to date with the scenes it was based on.\n".into());
    }
    // Scene → why, and the records it makes stale.
    let mut by_scene: BTreeMap<Slug, (StaleReason, Vec<RecordRef>)> = BTreeMap::new();
    for record in &stale {
        for (scene, reason) in &record.scenes {
            by_scene.entry(scene.clone()).or_insert((*reason, Vec::new())).1.push(record.record.clone());
        }
    }
    let order = reading_order(project);
    let mut scenes: Vec<&Slug> = by_scene.keys().collect();
    scenes.sort_by_key(|s| (order.iter().position(|o| o == *s).unwrap_or(usize::MAX), (*s).clone()));

    let mut out = format!(
        "# Stale records\n\n{} record{} based on {} scene{} that changed since (or were deleted). For each scene \
         below: read it once (read_scene), check each record listed under it against what it says now, and \
         update the record with that scene in `sources`. If the record is still right, a write with only `id` and \
         `sources` marks it up to date (written directly, even on the writer's records); any other change to a \
         `human` or `confirmed` record becomes a proposal. A record listed under several scenes needs all of \
         them in `sources`.\n",
        stale.len(),
        if stale.len() == 1 { " is stale," } else { "s are stale," },
        by_scene.len(),
        plural(by_scene.len())
    );
    for scene in scenes {
        let (reason, records) = &by_scene[scene];
        match (reason, project.scene(scene)) {
            (StaleReason::Changed, Some(file)) => {
                let _ = writeln!(out, "\n## Scene `{scene}` ({}): changed\n", file.meta().title);
            }
            _ => {
                let _ = writeln!(
                    out,
                    "\n## Scene `{scene}`: deleted\n\nRemove what these records took only from it, and pass `{scene}` \
                     in `sources` to drop it from them.\n"
                );
            }
        }
        for record in records {
            let _ = writeln!(out, "- {}", stale_record_line(project, record));
        }
    }
    Ok(out)
}

/// "entity `mara-voss`, "Mara Voss" (character; provenance `human`): upsert_entity with type `character`".
fn stale_record_line(project: &Project, record: &RecordRef) -> String {
    fn story<R: Stored>(project: &Project, id: &Slug, tool: &str) -> String {
        match project.record::<R>(id) {
            Some(r) => format!(
                "{} `{id}`, \"{}\" (provenance `{}`): {tool}",
                R::KIND.key(),
                one_line(r.title()),
                provenance_key(r.provenance())
            ),
            None => format!("{} `{id}`", R::KIND.key()),
        }
    }
    match record {
        RecordRef::Entity(id) => match project.entity(id) {
            Some(e) => {
                let meta = e.meta();
                format!(
                    "entity `{id}`, \"{}\" ({}; provenance `{}`): upsert_entity with type `{}`",
                    meta.name,
                    meta.kind,
                    provenance_key(meta.provenance),
                    meta.kind
                )
            }
            None => format!("entity `{id}`"),
        },
        RecordRef::Event(id) => story::<Event>(project, id, "upsert_event"),
        RecordRef::Fact(id) => story::<Fact>(project, id, "upsert_fact"),
        RecordRef::Thread(id) => story::<Thread>(project, id, "upsert_thread"),
    }
}
