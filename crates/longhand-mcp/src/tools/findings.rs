//! The findings tools' definitions. They say, as the prompt and `AGENTS.md`
//! do, to describe problems and never to fix them.

use longhand_core::finding::FindingKind;
use serde_json::{Value, json};

use super::Tool;
use crate::findings;

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "list_editorial_checks",
        title: "Available editorial checks",
        description: "List the writer's enabled checks by name and stable ID. Run only the checks and scope the writer requests with editorial_review.",
        read_only: true,
        properties: || json!({}),
        required: &[],
        run: |s, _| {
            let names: Vec<_> = s.project.editorial_checks().values().filter(|c| c.enabled)
                .map(|c| format!("- `{}` — {}", c.id, c.name)).collect();
            Ok(if names.is_empty() { "No enabled editorial checks.".into() } else { names.join("\n") })
        },
    },
    Tool {
        name: "read_editorial_check",
        title: "Read an editorial check",
        description: "Read an enabled check's instructions, examples and exceptions before reviewing. Use an ID from list_editorial_checks.",
        read_only: true,
        properties: || json!({ "id": check_schema() }),
        required: &["id"],
        run: |s, args| s.project.enabled_check(&args.required_slug("id")?)
            .map(|check| check.text.clone()).map_err(|error| error.to_string()),
    },
    Tool {
        name: "list_findings",
        title: "List findings",
        description: "Problems found in the story: plot holes, loose ends, contradictions, unexplained points and \
            continuity slips, each with the passages involved, its status and who raised it. Open ones by default; \
            `status` \"all\" adds what the writer dismissed (with their reason) or resolved. Call it with \"all\" \
            before looking for problems, so you don't raise one again. Passages are numbered for update_finding; \
            one marked as changed was edited since it was found, so the writer may have fixed the problem.",
        read_only: true,
        properties: || {
            json!({
                "status": { "type": "string", "enum": ["open", "dismissed", "resolved", "all"], "description": "Default open." },
                "scene": { "type": "string", "description": "Only findings with a passage in this scene." },
                "check": { "type": "string", "description": "Only findings for this editorial check ID, even if removed." },
                "kind": kind_schema(),
            })
        },
        required: &[],
        run: findings::list_findings,
    },
    Tool {
        name: "add_finding",
        title: "Add a finding",
        description: "Record a problem in the story for the writer, with every passage involved. Describe what is \
            wrong and never how to fix it: no solutions, no rewrites, and no suggestions or comments proposing \
            changes beside it. Kinds: `contradiction` (two passages, or a passage and a record, can't both be \
            true), `plot-hole` (an event the story's own logic doesn't allow), `loose-end` (something set up and \
            never paid off), `unexplained` (something that happens without a cause the reader is given), \
            `continuity` (a detail that drifts: a name, an eye color, an injury, a date), `other`. Each passage \
            is an exact quote, found as in add_annotation. Refused if the writer dismissed the same finding and \
            the text there hasn't changed, or if an open one already covers it.",
        read_only: false,
        properties: || {
            json!({
                "kind": kind_schema(),
                "summary": { "type": "string", "description": "What is wrong, in a sentence or two; at most 400 characters." },
                "passages": passages_schema("Every passage involved, at least one."),
                "check": check_schema(),
                "evidence": evidence_schema(),
                "uncertain": { "type": "boolean", "description": "True when evidence is inconclusive." },
                "records": records_schema(),
            })
        },
        required: &["kind", "summary", "passages"],
        run: findings::add_finding,
    },
    Tool {
        name: "update_finding",
        title: "Change or withdraw your finding",
        description: "Change one of your own open findings: its summary, kind or records, or the passages it has; \
            what you don't give stays. Use it to extend a finding with a passage you found later rather than add \
            a second one. `withdraw` deletes it, if you were wrong. The writer's findings, other agents', and \
            dismissed or resolved ones can't be changed. Describe the problem, never a fix.",
        read_only: false,
        properties: || {
            json!({
                "id": { "type": "string", "description": "The finding's id (from list_findings)." },
                "summary": { "type": "string", "description": "Replaces the summary; at most 400 characters." },
                "kind": kind_schema(),
                "add_passages": passages_schema("Passages to add."),
                "check": check_schema(),
                "evidence": evidence_schema(),
                "uncertain": { "type": "boolean", "description": "True when evidence is inconclusive." },
                "remove_passages": {
                    "type": "array",
                    "items": { "type": "integer", "minimum": 1 },
                    "description": "Numbers of passages to take out, as list_findings shows them.",
                },
                "records": records_schema(),
                "withdraw": { "type": "boolean", "description": "Delete the finding. Give only `id` with it." },
            })
        },
        required: &["id"],
        run: findings::update_finding,
    },
];

fn check_schema() -> Value {
    json!({ "type": "string", "description": "Enabled editorial check ID. Longhand records its name and hash." })
}

fn evidence_schema() -> Value {
    json!({ "type": "array", "items": { "type": "string" }, "description": "References to evidence actually consulted." })
}

fn kind_schema() -> Value {
    json!({ "type": "string", "enum": FindingKind::ALL.map(FindingKind::key) })
}

fn passages_schema(description: &str) -> Value {
    json!({
        "type": "array",
        "description": description,
        "items": {
            "type": "object",
            "properties": {
                "scene": { "type": "string", "description": "The scene id." },
                "quote": { "type": "string", "description": "Exact text from the scene's prose, as read_scene shows it." },
                "paragraph": { "type": "integer", "minimum": 1, "description": "The paragraph the quote is in (1-based)." },
                "occurrence": { "type": "integer", "minimum": 1, "description": "Which occurrence of the quote (within `paragraph`, if given), 1-based." },
                "note": { "type": "string", "description": "What this passage contributes to the problem, not a fix." },
            },
            "required": ["scene", "quote"],
            "additionalProperties": false,
        },
    })
}

fn records_schema() -> Value {
    json!({
        "type": "array",
        "items": { "type": "string" },
        "description": "Records involved, by kind and id: `entity:mara-voss`, `event:mara-arrives`, `fact:…`, `thread:…`.",
    })
}
