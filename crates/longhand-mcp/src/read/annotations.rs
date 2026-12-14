//! The notes on the work: list_annotations (threads on scenes, with their
//! replies) and list_proposals (changes waiting for the writer).

use std::fmt::Write as _;

use longhand_core::Project;
use longhand_core::annotation::{SceneAnnotations, Status};
use longhand_core::proposal::{Proposal, ProposalState, Target};
use longhand_core::text::paragraphs;

use crate::server::Server;
use crate::tools::{Args, ToolResult};

use super::{find_scene, indent, kind_name, one_line, paragraph_of, reading_order, status_name, who};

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
                    let _ = write!(out, "\n## Scene `{scene}` ({})\n\n{section}", file.meta().title);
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
        if a.is_reply() || a.is_revision() || (!include_closed && !a.status.is_open()) {
            continue;
        }
        listed += 1;
        let _ = write!(out, "- `{}` {} by {}", a.id, kind_name(&a.kind), who(a, me));
        if a.status != Status::Open {
            let _ = write!(out, ", {}", status_name(a.status));
        }
        match range {
            Some(range) => {
                let _ = write!(out, ", ¶{}: \"{}\"", paragraph_of(&paras, range), one_line(prose.get(range.clone()).unwrap_or_default()));
            }
            None => match &a.anchor {
                Some(anchor) => {
                    let _ = write!(out, ", orphaned (its text is gone; it was \"{}\")", one_line(&anchor.quote));
                }
                None => out.push_str(", not anchored"),
            },
        }
        if let Some(replacement) = &a.replacement {
            let _ = write!(out, " → \"{}\"", one_line(replacement));
        }
        if let Some(target) = &a.target {
            let _ = write!(out, " → entity `{target}`");
        }
        out.push('\n');
        if !a.body.trim().is_empty() {
            let _ = writeln!(out, "  {}", indent(a.body.trim(), "  "));
        }
        for reply in all.replies(&a.id) {
            let _ = writeln!(out, "  - reply `{}` by {}: {}", reply.id, who(reply, me), indent(reply.body.trim(), "    "));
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
        let _ = write!(out, "\n## Proposed {}\n\n```{lang}\n{}\n```\n", proposal.path, proposal.proposed.trim_end());
        if project.proposal_state(&proposal) == ProposalState::TargetChanged
            && let Some(current) = project.proposal_current_text(&proposal)
        {
            let _ = write!(out, "\n## The file now (changed since the proposal)\n\n```{lang}\n{}\n```\n", current.trim_end());
        }
        return Ok(out);
    }
    let proposals: Vec<Proposal> = project.proposals().0.into_iter().filter(|p| all || p.author == me).collect();
    if proposals.is_empty() {
        return Ok(if all { "No open proposals.\n".into() } else { format!("You ({me}) have no open proposals.\n") });
    }
    let mut out = format!("# Open proposals{}\n\n", if all { "" } else { " (yours)" });
    for p in &proposals {
        proposal_line(&mut out, project, p);
    }
    Ok(out)
}

fn proposal_line(out: &mut String, project: &Project, p: &Proposal) {
    let target = match &p.target {
        Target::Entity(id) => format!("entity `{id}`"),
        Target::EntityType(id) => format!("entity type `{id}`"),
        Target::Event(id) => format!("event `{id}`"),
        Target::Fact(id) => format!("fact `{id}`"),
        Target::Thread(id) => format!("thread `{id}`"),
    };
    let state = match project.proposal_state(p) {
        ProposalState::Current => "waiting for the writer",
        ProposalState::TargetChanged => "the record changed since",
        ProposalState::TargetMissing => "the record no longer exists",
    };
    let _ = write!(out, "- `{}` by {} on {}: {target} ({}); {state}", p.id, p.author, p.created, p.path);
    if let Some(task) = &p.task {
        let _ = write!(out, "; task \"{task}\"");
    }
    out.push('\n');
    if !p.note.trim().is_empty() {
        let _ = writeln!(out, "  Note: {}", one_line(&p.note));
    }
}
