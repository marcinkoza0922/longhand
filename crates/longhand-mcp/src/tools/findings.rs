//! The issues tools' definitions. They say, as the prompt and `AGENTS.md`
//! do, to describe problems and never to fix them.

use longhand_core::issue::IssueKind;
use serde_json::{Value, json};

use super::Tool;
use crate::findings;

pub(super) const TOOLS: &[Tool] = &[
    Tool {
        name: "list_issues",
        title: "List issues",
        description: "Problems found in the story: plot holes, loose ends, contradictions, unexplained points and \
            continuity slips, each with the scene and entry locations involved, its status and who raised it. Open ones by default; \
            `status` \"all\" adds what the writer dismissed (with their reason) or resolved. Call it with \"all\" \
            before looking for problems, so you don't raise one again. Locations have stable IDs for update_issue; \
            one marked as changed was edited since it was found, so the writer may have fixed the problem.",
        read_only: true,
        properties: || {
            json!({
                "status": { "type": "string", "enum": ["open", "dismissed", "resolved", "all"], "description": "Default open." },
                "scene": { "type": "string", "description": "Only issues with a passage in this scene." },
                "entry": {"type": "string"},
                "kind": kind_schema(),
            })
        },
        required: &[],
        run: findings::list_issues,
    },
    Tool {
        name: "add_issue",
        title: "Add an issue",
        description: "Record a problem in the story for the writer, with all scene or entry locations. Describe what is \
            wrong and never how to fix it: no solutions, no rewrites, and no suggestions or comments proposing \
            changes beside it. Kinds: `contradiction` (two passages, or a passage and a record, can't both be \
            true), `plot-hole` (an event the story's own logic doesn't allow), `loose-end` (something set up and \
            never paid off), `unexplained` (something that happens without a cause the reader is given), \
            `continuity` (a detail that drifts: a name, an eye color, an injury, a date), `other`. Each scene passage \
            is an exact quote, found as in add_annotation. Refused if the writer dismissed the same issue and \
            the text there hasn't changed, or if an open one already covers it.",
        read_only: false,
        properties: || {
            json!({
                "kind": kind_schema(),
                "summary": { "type": "string", "description": "What is wrong, in a sentence or two; at most 400 characters." },
                "locations": locations_schema("Every scene or Codex location involved, at least one."),
                "evidence": evidence_schema(),
                "uncertain": { "type": "boolean", "description": "True when evidence is inconclusive." },
                "records": records_schema(),
            })
        },
        required: &["kind", "summary", "locations"],
        run: findings::add_issue,
    },
    Tool {
        name: "update_issue",
        title: "Change or withdraw your issue",
        description: "Change one of your own open issues: its summary, kind or records, or its locations; \
            omitted fields stay unchanged. Use it to extend an issue with a passage you found later rather than add \
            a second one. `withdraw` deletes it only if untouched. The writer's issues, other agents', and \
            dismissed or resolved ones can't be changed. Describe the problem, never a fix.",
        read_only: false,
        properties: || {
            json!({
                "id": { "type": "string", "description": "The issue's id (from list_issues)." },
                "summary": { "type": "string", "description": "Replaces the summary; at most 400 characters." },
                "kind": kind_schema(),
                "add_locations": locations_schema("Locations to add."),
                "evidence": evidence_schema(),
                "uncertain": { "type": "boolean", "description": "True when evidence is inconclusive." },
                "remove_locations": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Location IDs from list_issues.",
                },
                "records": records_schema(),
                "withdraw": { "type": "boolean", "description": "Delete the issue. Give only `id` with it." },
            })
        },
        required: &["id"],
        run: findings::update_issue,
    },
    Tool {
        name: "reply_to_issue",
        title: "Reply to an issue",
        description: "Append a nonblank reply to any open issue by ID. The reply is attributed to your client.",
        read_only: false,
        properties: || json!({"id":{"type":"string"}, "body":{"type":"string","minLength":1}}),
        required: &["id", "body"],
        run: findings::reply_to_issue,
    },
];

fn evidence_schema() -> Value {
    json!({ "type": "array", "items": { "type": "string" }, "description": "References to evidence actually consulted." })
}

fn kind_schema() -> Value {
    json!({ "type": "string", "enum": IssueKind::ALL.map(IssueKind::key) })
}

fn locations_schema(description: &str) -> Value {
    json!({
        "type": "array",
        "description": description,
        "minItems": 1,
        "items": {
            "type": "object",
            "properties": {
                "scene": { "type": "string", "description": "The scene id." },
                "entry": {"type":"string"},
                "slot": {"type":"string","enum":["entry","notes","field"]},
                "key": {"type":"string","description":"Required for field. A quote is optional on text fields and required for notes."},
                "quote": { "type": "string", "description": "Exact text from the scene's prose, as read_document shows it." },
                "paragraph": { "type": "integer", "minimum": 1, "description": "The paragraph the quote is in (1-based)." },
                "occurrence": { "type": "integer", "minimum": 1, "description": "Which occurrence of the quote (within `paragraph`, if given), 1-based." },
                "note": { "type": "string", "description": "What this passage contributes to the problem, not a fix." },
            },
            "oneOf": [
                {"required":["scene","quote"], "not":{"required":["entry"]}},
                {"required":["entry","slot"], "not":{"required":["scene"]}}
            ],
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
