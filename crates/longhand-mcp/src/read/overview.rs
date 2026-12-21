//! project_info, the overview an agent starts from, and the goals and
//! writing-progress lines it shows.

use std::fmt::Write as _;

use longhand_core::Project;
use longhand_core::num::LossyFrom;
use longhand_core::annotation::Kind;
use longhand_core::entity::Provenance;
use longhand_core::story::{Event, Fact, Thread};

use super::reading_order;
use crate::server::{Server, plural};
use crate::tools::ToolResult;

pub fn project_info(server: &mut Server) -> ToolResult {
    let project = &server.project;
    let mut out = format!("# {}\n", project.title());
    if !project.manifest.author.trim().is_empty() {
        // Writing to a `String` can't fail, here and throughout this file.
        writeln!(out, "by {}", project.manifest.author.trim()).ok();
    }
    out.push('\n');
    writeln!(out, "- Project folder: {}", project.root().display()).ok();

    // Every level in use, and the lowest always: "2 parts, 14 chapters".
    let levels = project.levels();
    let sections: Vec<String> = levels.field_types()
        .map(|level| (level, project.structure.sections.iter().filter(|s| s.level == level.id).count()))
        .filter(|(level, n)| !levels.is_leaf(&level.id) && (*n > 0 || levels.is_chapter_level(&level.id)))
        .map(|(level, n)| level.count(n))
        .collect();
    let scenes = project.scenes().count();
    let unplaced = project.unplaced_scenes().len();
    write!(
        out,
        "- Manuscript: {}, {scenes} scene{}, {} words",
        sections.join(", "),
        plural(scenes),
        project.manuscript_word_count()
    ).ok();
    if unplaced > 0 {
        write!(out, " ({unplaced} scene{} not placed in any {})", plural(unplaced), levels.chapter_level().lower()).ok();
    }
    out.push('\n');
    if project.manuscripts().next().is_some() {
        for level in levels.manuscript_levels() {
            writeln!(out, "- {} (`{}`) has role `manuscript`. Shared Codex and story, in binder order.", level.name, level.id).ok();
        }
        for book in project.manuscripts() {
            writeln!(out, "  - {} (`{}`), {} words", book.title, book.id, project.section_word_count(&book.id)).ok();
        }
    }
    for line in progress_lines(project, jiff::Timestamp::now(), &jiff::tz::TimeZone::system()) {
        writeln!(out, "- {line}").ok();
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
    writeln!(
        out,
        "- Codex: {entities} entit{} ({}); {unreviewed} not reviewed yet (provenance `agent`)",
        if entities == 1 { "y" } else { "ies" },
        if types.is_empty() { "none yet".to_owned() } else { types.join(", ") }
    ).ok();

    let events = project.records::<Event>().len();
    let facts = project.records::<Fact>().len();
    let threads = project.records::<Thread>().len();
    let calendars = project.calendars();
    writeln!(
        out,
        "- Story records: {events} event{}, {facts} fact{}, {threads} thread{}; dates in {} (`{}`)",
        plural(events),
        plural(facts),
        plural(threads),
        calendars.default_calendar().name,
        calendars.default_id()
    ).ok();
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
    writeln!(out, "- Open comments and suggestions: {open} ({mine} yours)").ok();
    let proposals = project.proposals().0;
    let mine = proposals.iter().filter(|p| p.author == author).count();
    writeln!(out, "- Open proposals: {} ({mine} yours)", proposals.len()).ok();
    let findings: Vec<_> = project.findings().into_iter().filter(|f| f.finding().status.is_open()).collect();
    let mine = findings.iter().filter(|f| f.finding().author == author).count();
    writeln!(out, "- Open findings: {} ({mine} yours; list_findings)", findings.len()).ok();
    writeln!(out, "- You are `{author}`").ok();
    match &server.agent.task {
        Some(task) => _ = writeln!(out, "- Current task: \"{task}\" (end it with end_task)"),
        None => _ = writeln!(out, "- No task in progress (begin_task groups your writes into one commit)"),
    }

    if !project.problems.is_empty() {
        out.push_str("\n## Files Longhand couldn't read\n\n");
        for problem in &project.problems {
            let path = problem.path.strip_prefix(project.root()).unwrap_or(&problem.path);
            writeln!(out, "- {}: {}", path.display(), problem.message).ok();
        }
    }
    out.push_str(
        "\nRules: the manuscript is read-only (use add_annotation); records (entities, events, facts, threads) \
         with provenance `human` or `confirmed` only get proposals; see AGENTS.md in the project folder.\n",
    );
    out.push_str(&crate::server::guidance(project));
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
            parts.push(format!("deadline {date} ({days} day{} left{needed})", plural(usize::lossy_from(days))));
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
            plural(usize::lossy_from(p.streak.days)),
            p.pace,
            stats::PACE_DAYS,
        );
        if let (Some(finish), Some(left)) = (p.projected_finish, p.words_left.filter(|l| *l > 0)) {
            write!(line, " (the {left} words left at that pace: done on {finish})").ok();
        }
        if !problems.is_empty() {
            write!(line, "; {} line{} couldn't be read", problems.len(), plural(problems.len())).ok();
        }
        lines.push(line);
    }
    lines
}
