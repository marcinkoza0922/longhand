//! The findings tools (`docs/design/ui/views/findings.md`, "The agent"):
//! listing findings, and adding, changing and withdrawing the agent's own.
//! The rules (whose finding may change, what may be raised again) are
//! enforced by `longhand_core::agent`.

use std::fmt::Write as _;

use longhand_core::Slug;
use longhand_core::agent::{FindingInput, FindingUpdate, PassageInput};
use longhand_core::finding::{FindingKind, FindingStatus, PlacedFinding};
use longhand_core::text::paragraphs;
use serde_json::{Map, Value};

use crate::read::{find_scene, indent, one_line, paragraph_of, truncate, who_is};
use crate::server::{Server, plural};
use crate::tools::{Args, ToolResult};
use crate::write::refused;

/// How much of a summary a commit message's line quotes.
const CHANGE_CHARS: usize = 60;

pub fn list_findings(server: &mut Server, args: &Args) -> ToolResult {
    let status = match args.str("status")?.map(str::trim) {
        None => Some(FindingStatus::Open),
        Some("all") => None,
        Some(key) => Some(
            FindingStatus::from_key(key)
                .ok_or_else(|| format!("`status` must be open, dismissed, resolved or all, not {key}"))?,
        ),
    };
    let kind = args.str("kind")?.map(kind_arg).transpose()?;
    let check = args.slug("check")?;
    let scene = args.slug("scene")?;
    if let Some(scene) = &scene {
        find_scene(&server.project, scene)?;
    }
    let all = server.project.findings();
    let total = all.len();
    let shown: Vec<&PlacedFinding> = all
        .into_iter()
        .filter(|f| status.is_none_or(|s| f.finding().status == s))
        .filter(|f| kind.is_none_or(|k| f.finding().kind == k))
        .filter(|f| check.as_ref().is_none_or(|id| f.finding().check.as_ref().is_some_and(|c| &c.id == id)))
        .filter(|f| scene.as_ref().is_none_or(|s| f.finding().passages.iter().any(|p| &p.scene == s)))
        .collect();
    if shown.is_empty() {
        return Ok(match total {
            0 => "The project has no findings yet.".to_owned(),
            n => format!("No findings match ({n} in all; status \"all\" lists dismissed and resolved ones too)."),
        });
    }
    let mut out = format!("{} finding{}:\n", shown.len(), plural(shown.len()));
    for finding in shown {
        out.push('\n');
        describe(server, finding, &mut out);
    }
    Ok(out)
}

/// One finding, with everything an agent needs to judge or change it.
fn describe(server: &Server, placed: &PlacedFinding, out: &mut String) {
    let finding = placed.finding();
    // Writing to a `String` can't fail, here and below.
    write!(out, "- `{}` {}, {}, by {}", finding.id, finding.kind, finding.status.key(), {
        who_is(&finding.author, &server.agent.author())
    })
    .ok();
    if let Some(reason) = &finding.reason {
        write!(out, " (reason: \"{}\")", one_line(reason)).ok();
    }
    writeln!(out, ": {}", indent(finding.summary.trim(), "  ")).ok();
    if let Some(check) = &finding.check {
        let changed = if check.changed(&server.project) { " [check changed or removed]" } else { "" };
        writeln!(out, "  Check `{}` — {} (hash {}){changed}", check.id, check.name, check.hash).ok();
    }
    if finding.uncertain {
        out.push_str("  Uncertain. Verification needed.\n");
    }
    for source in &finding.evidence {
        writeln!(out, "  Evidence: {}", one_line(source)).ok();
    }
    for (ix, (passage, range)) in placed.passages().enumerate() {
        let place = match (server.project.scene(&passage.scene), range) {
            (Some(scene), Some(range)) => {
                format!("`{}`, paragraph {}", passage.scene, paragraph_of(&paragraphs(scene.prose()), range))
            }
            (Some(_), None) => format!("`{}`, no longer found in its prose", passage.scene),
            (None, _) => format!("`{}`, which no longer exists", passage.scene),
        };
        write!(out, "  {}. {place}: \"{}\"", ix + 1, indent(&passage.quote, "     ")).ok();
        if range.is_some() && placed.passage_changed(ix) {
            write!(out, " [changed since it was found: \"{}\"]", indent(&passage.found, "     ")).ok();
        }
        if !passage.note.trim().is_empty() {
            write!(out, " ({})", one_line(&passage.note)).ok();
        }
        out.push('\n');
    }
    if !finding.records.is_empty() {
        writeln!(out, "  Records: {}", finding.records.join(", ")).ok();
    }
}

pub fn add_finding(server: &mut Server, args: &Args) -> ToolResult {
    let kind = kind_arg(args.required_str("kind")?)?;
    let input = FindingInput {
        review: longhand_core::editorial::Evidence {
            check: args.slug("check")?,
            sources: strings_arg(args, "evidence")?.unwrap_or_default(),
            uncertain: args.bool("uncertain")?,
        },
        kind,
        summary: args.required_str("summary")?.to_owned(),
        passages: passages_arg(server, args, "passages")?,
        records: strings_arg(args, "records")?.unwrap_or_default(),
    };
    let summary = truncate(&one_line(&input.summary), CHANGE_CHARS);
    let (id, path) = server.project.agent_add_finding(&server.agent, input).map_err(refused)?;
    let text = format!("Added finding `{id}` ({kind}, {}).", path.display());
    server.record_write([path], format!("Found {}: {summary} ({id})", with_article(kind)));
    Ok(text)
}

pub fn update_finding(server: &mut Server, args: &Args) -> ToolResult {
    let id = args.required_slug("id")?;
    if args.bool("withdraw")? {
        if args.raw().iter().any(|(key, value)| !value.is_null() && !matches!(key.as_str(), "id" | "withdraw")) {
            return Err("`withdraw` deletes the finding; give it alone with `id`".into());
        }
        let path = server.project.agent_withdraw_finding(&server.agent, &id).map_err(refused)?;
        server.record_write([path], format!("Withdrew finding {id}"));
        return Ok(format!("Withdrew finding `{id}`: it's deleted."));
    }
    let update = FindingUpdate {
        check: args.slug("check")?,
        evidence: strings_arg(args, "evidence")?,
        uncertain: args.raw().get("uncertain").filter(|v| !v.is_null()).map(|_| args.bool("uncertain")).transpose()?,
        summary: args.str("summary")?.map(str::to_owned),
        kind: args.str("kind")?.map(kind_arg).transpose()?,
        add_passages: passages_arg(server, args, "add_passages")?,
        remove_passages: numbers_arg(args, "remove_passages")?,
        records: strings_arg(args, "records")?,
    };
    let path = server.project.agent_update_finding(&server.agent, &id, update).map_err(refused)?;
    server.record_write([path], format!("Updated finding {id}"));
    let mut out = "Updated:\n".to_owned();
    if let Some(finding) = server.project.finding(&id) {
        describe(server, finding, &mut out);
    }
    Ok(out)
}

// ---- Arguments -----------------------------------------------------------

pub(crate) fn kind_arg(key: &str) -> Result<FindingKind, String> {
    let keys = FindingKind::ALL.map(FindingKind::key);
    FindingKind::from_key(key.trim()).ok_or_else(|| format!("\"{key}\" isn't a kind of finding: use {}", keys.join(", ")))
}

fn passages_arg(server: &Server, args: &Args, key: &str) -> Result<Vec<PassageInput>, String> {
    let items = args.array(key)?.map(Vec::as_slice).unwrap_or_default();
    (items.iter().enumerate())
        .map(|(n, item)| {
            let Value::Object(map) = item else {
                return Err(format!("`{key}` must be a list of objects with `scene` and `quote`, not {item}"));
            };
            passage_arg(server, map).map_err(|e| format!("in `{key}`, passage {}: {e}", n + 1))
        })
        .collect()
}

fn passage_arg(server: &Server, map: &Map<String, Value>) -> Result<PassageInput, String> {
    const KEYS: [&str; 5] = ["scene", "quote", "paragraph", "occurrence", "note"];
    if let Some(unknown) = map.keys().find(|k| !KEYS.contains(&k.as_str())) {
        return Err(format!("unknown key `{unknown}`; a passage takes: {}", KEYS.join(", ")));
    }
    let args = Args::new(map);
    let scene: Slug = args.required_slug("scene")?;
    find_scene(&server.project, &scene)?;
    Ok(PassageInput {
        scene,
        quote: args.required_str("quote")?.to_owned(),
        paragraph: args.positive("paragraph")?,
        occurrence: args.positive("occurrence")?,
        note: args.str("note")?.unwrap_or_default().to_owned(),
    })
}

fn strings_arg(args: &Args, key: &str) -> Result<Option<Vec<String>>, String> {
    let Some(items) = args.array(key)? else { return Ok(None) };
    let strings = items.iter().map(|item| {
        item.as_str().map(str::to_owned).ok_or_else(|| format!("`{key}` must be a list of strings, not {item}"))
    });
    strings.collect::<Result<_, _>>().map(Some)
}

fn numbers_arg(args: &Args, key: &str) -> Result<Vec<usize>, String> {
    let items = args.array(key)?.map(Vec::as_slice).unwrap_or_default();
    let number = |item: &Value| item.as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n > 0);
    (items.iter())
        .map(|item| number(item).ok_or_else(|| format!("`{key}` must be a list of passage numbers from 1, not {item}")))
        .collect()
}

/// The kind in a sentence: "a plot hole", "an unexplained point".
fn with_article(kind: FindingKind) -> &'static str {
    match kind {
        FindingKind::Contradiction => "a contradiction",
        FindingKind::PlotHole => "a plot hole",
        FindingKind::LooseEnd => "a loose end",
        FindingKind::Unexplained => "an unexplained point",
        FindingKind::Continuity => "a continuity problem",
        FindingKind::Other => "a problem",
    }
}
