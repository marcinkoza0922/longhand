//! The story upserts (upsert_event, upsert_fact, upsert_thread) and the
//! source bookkeeping they share with upsert_entity.

use std::fmt::Write as _;

use longhand_core::agent::{RecordInput, WriteOutcome};
use longhand_core::entity::EntityFile;
use longhand_core::project::Stored;
use longhand_core::story::records::SourceHashes;
use longhand_core::story::time::TimeRef;
use longhand_core::story::{Event, Fact, RecordKind, RecordRef, StoryRecord, Thread};
use longhand_core::{Project, Slug};
use serde_json::{Map, Value};

use super::{Story, stale_text, where_listed};
use crate::read::{did_you_mean, find_scene};
use crate::server::Server;
use crate::tools::{Args, ToolResult};
use crate::write::{outcome_id, own_proposals, refused, report};

pub fn upsert_event(server: &mut Server, args: &Args) -> ToolResult {
    upsert::<Event>(server, args)
}

pub fn upsert_fact(server: &mut Server, args: &Args) -> ToolResult {
    upsert::<Fact>(server, args)
}

pub fn upsert_thread(server: &mut Server, args: &Args) -> ToolResult {
    upsert::<Thread>(server, args)
}

pub fn upsert_fact_group(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.slug("id")?;
    let name = args.str("name")?.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
    let description = args.str("description")?.map(|s| s.trim().to_owned());
    let subject = args.slug("subject")?;
    let clear_subject = args.raw().get("subject").is_some_and(Value::is_null);
    match id {
        None => {
            let name = name.ok_or_else(|| "to create a fact group, give its `name`".to_owned())?;
            let id = server
                .project
                .create_fact_group_for(&name, description.as_deref().unwrap_or_default(), subject)
                .map_err(refused)?;
            Ok(format!("Created fact group `{id}` (codex/facts/groups/{id}.toml)."))
        }
        Some(id) => {
            if let Some(mut group) = server.project.fact_group(&id).cloned() {
                if let Some(name) = name {
                    group.name = name;
                }
                if let Some(desc) = description {
                    group.description = desc;
                } else if args.raw().get("description").is_some_and(Value::is_null) {
                    group.description.clear();
                }
                if let Some(subject) = subject {
                    group.subject = Some(subject);
                } else if clear_subject {
                    group.subject = None;
                }
                server.project.save_fact_group(group).map_err(refused)?;
                Ok(format!("Updated fact group `{id}` (codex/facts/groups/{id}.toml)."))
            } else {
                let name = name.ok_or_else(|| format!("there's no fact group `{id}`; give `name` to create it"))?;
                let mut group = longhand_core::story::FactGroup::new(id.clone(), name);
                group.description = description.unwrap_or_default();
                group.subject = subject;
                server.project.overwrite_fact_group(group).map_err(refused)?;
                Ok(format!("Created fact group `{id}` (codex/facts/groups/{id}.toml)."))
            }
        }
    }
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
        // Writing to a `String` can't fail, here and throughout this file.
        write!(text, " Its time shows as: {}.", story.when(&item, story.timeline.span(&item))).ok();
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
        write!(out, " Stamped {whose} sources with the current text of {}.", list(&stamped)).ok();
    }
    if !dropped.is_empty() {
        write!(out, " Dropped {} from {whose} sources (deleted scenes).", list(&dropped)).ok();
    }
    if !proposed && let Some(stale) = project.staleness(record) {
        write!(
            out,
            " It is still stale: {}. Re-read those scenes and pass them in `sources`.",
            stale_text(&stale.scenes)
        ).ok();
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
