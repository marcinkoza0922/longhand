//! The notes on the work: list_annotations (threads on scenes, with their
//! replies) and list_suggestions (changes waiting for the writer).

use std::fmt::Write as _;

use longhand_core::Project;
use longhand_core::annotation::{SceneAnnotations, Status};
use longhand_core::record_suggestion::{RecordSuggestion, RecordSuggestionState, Target};
use longhand_core::review::{Document, EntryEvidence, Kind, Outcome, ReviewKey};
use longhand_core::text::paragraphs;

use super::{find_scene, indent, kind_name, one_line, paragraph_of, reading_order, status_name, who};
use crate::server::Server;
use crate::tools::{Args, ToolResult};

pub fn list_annotations(server: &mut Server, args: &Args) -> ToolResult {
    let include_closed = args.bool("include_closed")?;
    let project = &server.project;
    let me = server.agent.author();
    let scope = crate::locations::document(args)?;
    if let Some(Document::Entry(id)) = &scope {
        let listed = entries(project, Some(id), include_closed, &me);
        return Ok(if listed.is_empty() {
            "No annotations match.".into()
        } else {
            listed
        });
    }
    match args.slug("scene")? {
        Some(scene) => {
            let file = find_scene(project, &scene)?;
            let annotations = project.annotations(&scene);
            let mut out = format!("# Annotations on scene `{scene}` ({})\n\n", file.meta().title);
            let listed = write_annotations(&mut out, &annotations, file.prose(), include_closed, &me, &scene);
            if listed == 0 {
                out.push_str(if include_closed {
                    "None.\n"
                } else {
                    "No open annotations.\n"
                });
            }
            Ok(out)
        }
        None => {
            let mut out = String::from("# Annotations in reading order\n");
            let mut total = 0;
            for scene in reading_order(project) {
                let Some(file) = project.scene(&scene) else { continue };
                let annotations = project.annotations(&scene);
                let mut section = String::new();
                let listed = write_annotations(&mut section, &annotations, file.prose(), include_closed, &me, &scene);
                if listed > 0 {
                    // Writing to a `String` can't fail, here and throughout this file.
                    write!(out, "\n## Scene `{scene}` ({})\n\n{section}", file.meta().title).ok();
                    total += listed;
                }
            }
            let entries = entries(project, None, include_closed, &me);
            if total == 0 && entries.is_empty() {
                out.push_str("\nNone.\n");
            }
            out.push_str(&entries);
            Ok(out)
        }
    }
}

/// Write a scene's annotations (threads with their replies), returning how
/// many top-level ones were listed. Revision marks are left out: they are
/// the writer's record of their own revision pass, not notes for agents
/// (`docs/design/revision-tools.md`), and there can be hundreds.
fn write_annotations(
    out: &mut String,
    all: &SceneAnnotations,
    prose: &str,
    include_closed: bool,
    me: &str,
    scene: &longhand_core::Slug,
) -> usize {
    let paras = paragraphs(prose);
    let mut listed = 0;
    for (a, range) in all.iter() {
        if !matches!(a.kind, longhand_core::annotation::Kind::Comment | longhand_core::annotation::Kind::Suggestion
            | longhand_core::annotation::Kind::Link | longhand_core::annotation::Kind::NoLink)
            || a.is_reply() || (!include_closed && !a.status.is_open()) {
            continue;
        }
        listed += 1;
        write!(out, "- `{}` {} by {}", a.id, kind_name(&a.kind), who(a, me)).ok();
        if a.status != Status::Open {
            write!(out, ", {}", status_name(a.status)).ok();
        }
        match range {
            Some(range) => {
                let quote = one_line(prose.get(range.clone()).unwrap_or_default());
                write!(out, ", ¶{}: \"{quote}\"", paragraph_of(&paras, range)).ok();
            }
            None => match &a.anchor {
                Some(anchor) => {
                    write!(
                        out,
                        ", orphaned (its text is gone; it was \"{}\")",
                        one_line(&anchor.quote)
                    )
                    .ok();
                }
                None => out.push_str(", not anchored"),
            },
        }
        if let Some(issue) = &a.issue {
            write!(out, " [issue: {issue}]").ok();
        }
        if let Some(replacement) = &a.replacement {
            write!(out, " → \"{}\"", one_line(replacement)).ok();
        }
        if let Some(target) = &a.target {
            write!(out, " → entity `{target}`").ok();
        }
        out.push('\n');
        if !a.body.trim().is_empty() {
            writeln!(out, "  {}", indent(a.body.trim(), "  ")).ok();
        }
        write!(
            out,
            "  Key: scene:{scene}:{} slot=prose status={}",
            a.id,
            status_name(a.status)
        )
        .ok();
        if let Some(anchor) = a.expected.as_ref().or(a.anchor.as_ref()) {
            write!(
                out,
                " [original: {:?}, context: {:?} … {:?}]",
                anchor.quote, anchor.prefix, anchor.suffix
            )
            .ok();
        }
        out.push('\n');
        for reply in all.replies(&a.id) {
            writeln!(
                out,
                "  - reply `{}` by {}: {}",
                reply.id,
                who(reply, me),
                indent(reply.body.trim(), "    ")
            )
            .ok();
        }
    }
    listed
}

fn entries(project: &Project, entry: Option<&longhand_core::Slug>, closed: bool, me: &str) -> String {
    let mut out = String::new();
    let scope = entry.cloned().map(Document::Entry);
    for row in project.review(scope.as_ref()).0 {
        let ReviewKey::Entry(id, local) = &row.key else {
            continue;
        };
        if !closed && row.outcome != Outcome::Open {
            continue;
        }
        let Some(notes) = project.entry_annotations(id) else {
            continue;
        };
        let Some(a) = notes.get(local) else { continue };
        let slot = match &a.entry {
            Some(EntryEvidence::Entry { .. }) => "entry".into(),
            Some(EntryEvidence::Notes) => "notes".into(),
            Some(EntryEvidence::Field { key, .. }) => format!("field key={key}"),
            None => continue,
        };
        writeln!(
            out,
            "- `{local}` {} by {} [key: {}] entry `{id}` slot={slot} {} {:?}: {}",
            kind_name(&a.kind),
            who(a, me),
            crate::locations::key(&row.key),
            status_name(a.status),
            row.availability,
            a.body
        )
        .ok();
        if let Some(anchor) = a.expected.as_ref().or(a.anchor.as_ref()) {
            let current = a
                .entry
                .as_ref()
                .and_then(EntryEvidence::slot)
                .and_then(|slot| project.slot_text(id, &slot).ok())
                .and_then(|text| notes.range(local).and_then(|r| text.get(r).map(str::to_owned)));
            writeln!(
                out,
                "  Original: {:?}, context: {:?} … {:?}, current: {current:?}",
                anchor.quote, anchor.prefix, anchor.suffix
            )
            .ok();
        } else {
            let current = match &a.entry {
                Some(EntryEvidence::Field { key, .. }) => project.entity(id).and_then(|e| {
                    if key == "name" {
                        Some(e.meta().name.clone().into())
                    } else {
                        e.meta().field(key)
                    }
                }),
                _ => None,
            };
            writeln!(out, "  Original: {} Current: {current:?}", row.excerpt).ok();
        }
        if let Some(replacement) = &a.replacement {
            writeln!(out, "  Replacement: {replacement:?}").ok();
        }
        if let Some(issue) = &a.issue {
            writeln!(out, "  Issue: {issue}").ok();
        }
        for reply in notes.replies(local) {
            writeln!(out, "  - reply `{}` by {}: {}", reply.id, who(reply, me), reply.body).ok();
        }
    }
    out
}

pub fn list_suggestions(server: &mut Server, args: &Args) -> ToolResult {
    let scope = crate::locations::document(args)?;
    let issue = args.slug("issue")?;
    let mine = args.bool("mine")?;
    let id = args.str("id")?;
    let status = match args.str("status")?.unwrap_or("open") {
        "open" => Some(Outcome::Open),
        "accepted" => Some(Outcome::Accepted),
        "rejected" => Some(Outcome::Rejected),
        "all" => None,
        _ => return Err("Choose open, accepted, rejected or all.".into()),
    };
    let project = &server.project;
    let (records, problems) = project.record_suggestions();
    let mut out = String::new();
    let author = server.agent.author();
    for row in project.review_with_records(scope.as_ref(), &records, problems).0 {
        if row.kind != Kind::Suggestion
            || status.is_some_and(|s| row.outcome != s)
            || issue.as_ref().is_some_and(|i| row.issue.as_ref() != Some(i))
            || mine && row.author != author
            || id.is_some_and(|id| row.key != ReviewKey::Record(id.into()))
        {
            continue;
        }
        let key = crate::locations::key(&row.key);
        writeln!(
            out,
            "- `{key}` {:?} by {} ({:?})",
            row.outcome, row.author, row.availability
        )
        .ok();
        if let Some(issue) = &row.issue {
            writeln!(out, "  Issue: {issue}").ok();
        }
        match &row.key {
            ReviewKey::Record(id) => {
                let Some(p) = records.iter().find(|p| &p.id == id) else {
                    continue;
                };
                proposal_line(&mut out, project, p);
                writeln!(out, "  Original:\n{}\n  Proposed:\n{}", p.base, p.proposed).ok();
                if project.proposal_state(p) == RecordSuggestionState::TargetChanged
                    && let Some(current) = project.proposal_current_text(p)
                {
                    writeln!(out, "  Current:\n{current}").ok();
                }
            }
            ReviewKey::Scene(scene, local) | ReviewKey::Entry(scene, local) => {
                let notes = if matches!(row.key, ReviewKey::Scene(..)) {
                    Some(project.saved_annotations(scene))
                } else {
                    project.entry_annotations(scene)
                };
                let Some(a) = notes.and_then(|notes| notes.get(local)) else {
                    continue;
                };
                writeln!(
                    out,
                    "  Reason: {}\n  Original: {:?}\n  Replacement: {:?}",
                    a.body,
                    row.excerpt,
                    a.replacement.as_deref().unwrap_or_default()
                )
                .ok();
                if let Some(slot) = a.entry.as_ref().and_then(EntryEvidence::slot) {
                    writeln!(out, "  Slot: {slot:?}").ok();
                } else {
                    writeln!(out, "  Slot: prose").ok();
                }
                if let Some(location) = row.locations.first() {
                    let text = match &location.document {
                        Document::Scene(id) => project.scene(id).map(|s| s.prose().to_owned()),
                        Document::Entry(id) => a.entry.as_ref().and_then(EntryEvidence::slot).and_then(|slot| project.slot_text(id, &slot).ok()),
                    };
                    let current = text.as_ref().and_then(|s| s.get(location.range.clone()?));
                    writeln!(out, "  Range: {:?}, current: {current:?}", location.range).ok();
                }
                if let Some(anchor) = &a.expected {
                    writeln!(out, "  Context: {:?} … {:?}", anchor.prefix, anchor.suffix).ok();
                }
            }
            ReviewKey::Issue(_) | ReviewKey::Language { .. } | ReviewKey::Stale(_) => {}
        }
    }
    if out.is_empty() {
        return if id.is_some() {
            Err("No matching record suggestion.".into())
        } else {
            Ok("No suggestions match.".into())
        };
    }
    Ok(out)
}

fn proposal_line(out: &mut String, project: &Project, p: &RecordSuggestion) {
    let target = match &p.target {
        Target::Entity(id) => format!("entity `{id}`"),
        Target::EntityType(id) => format!("entity type `{id}`"),
        Target::Event(id) => format!("event `{id}`"),
        Target::Fact(id) => format!("fact `{id}`"),
        Target::Thread(id) => format!("thread `{id}`"),
        Target::DeleteTravel(item) => format!("delete {}", item.label()),
        Target::View(id) => format!("view `{id}`"),
        Target::Field { target, key } => format!("{target} field `{key}`"),
        Target::FieldValue { target, item, key } => format!("{target} `{item}` field `{key}`"),
    };
    let state = match project.proposal_state(p) {
        RecordSuggestionState::Current if p.status == longhand_core::record_suggestion::Decision::Open => {
            "waiting for the writer"
        }
        RecordSuggestionState::Current => "current",
        RecordSuggestionState::TargetChanged => "the record changed since",
        RecordSuggestionState::TargetMissing => "the record no longer exists",
    };
    write!(
        out,
        "- `{}` by {} on {}: {target} ({}); {state}",
        p.id, p.author, p.created, p.path
    )
    .ok();
    if let Some(task) = &p.task {
        write!(out, "; task \"{task}\"").ok();
    }
    out.push('\n');
    if !p.note.trim().is_empty() {
        writeln!(out, "  Note: {}", one_line(&p.explanation())).ok();
    }
}
