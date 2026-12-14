//! Read tools. Their text is written for a model: Markdown, with TOML for
//! records.

use std::fmt::Write as _;
use std::ops::Range;

use longhand_core::annotation::{Annotation, Kind, SceneAnnotations, Status};
use longhand_core::entity::{EntityFile, FieldDef, FieldKind, Provenance};
use longhand_core::proposal::{Proposal, ProposalState, Target};
use longhand_core::scene::SceneFile;
use longhand_core::story::{Event, Fact, RecordRef, Thread};
use longhand_core::text::paragraphs;
use longhand_core::{Project, Slug};
use serde::Serialize;

use crate::server::{Server, plural};
use crate::story::stale_text;
use crate::tools::{Args, ToolResult};

pub fn project_info(server: &mut Server) -> ToolResult {
    let project = &server.project;
    let mut out = format!("# {}\n", project.title());
    if !project.manifest.author.trim().is_empty() {
        let _ = writeln!(out, "by {}", project.manifest.author.trim());
    }
    out.push('\n');
    let _ = writeln!(out, "- Project folder: {}", project.root().display());

    let chapters = project.structure.chapters.len();
    let scenes = project.scenes().count();
    let unplaced = project.unplaced_scenes().len();
    let _ = write!(
        out,
        "- Manuscript: {chapters} chapter{}, {scenes} scene{}, {} words",
        plural(chapters),
        plural(scenes),
        project.manuscript_word_count()
    );
    if unplaced > 0 {
        let _ = write!(out, " ({unplaced} scene{} not placed in any chapter)", plural(unplaced));
    }
    out.push('\n');
    for line in progress_lines(project, jiff::Timestamp::now(), &jiff::tz::TimeZone::system()) {
        let _ = writeln!(out, "- {line}");
    }

    let types: Vec<String> = project
        .entity_types()
        .filter_map(|(id, ty)| match project.entities_of(id).len() {
            0 => None,
            1 => Some(format!("1 {}", ty.name.to_lowercase())),
            n => Some(format!("{n} {}", ty.plural)),
        })
        .collect();
    let entities = project.entities().count();
    let unreviewed = project.entities().filter(|(_, e)| e.meta().provenance == Provenance::Agent).count();
    let _ = writeln!(
        out,
        "- Story bible: {entities} entit{} ({}); {unreviewed} not reviewed yet (provenance `agent`)",
        if entities == 1 { "y" } else { "ies" },
        if types.is_empty() { "none yet".to_owned() } else { types.join(", ") }
    );

    let events = project.records::<Event>().len();
    let facts = project.records::<Fact>().len();
    let threads = project.records::<Thread>().len();
    let calendars = project.calendars();
    let _ = writeln!(
        out,
        "- Story records: {events} event{}, {facts} fact{}, {threads} thread{}; dates in {} (`{}`)",
        plural(events),
        plural(facts),
        plural(threads),
        calendars.default_calendar().name,
        calendars.default_id()
    );
    let stale = project.stale_records().len();
    match stale {
        0 => out.push_str("- Stale records: none\n"),
        n => _ = writeln!(out, "- Stale records: {n}, based on scenes that changed since (list_stale)"),
    }

    let author = server.agent.author();
    let (mut open, mut mine) = (0, 0);
    for id in reading_order(project) {
        for (a, _) in project.annotations(&id).iter() {
            if a.status.is_open() && matches!(a.kind, Kind::Comment | Kind::Suggestion) {
                open += 1;
                mine += usize::from(a.author == author);
            }
        }
    }
    let _ = writeln!(out, "- Open comments and suggestions: {open} ({mine} yours)");
    let proposals = project.proposals().0;
    let mine = proposals.iter().filter(|p| p.author == author).count();
    let _ = writeln!(out, "- Open proposals: {} ({mine} yours)", proposals.len());
    let _ = writeln!(out, "- You are `{author}`");
    match &server.agent.task {
        Some(task) => _ = writeln!(out, "- Current task: \"{task}\" (end it with end_task)"),
        None => _ = writeln!(out, "- No task in progress (begin_task groups your writes into one commit)"),
    }

    if !project.problems.is_empty() {
        out.push_str("\n## Files Longhand couldn't read\n\n");
        for problem in &project.problems {
            let path = problem.path.strip_prefix(project.root()).unwrap_or(&problem.path);
            let _ = writeln!(out, "- {}: {}", path.display(), problem.message);
        }
    }
    out.push_str(
        "\nRules: the manuscript is read-only (use add_annotation); records (entities, events, facts, threads) \
         with provenance `human` or `confirmed` only get proposals; see AGENTS.md in the project folder.\n",
    );
    Ok(out)
}

/// The goals (`[goals]` in longhand.toml) and the writing sessions
/// (`stats/sessions.jsonl`) at `now`, in local days of `tz`: one line each.
pub fn progress_lines(project: &Project, now: jiff::Timestamp, tz: &jiff::tz::TimeZone) -> Vec<String> {
    use longhand_core::stats;
    let goals = &project.manifest.goals;
    let (sessions, problems) = stats::read(project.root()).unwrap_or_default();
    let p = stats::progress(&sessions, goals, project.manuscript_word_count(), now, tz);
    let mut parts = Vec::new();
    if let (Some(target), Some(left)) = (p.target, p.words_left) {
        parts.push(format!("manuscript {target} words ({} written, {left} left)", p.manuscript));
    }
    match (&p.deadline, p.days_to_deadline) {
        (Some(Ok(date)), Some(days)) if days > 0 => {
            let needed = p.needed_per_day.map(|n| format!(", {n} words a day needed")).unwrap_or_default();
            parts.push(format!("deadline {date} ({days} day{} left{needed})", plural(days as usize)));
        }
        (Some(Ok(date)), _) => parts.push(format!("deadline {date} (passed)")),
        (Some(Err(e)), _) => parts.push(format!("deadline: {e}")),
        (None, _) => {}
    }
    if let Some(daily) = p.daily {
        parts.push(format!("{daily} words a day"));
    }
    if let Some(session) = goals.session.filter(|s| *s > 0) {
        parts.push(format!("sessions of {session} words"));
    }
    let mut lines = vec![if parts.is_empty() {
        "Goals: none set (`[goals]` in longhand.toml)".to_owned()
    } else {
        format!("Goals: {}", parts.join("; "))
    }];
    if sessions.is_empty() {
        lines.push(format!("Writing sessions ({}): none recorded yet", stats::SESSIONS_FILE));
    } else {
        let what = if p.daily.is_some() { "meeting the daily goal" } else { "writing" };
        let mut line = format!(
            "Writing sessions ({}): {} words today; {} day{} in a row {what}; {:.0} words a day over the last {} days",
            stats::SESSIONS_FILE,
            p.today_words,
            p.streak.days,
            plural(p.streak.days as usize),
            p.pace,
            stats::PACE_DAYS,
        );
        if let (Some(finish), Some(left)) = (p.projected_finish, p.words_left.filter(|l| *l > 0)) {
            let _ = write!(line, " (the {left} words left at that pace: done on {finish})");
        }
        if !problems.is_empty() {
            let _ = write!(line, "; {} line{} couldn't be read", problems.len(), plural(problems.len()));
        }
        lines.push(line);
    }
    lines
}

pub fn list_structure(server: &mut Server) -> ToolResult {
    let project = &server.project;
    let mut out = format!("# {}: chapters and scenes in reading order\n", project.title());
    if project.structure.chapters.is_empty() {
        out.push_str("\nNo chapters yet.\n");
    }
    for (ix, chapter) in project.structure.chapters.iter().enumerate() {
        let _ = writeln!(
            out,
            "\n## {}. {} (`{}`), {} words\n",
            ix + 1,
            chapter.title,
            chapter.id,
            project.chapter_word_count(&chapter.id)
        );
        if chapter.scenes.is_empty() {
            out.push_str("No scenes.\n");
        }
        for (n, id) in chapter.scenes.iter().enumerate() {
            scene_line(&mut out, project, &format!("{}.", n + 1), id);
        }
    }
    let unplaced = project.unplaced_scenes();
    if !unplaced.is_empty() {
        out.push_str("\n## Not placed in any chapter\n\n");
        for id in unplaced {
            scene_line(&mut out, project, "-", id);
        }
    }
    Ok(out)
}

fn scene_line(out: &mut String, project: &Project, bullet: &str, id: &Slug) {
    let Some(scene) = project.scene(id) else {
        let _ = writeln!(out, "{bullet} `{id}`: its file is missing");
        return;
    };
    let meta = scene.meta();
    let _ = write!(
        out,
        "{bullet} `{id}`: {} ({}, {} words",
        meta.title,
        meta.status.label().to_lowercase(),
        project.scene_word_count(id)
    );
    if let Some(pov) = &meta.pov {
        let _ = write!(out, ", POV `{pov}`");
    }
    out.push(')');
    if !meta.synopsis.trim().is_empty() {
        let _ = write!(out, ": {}", one_line(&meta.synopsis));
    }
    out.push('\n');
}

pub fn read_scene(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_slug("scene")?;
    let numbered = args.bool("numbered")?;
    let project = &server.project;
    let scene = find_scene(project, &id)?;
    let meta = scene.meta();
    let mut out = format!("# Scene `{id}`: {}\n\n", meta.title);

    match project.structure.position(&id) {
        Some((c, s)) => {
            let chapter = &project.structure.chapters[c];
            let _ = write!(
                out,
                "Scene {} of {} in chapter {}, {} (`{}`)",
                s + 1,
                chapter.scenes.len(),
                c + 1,
                chapter.title,
                chapter.id
            );
        }
        None => out.push_str("Not placed in any chapter"),
    }
    let _ = write!(out, "; {} words", project.scene_word_count(&id));
    let annotations = project.annotations(&id);
    let open = annotations
        .iter()
        .filter(|(a, _)| a.status.is_open() && matches!(a.kind, Kind::Comment | Kind::Suggestion) && !a.is_reply())
        .count();
    if open > 0 {
        let _ = write!(out, "; {open} open comment{} or suggestion{} (list_annotations)", plural(open), plural(open));
    }
    out.push_str(".\n");

    let mentions = project.mentions().entities_in(&id);
    if !mentions.is_empty() {
        let names: Vec<String> = mentions
            .iter()
            .map(|(e, n)| format!("{} (`{e}`) ×{n}", project.entity(e).map_or("?", |e| e.meta().name.as_str())))
            .collect();
        let _ = writeln!(out, "Mentions: {}.", names.join(", "));
    }

    let _ = write!(out, "\n## Metadata\n\n{}\n", toml_block(meta));
    let prose = scene.prose();
    if prose.trim().is_empty() {
        out.push_str("\n## Prose\n\n(empty)\n");
    } else if numbered {
        out.push_str("\n## Prose, paragraphs numbered\n\n");
        for (n, range) in paragraphs(prose).into_iter().enumerate() {
            let _ = writeln!(out, "[{}] {}\n", n + 1, &prose[range]);
        }
    } else {
        let _ = writeln!(out, "\n## Prose\n\n{}", prose.trim_end());
    }
    Ok(out)
}

pub fn list_entity_types(server: &mut Server) -> ToolResult {
    let project = &server.project;
    let mut out = String::from("# Entity types\n");
    for (id, ty) in project.entity_types() {
        let count = project.entities_of(id).len();
        let _ = writeln!(
            out,
            "\n## {} (`{id}`): {count} sheet{} in bible/{}/\n\n{}",
            ty.name,
            plural(count),
            ty.plural,
            toml_block(ty)
        );
    }
    if project.entity_types().next().is_none() {
        out.push_str("\nNo entity types. Create one with upsert_entity_type.\n");
    }
    Ok(out)
}

pub fn list_entities(server: &mut Server, args: &Args) -> ToolResult {
    let only = args.slug("type")?;
    let project = &server.project;
    if let Some(kind) = &only
        && project.entity_type(kind).is_none()
    {
        return Err(format!("there's no entity type `{kind}`; the types are: {}", type_ids(project)));
    }
    let mut out = String::new();
    let mut total = 0;
    for (kind, ty) in project.entity_types() {
        if only.as_ref().is_some_and(|o| o != kind) {
            continue;
        }
        let entities = project.entities_of(kind);
        total += entities.len();
        if entities.is_empty() && only.is_none() {
            continue;
        }
        let _ = writeln!(out, "## {} (type `{kind}`)\n", ty.name);
        if entities.is_empty() {
            out.push_str("None yet.\n");
        }
        for entity in entities {
            let meta = entity.meta();
            let _ = write!(out, "- `{}`: {}", meta.id, meta.name);
            if !meta.aliases.is_empty() {
                let _ = write!(out, " (aliases: {})", meta.aliases.join(", "));
            }
            let _ = write!(out, "; provenance `{}`", provenance_key(meta.provenance));
            if let Some(stale) = project.staleness(&RecordRef::Entity(meta.id.clone())) {
                let _ = write!(out, "; **stale**: {}", stale_text(&stale.scenes));
            }
            if let Some(summary) = meta.extra.get("summary").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty())
            {
                let _ = write!(out, "; {}", truncate(&one_line(summary), 160));
            }
            out.push('\n');
        }
        out.push('\n');
    }
    let header = match total {
        0 => "No entities yet. Create them with upsert_entity.\n".to_owned(),
        n => format!("{n} entit{}. Provenance `agent` is yours to overwrite; `human` and `confirmed` only get proposals.\n\n", if n == 1 { "y" } else { "ies" }),
    };
    Ok(format!("# Entities\n\n{header}{}", out.trim_end()))
}

pub fn read_entity(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_slug("id")?;
    let project = &server.project;
    let entity = find_entity(project, &id)?;
    let meta = entity.meta();
    let ty = project.entity_type(&meta.kind);
    let type_name = ty.map_or(meta.kind.as_str(), |t| t.name.as_str()).to_lowercase();
    let mut out = format!("# {} (`{id}`), {}\n\n", meta.name, article(&type_name));
    if let Some(path) = project.entity_path(&id) {
        let _ = writeln!(out, "File: {}", relative(project, &path));
    }
    let _ = writeln!(out, "Provenance: `{}`: {}", provenance_key(meta.provenance), provenance_rule(meta.provenance));
    if let Some(stale) = project.staleness(&RecordRef::Entity(id.clone())) {
        let _ = writeln!(
            out,
            "Stale: {} since it was written; re-read and update it with the scene in `sources` (list_stale).",
            stale_text(&stale.scenes)
        );
    }
    let proposals: Vec<Proposal> = project
        .proposals()
        .0
        .into_iter()
        .filter(|p| p.target == Target::Entity(id.clone()))
        .collect();
    for p in &proposals {
        let _ = writeln!(out, "Open proposal `{}` by {}: {}", p.id, p.author, one_line(&p.note));
    }
    let scenes = project.mentions().scenes_mentioning(&id);
    if !scenes.is_empty() {
        let count: usize = scenes.iter().map(|(_, n)| n).sum();
        let _ = writeln!(out, "Mentioned {count} time{} in {} scene{} (list_mentions).", plural(count), scenes.len(), plural(scenes.len()));
    }

    let _ = write!(out, "\n## Fields\n\n{}\n", toml_block(meta));
    let prose = entity.prose().trim();
    let _ = writeln!(out, "\n## Prose\n\n{}", if prose.is_empty() { "(empty)" } else { prose });

    match ty {
        Some(ty) => {
            let _ = writeln!(out, "\n## Fields of type `{}`\n", meta.kind);
            if ty.fields.is_empty() {
                out.push_str("None: only `name`, `aliases` and the prose.\n");
            }
            for field in &ty.fields {
                let _ = writeln!(out, "- {}", describe_field(field));
            }
            let extra: Vec<&String> =
                meta.extra.keys().filter(|k| !ty.fields.iter().any(|f| &f.key == *k)).collect();
            if !extra.is_empty() {
                let keys: Vec<String> = extra.iter().map(|k| format!("`{k}`")).collect();
                let _ = writeln!(out, "\nThis sheet also has fields its type doesn't define: {}.", keys.join(", "));
            }
        }
        None => {
            let _ = writeln!(out, "\nIts type `{}` doesn't exist.", meta.kind);
        }
    }
    Ok(out)
}

/// One line describing a type field: key, kind and constraints.
pub fn describe_field(field: &FieldDef) -> String {
    let mut out = format!("`{}` ({}", field.key, field.kind.key());
    match field.kind {
        FieldKind::Enum => {
            let _ = write!(out, ": one of {}", field.options.join(", "));
        }
        FieldKind::Ref => {
            match &field.to {
                Some(to) => _ = write!(out, " to a `{to}`"),
                None => out.push_str(" to any entity"),
            }
            if field.multiple {
                out.push_str("; a list of ids");
            } else {
                out.push_str("; one id");
            }
        }
        FieldKind::List => out.push_str(": a list of strings"),
        FieldKind::Date => out.push_str(": a string such as \"1182-03-14\""),
        FieldKind::Number => out.push_str(": a number"),
        FieldKind::Text | FieldKind::Longtext => {}
    }
    out.push(')');
    if !field.help.trim().is_empty() {
        let _ = write!(out, ": {}", one_line(&field.help));
    }
    out
}

pub fn list_mentions(server: &mut Server, args: &Args) -> ToolResult {
    let project = &server.project;
    match (args.slug("scene")?, args.slug("entity")?) {
        (Some(scene), None) => {
            let file = find_scene(project, &scene)?;
            let found = project.mentions().entities_in(&scene);
            if found.is_empty() {
                return Ok(format!(
                    "Scene `{scene}` ({}) mentions no entity by name or alias.\n",
                    file.meta().title
                ));
            }
            let mut out = format!("# Entities mentioned in scene `{scene}` ({}), most first\n\n", file.meta().title);
            for (id, n) in found {
                let (name, kind) = project
                    .entity(&id)
                    .map_or(("?".to_owned(), "?".to_owned()), |e| (e.meta().name.clone(), e.meta().kind.to_string()));
                let _ = writeln!(out, "- `{id}`: {name} ({kind}), {n} time{}", plural(n));
            }
            Ok(out)
        }
        (None, Some(entity)) => {
            let file = find_entity(project, &entity)?;
            let counts = project.mentions().scenes_mentioning(&entity);
            let name = &file.meta().name;
            if counts.is_empty() {
                return Ok(format!(
                    "No scene mentions {name} (`{entity}`) by name or alias. If the text calls them something \
                     else, add it to `aliases`.\n"
                ));
            }
            let mut out = format!("# Scenes mentioning {name} (`{entity}`), in reading order\n\n");
            for scene in reading_order(project) {
                let Some((_, n)) = counts.iter().find(|(s, _)| s == &scene) else { continue };
                let title = project.scene(&scene).map_or("?", |s| s.meta().title.as_str());
                let chapter = project.structure.chapter_of(&scene).map_or("no chapter".to_owned(), |c| format!("chapter `{}`", c.id));
                let _ = writeln!(out, "- `{scene}`: {title} ({chapter}), {n} time{}", plural(*n));
            }
            Ok(out)
        }
        _ => Err("give either `scene` (the entities it mentions) or `entity` (the scenes that mention it)".into()),
    }
}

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

// ---- Helpers -------------------------------------------------------------

/// Placed scenes in reading order, then unplaced ones.
pub fn reading_order(project: &Project) -> Vec<Slug> {
    let mut out: Vec<Slug> = project.structure.scenes().filter(|s| project.scene(s).is_some()).cloned().collect();
    out.extend(project.unplaced_scenes().into_iter().cloned());
    out
}

pub fn find_scene<'a>(project: &'a Project, id: &Slug) -> Result<&'a SceneFile, String> {
    project.scene(id).ok_or_else(|| {
        let ids: Vec<Slug> = project.scenes().map(|(id, _)| id.clone()).collect();
        format!("there's no scene `{id}`.{} list_structure lists them all.", did_you_mean(id, &ids))
    })
}

pub fn find_entity<'a>(project: &'a Project, id: &Slug) -> Result<&'a EntityFile, String> {
    project.entity(id).ok_or_else(|| {
        let ids: Vec<Slug> = project.entities().map(|(id, _)| id.clone()).collect();
        format!("there's no entity `{id}`.{} list_entities or search can find it.", did_you_mean(id, &ids))
    })
}

pub(crate) fn did_you_mean(id: &Slug, ids: &[Slug]) -> String {
    let near: Vec<String> = ids
        .iter()
        .filter(|other| {
            other.as_str().contains(id.as_str())
                || id.as_str().contains(other.as_str())
                || crate::search::edit_distance(other.as_str(), id.as_str()) <= 2
        })
        .take(5)
        .map(|s| format!("`{s}`"))
        .collect();
    if near.is_empty() { String::new() } else { format!(" Did you mean {}?", near.join(", ")) }
}

pub fn type_ids(project: &Project) -> String {
    let ids: Vec<String> = project.entity_types().map(|(id, _)| format!("`{id}`")).collect();
    if ids.is_empty() { "(none)".into() } else { ids.join(", ") }
}

/// A record as a fenced TOML block; JSON if it can't be TOML (a null
/// somewhere).
pub fn toml_block<T: Serialize>(value: &T) -> String {
    match toml::to_string_pretty(value) {
        Ok(text) => format!("```toml\n{}\n```", text.trim_end()),
        Err(_) => format!("```json\n{}\n```", serde_json::to_string_pretty(value).unwrap_or_default()),
    }
}

pub fn provenance_key(p: Provenance) -> &'static str {
    match p {
        Provenance::Agent => "agent",
        Provenance::Human => "human",
        Provenance::Confirmed => "confirmed",
    }
}

pub fn provenance_rule(p: Provenance) -> &'static str {
    match p {
        Provenance::Agent => "written by an agent, not reviewed; you may change it",
        Provenance::Human => "written or edited by the writer; your changes become proposals",
        Provenance::Confirmed => "reviewed by the writer; your changes become proposals",
    }
}

/// The 1-based paragraph a range starts in.
pub fn paragraph_of(paras: &[Range<usize>], range: &Range<usize>) -> usize {
    paras.iter().position(|p| range.start <= p.end).map_or(paras.len().max(1), |i| i + 1)
}

pub fn relative(project: &Project, path: &std::path::Path) -> String {
    path.strip_prefix(project.root()).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

pub fn kind_name(kind: &Kind) -> &str {
    match kind {
        Kind::Comment => "comment",
        Kind::Suggestion => "suggestion",
        Kind::Link => "link",
        Kind::NoLink => "no-link",
        Kind::Revision => "revision mark",
        Kind::Other(other) => other,
    }
}

fn status_name(status: Status) -> &'static str {
    match status {
        Status::Open => "open",
        Status::Resolved => "resolved",
        Status::Applied => "applied",
        Status::Rejected => "rejected",
    }
}

fn who(a: &Annotation, me: &str) -> String {
    match a.author.as_str() {
        "" => "unknown".into(),
        author if author == me => format!("{author} (you)"),
        "human" => "human (the writer)".into(),
        author => author.into(),
    }
}

fn article(word: &str) -> String {
    let vowel = word.starts_with(|c: char| "aeiou".contains(c));
    format!("{} {word}", if vowel { "an" } else { "a" })
}

pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn indent(text: &str, prefix: &str) -> String {
    text.lines().collect::<Vec<_>>().join(&format!("\n{prefix}"))
}

pub fn truncate(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((ix, _)) => format!("{}…", &text[..ix]),
        None => text.to_owned(),
    }
}
