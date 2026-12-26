//! List, report and discuss issues across manuscript and Codex sources.

use std::fmt::Write as _;

use longhand_core::agent::{IssueInput, IssueUpdate};
use longhand_core::issue::{IssueKind, IssueStatus, PlacedIssue};
use longhand_core::review::{EntryEvidence, ReviewKey};
use longhand_core::text::paragraphs;
use serde_json::Value;

use crate::read::{indent, one_line, paragraph_of, truncate, who_is};
use crate::server::{Server, plural};
use crate::tools::{Args, ToolResult};
use crate::write::refused;

/// How much of a summary a commit message's line quotes.
const CHANGE_CHARS: usize = 60;

pub fn list_issues(server: &mut Server, args: &Args) -> ToolResult {
    let status = match args.str("status")?.map(str::trim) {
        None => Some(IssueStatus::Open),
        Some("all") => None,
        Some(key) => Some(
            IssueStatus::from_key(key)
                .ok_or_else(|| format!("`status` must be open, dismissed, resolved or all, not {key}"))?,
        ),
    };
    let kind = args.str("kind")?.map(kind_arg).transpose()?;
    let scope = crate::locations::document(args)?;
    let rows = server.project.review(None).0;
    let all = server.project.findings();
    let total = all.len();
    let shown: Vec<&PlacedIssue> = all
        .into_iter()
        .filter(|f| status.is_none_or(|s| f.finding().status == s))
        .filter(|f| kind.is_none_or(|k| f.finding().kind == k))
        .filter(|f| {
            rows.iter().any(|r| {
                r.key == ReviewKey::Issue(f.finding().id.clone())
                    && scope
                        .as_ref()
                        .is_none_or(|doc| r.locations.iter().any(|loc| &loc.document == doc))
            })
        })
        .collect();
    if shown.is_empty() {
        return Ok(match total {
            0 => "The project has no issues yet.".to_owned(),
            n => format!("No issues match ({n} in all; status \"all\" lists dismissed and resolved ones too)."),
        });
    }
    let mut out = format!("{} issue{}:\n", shown.len(), plural(shown.len()));
    for finding in shown {
        out.push('\n');
        describe(server, &rows, finding, &mut out);
    }
    Ok(out)
}

/// One finding, with everything an agent needs to judge or change it.
fn describe(server: &Server, rows: &[longhand_core::review::Summary], placed: &PlacedIssue, out: &mut String) {
    let finding = placed.finding();
    let row = rows.iter().find(|r| r.key == ReviewKey::Issue(finding.id.clone()));
    // Writing to a `String` can't fail, here and below.
    write!(
        out,
        "- `{}` {}, {}, by {}",
        finding.id,
        finding.kind,
        finding.status.key(),
        { who_is(&finding.author, &server.agent.author()) }
    )
    .ok();
    if let Some(reason) = &finding.reason {
        write!(out, " (reason: \"{}\")", one_line(reason)).ok();
    }
    writeln!(out, ": {}", indent(finding.summary.trim(), "  ")).ok();
    if finding.uncertain {
        out.push_str("  Uncertain. Verification needed.\n");
    }
    for source in &finding.evidence {
        writeln!(out, "  Evidence: {}", one_line(source)).ok();
    }
    for (ix, (passage, range)) in placed.passages().enumerate() {
        let place = match (server.project.scene(&passage.scene), range) {
            (Some(scene), Some(range)) => {
                format!(
                    "`{}`, paragraph {}",
                    passage.scene,
                    paragraph_of(&paragraphs(scene.prose()), range)
                )
            }
            (Some(_), None) => format!("`{}`, unplaced, no longer found in its prose", passage.scene),
            (None, _) => format!("`{}`, missing scene", passage.scene),
        };
        write!(out, "  {}. {place}: \"{}\"", ix + 1, indent(&passage.quote, "     ")).ok();

        if range.is_some() && placed.passage_changed(ix) {
            write!(
                out,
                " [changed since it was found: \"{}\"]",
                indent(&passage.found, "     ")
            )
            .ok();
        }
        if !passage.note.trim().is_empty() {
            write!(out, " ({})", one_line(&passage.note)).ok();
        }
        writeln!(out, " [id: {}]", passage.id).ok();
    }
    for entry in &finding.entries {
        let slot = match &entry.evidence {
            EntryEvidence::Entry { .. } => "entry".to_owned(),
            EntryEvidence::Notes => "notes".to_owned(),
            EntryEvidence::Field { key, .. } => format!("field key={key}"),
        };
        let location = row.and_then(|r| r.locations.iter().find(|l| l.id.as_ref() == Some(&entry.id)));
        let state = location.map_or(longhand_core::review::Availability::Missing, |l| l.availability);
        let original = location.map_or("", |l| l.excerpt.as_str());
        writeln!(
            out,
            "  [id: {}] entry `{}` slot={slot} {state:?}: {original} {}",
            entry.id, entry.entry, entry.note
        )
        .ok();
    }
    for reply in &finding.replies {
        writeln!(out, "  Reply `{}` by {}: {}", reply.id, reply.author, reply.body).ok();
    }
    for linked in rows.iter().filter(|r| r.issue.as_ref() == Some(&finding.id)) {
        writeln!(out, "  Linked suggestion `{}`", crate::locations::key(&linked.key)).ok();
    }
    if !finding.records.is_empty() {
        writeln!(out, "  Records: {}", finding.records.join(", ")).ok();
    }
}

pub fn add_issue(server: &mut Server, args: &Args) -> ToolResult {
    let kind = kind_arg(args.required_str("kind")?)?;
    let input = IssueInput {
        evidence: strings_arg(args, "evidence")?.unwrap_or_default(),
        uncertain: args.bool("uncertain")?,
        kind,
        summary: args.required_str("summary")?.to_owned(),
        locations: locations_arg(server, args, "locations")?,
        records: strings_arg(args, "records")?.unwrap_or_default(),
    };
    let summary = truncate(&one_line(&input.summary), CHANGE_CHARS);
    let (id, path) = server.project.agent_add_issue(&server.agent, input).map_err(refused)?;
    let text = format!("Added issue `{id}` ({kind}, {}).", path.display());
    server.record_write([path], format!("Found {}: {summary} ({id})", with_article(kind)));
    Ok(text)
}

pub fn update_issue(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_slug("id")?;
    if args.bool("withdraw")? {
        if args.raw().len() != 2 {
            return Err("`withdraw` deletes the issue; give it alone with `id`".into());
        }
        let path = server
            .project
            .agent_withdraw_issue(&server.agent, &id)
            .map_err(refused)?;
        server.record_write([path], format!("Withdrew issue {id}"));
        return Ok(format!("Withdrew issue `{id}`: it's deleted."));
    }
    if args.array("add_locations")?.is_some_and(Vec::is_empty) {
        return Err("Omit add_locations or give at least one location.".into());
    }
    let update = IssueUpdate {
        evidence: strings_arg(args, "evidence")?,
        uncertain: args.opt_bool("uncertain")?,
        summary: args.str("summary")?.map(str::to_owned),
        kind: args.str("kind")?.map(kind_arg).transpose()?,
        add_locations: locations_arg(server, args, "add_locations")?,
        remove_locations: args.slug_list("remove_locations")?.unwrap_or_default(),
        records: strings_arg(args, "records")?,
    };
    let path = server
        .project
        .agent_update_issue(&server.agent, &id, update)
        .map_err(refused)?;
    server.record_write([path], format!("Updated issue {id}"));
    let mut out = "Updated:\n".to_owned();
    if let Some(finding) = server.project.finding(&id) {
        describe(server, &server.project.review(None).0, finding, &mut out);
    }
    Ok(out)
}

// ---- Arguments -----------------------------------------------------------

pub(crate) fn kind_arg(key: &str) -> Result<IssueKind, String> {
    let keys = IssueKind::ALL.map(IssueKind::key);
    IssueKind::from_key(key.trim()).ok_or_else(|| format!("\"{key}\" isn't a kind of issue: use {}", keys.join(", ")))
}

pub fn reply_to_issue(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_slug("id")?;
    server
        .project
        .reply(
            &ReviewKey::Issue(id.clone()),
            &server.agent.author(),
            args.required_str("body")?,
        )
        .map_err(refused)?;
    let path = server.project.finding_path(&id);
    server.record_write(
        [path
            .strip_prefix(server.project.root())
            .map_err(|e| e.to_string())?
            .to_owned()],
        format!("Replied to issue {id}"),
    );
    Ok(format!("Replied to issue `{id}`."))
}

fn locations_arg(
    server: &Server,
    args: &Args,
    key: &str,
) -> Result<Vec<(longhand_core::review::Target, String)>, String> {
    let items = args.array(key)?.map(Vec::as_slice).unwrap_or_default();
    items
        .iter()
        .map(|item| {
            let map = item.as_object().ok_or("Give a list of objects.")?;
            let keys = [
                "scene",
                "entry",
                "slot",
                "key",
                "quote",
                "paragraph",
                "occurrence",
                "note",
            ];
            if let Some(unknown) = map.keys().find(|k| !keys.contains(&k.as_str())) {
                return Err(format!("unknown key `{unknown}`"));
            }
            if map.values().any(Value::is_null) {
                return Err("Omit unused location keys.".into());
            }
            let args = Args::new(map);
            Ok((
                crate::locations::location(&server.project, &args)?,
                args.str("note")?.unwrap_or_default().into(),
            ))
        })
        .collect()
}

fn strings_arg(args: &Args, key: &str) -> Result<Option<Vec<String>>, String> {
    let Some(items) = args.array(key)? else { return Ok(None) };
    let strings = items.iter().map(|item| {
        item.as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("`{key}` must be a list of strings, not {item}"))
    });
    strings.collect::<Result<_, _>>().map(Some)
}

/// The kind in a sentence: "a plot hole", "an unexplained point".
fn with_article(kind: IssueKind) -> &'static str {
    match kind {
        IssueKind::Contradiction => "a contradiction",
        IssueKind::PlotHole => "a plot hole",
        IssueKind::LooseEnd => "a loose end",
        IssueKind::Unexplained => "an unexplained point",
        IssueKind::Continuity => "a continuity problem",
        IssueKind::Other => "a problem",
    }
}
