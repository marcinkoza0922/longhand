//! list_stale: the Codex and story records whose source documents changed
//! since they were last written, and the tool that updates each.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use longhand_core::project::Stored;
use longhand_core::story::stale::StaleReason;
use longhand_core::story::{Event, Fact, RecordRef, Thread};
use longhand_core::{Project, Slug};

use crate::read::{one_line, provenance_key, reading_order};
use crate::server::{Server, plural};
use crate::tools::ToolResult;

pub fn list_stale(server: &mut Server) -> ToolResult {
    let project = &server.project;
    let stale = project.stale_records();
    if stale.is_empty() {
        return Ok("No stale records: every record is up to date with the scenes it was based on.\n".into());
    }
    // For each source document, keep the reason and the records it made stale.
    let mut by_source: BTreeMap<Slug, (StaleReason, Vec<RecordRef>)> = BTreeMap::new();
    for record in &stale {
        for (source, reason) in &record.scenes {
            by_source.entry(source.clone()).or_insert((*reason, Vec::new())).1.push(record.record.clone());
        }
    }
    let order = reading_order(project);
    let mut sources: Vec<(&Slug, &(StaleReason, Vec<RecordRef>))> = by_source.iter().collect();
    sources.sort_by_key(|(s, _)| (order.iter().position(|o| o == *s).unwrap_or(usize::MAX), (*s).clone()));

    let mut out = format!(
        "# Stale records\n\n{} record{} based on {} scene{} that changed since (or were deleted). For each scene \
         below: read it once (read_document), check each record listed under it against what it says now, and \
         update the record with that scene in `sources`. If the record is still right, a write with only `id` and \
         `sources` marks it up to date (written directly, even on the writer's records); any other change to a \
         `human` or `confirmed` record becomes a suggestion. A record listed under several scenes needs all of \
         them in `sources`.\n",
        stale.len(),
        if stale.len() == 1 { " is stale," } else { "s are stale," },
        by_source.len(),
        plural(by_source.len())
    );
    for (scene, (reason, records)) in sources {
        match (reason, project.document(scene)) {
            (StaleReason::Changed, Some(file)) => {
                // Writing to a `String` can't fail, here and throughout this file.
                writeln!(out, "\n## Scene `{scene}` ({}): changed\n", file.meta().title).ok();
            }
            _ => {
                writeln!(
                    out,
                    "\n## Scene `{scene}`: deleted\n\nRemove what these records took only from it, and pass `{scene}` \
                     in `sources` to drop it from them.\n"
                ).ok();
            }
        }
        for record in records {
            writeln!(out, "- {}", stale_record_line(project, record)).ok();
        }
    }
    Ok(out)
}

/// "entity `mara-voss`, "Mara Voss" (character; provenance `human`): upsert_entry with type `character`".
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
            Some(e) if project.is_event_entity(e) => story::<Event>(project, id, "upsert_event"),
            Some(e) => {
                let meta = e.meta();
                format!(
                    "entity `{id}`, \"{}\" ({}; provenance `{}`): upsert_entry with type `{}`",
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
