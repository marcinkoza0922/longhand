//! The notes on the work: list_annotations (threads on scenes, with their
//! replies) and list_proposals (changes waiting for the writer).

use std::fmt::Write as _;

use longhand_core::Project;
use longhand_core::annotation::{SceneAnnotations, Status};
use longhand_core::record_suggestion::{RecordSuggestion, RecordSuggestionState, Target};
use longhand_core::text::paragraphs;

use super::{find_scene, indent, kind_name, one_line, paragraph_of, reading_order, status_name, who};
use crate::server::Server;
use crate::tools::{Args, ToolResult};

pub fn list_annotations(server: &mut Server, args: &Args) -> ToolResult {
    let include_closed = args.bool("include_closed")?;
    let project = &server.project;
    let me = server.agent.author();
    match args.slug("scene")? {
        Some(scene) => {
            let file = find_scene(project, &scene)?;
            let annotations = project.annotations(&scene);
            let mut out = format!("# Annotations on scene `{scene}` ({})\n\n", file.meta().title);
            let listed = write_annotations(&mut out, &annotations, file.prose(), include_closed, &me);
            if listed == 0 {
                out.push_str(if include_closed { "None.\n" } else { "No open annotations.\n" });
            }
            Ok(out)
        }
        None => {
            let mut out = String::from("# Open annotations in reading order\n");
            let mut total = 0;
            for scene in reading_order(project) {
                let Some(file) = project.scene(&scene) else { continue };
                let annotations = project.annotations(&scene);
                let mut section = String::new();
                let listed = write_annotations(&mut section, &annotations, file.prose(), include_closed, &me);
                if listed > 0 {
                    // Writing to a `String` can't fail, here and throughout this file.
                    write!(out, "\n## Scene `{scene}` ({})\n\n{section}", file.meta().title).ok();
                    total += listed;
                }
            }
            if total == 0 {
                out.push_str("\nNone.\n");
            }
            Ok(out)
        }
    }
}

/// Write a scene's annotations (threads with their replies), returning how
/// many top-level ones were listed. Revision marks are left out: they are
/// the writer's record of their own revision pass, not notes for agents
/// (`docs/design/revision-tools.md`), and there can be hundreds.
fn write_annotations(out: &mut String, all: &SceneAnnotations, prose: &str, include_closed: bool, me: &str) -> usize {
    let paras = paragraphs(prose);
    let mut listed = 0;
    for (a, range) in all.iter() {
        if a.is_reply() || a.is_revision() || a.is_writing_aid() || (!include_closed && !a.status.is_open()) {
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
                    write!(out, ", orphaned (its text is gone; it was \"{}\")", one_line(&anchor.quote)).ok();
                }
                None => out.push_str(", not anchored"),
            },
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
        for reply in all.replies(&a.id) {
            writeln!(out, "  - reply `{}` by {}: {}", reply.id, who(reply, me), indent(reply.body.trim(), "    ")).ok();
        }
    }
    listed
}

pub fn list_proposals(server: &mut Server, args: &Args) -> ToolResult {
    let all = args.bool("all")?;
    let project = &server.project;
    let me = server.agent.author();
    if let Some(id) = args.str("id")? {
        let proposal = project.proposal(id.trim()).map_err(|_| {
            format!("there's no open proposal `{id}` (accepted and rejected proposals are deleted); see list_proposals")
        })?;
        let mut out = format!("# Proposal `{}`\n\n", proposal.id);
        proposal_line(&mut out, project, &proposal);
        let lang = if proposal.path.ends_with(".toml") { "toml" } else { "markdown" };
        write!(out, "\n## Proposed {}\n\n```{lang}\n{}\n```\n", proposal.path, proposal.proposed.trim_end()).ok();
        if project.proposal_state(&proposal) == RecordSuggestionState::TargetChanged
            && let Some(current) = project.proposal_current_text(&proposal)
        {
            let current = current.trim_end();
            write!(out, "\n## The file now (changed since the proposal)\n\n```{lang}\n{current}\n```\n").ok();
        }
        return Ok(out);
    }
    let proposals: Vec<RecordSuggestion> = project.proposals().0.into_iter().filter(|p| all || p.author == me).collect();
    if proposals.is_empty() {
        return Ok(if all { "No open proposals.\n".into() } else { format!("You ({me}) have no open proposals.\n") });
    }
    let mut out = format!("# Open proposals{}\n\n", if all { "" } else { " (yours)" });
    for p in &proposals {
        proposal_line(&mut out, project, p);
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
        Target::View(id) => format!("view `{id}`"),
        Target::Field {target,key} => format!("{target} field `{key}`"),
        Target::FieldValue {target,item,key} => format!("{target} `{item}` field `{key}`"),
    };
    let state = match project.proposal_state(p) {
        RecordSuggestionState::Current => "waiting for the writer",
        RecordSuggestionState::TargetChanged => "the record changed since",
        RecordSuggestionState::TargetMissing => "the record no longer exists",
    };
    write!(out, "- `{}` by {} on {}: {target} ({}); {state}", p.id, p.author, p.created, p.path).ok();
    if let Some(task) = &p.task {
        write!(out, "; task \"{task}\"").ok();
    }
    out.push('\n');
    if !p.note.trim().is_empty() {
        writeln!(out, "  Note: {}", one_line(&p.explanation())).ok();
    }
}
