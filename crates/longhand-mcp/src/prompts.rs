//! The prompts: instructions a client offers the writer as a command
//! (Claude Code: `/mcp__longhand__find_problems`), for the agent to follow.

use longhand_core::finding::FindingKind;
use longhand_core::{Project, Slug};
use serde_json::{Value, json};

use crate::findings::kind_arg;
use crate::rpc::RpcError;

const FIND_PROBLEMS: &str = "find_problems";
const EDITORIAL: &str = "editorial_review";
const REVIEW_ABOUT: &str = "Review selected editorial checks over an explicit scope and record evidence in Findings.";
const FIND_PROBLEMS_ABOUT: &str =
    "Read the novel and list plot holes, loose ends, contradictions and other problems as findings, without fixing them.";

/// `prompts/list`.
pub fn definitions() -> Value {
    let kinds = FindingKind::ALL.map(FindingKind::key).join(", ");
    json!({ "prompts": [{
        "name": FIND_PROBLEMS,
        "title": "Find problems in the story",
        "description": FIND_PROBLEMS_ABOUT,
        "arguments": [
            {
                "name": "scope",
                "description": "What to read: all (the default), or ids of chapters, parts (any section in list_structure) or scenes, separated by commas.",
                "required": false,
            },
            {
                "name": "kinds",
                "description": format!("Kinds of problem to look for, separated by commas: {kinds}. Default all."),
                "required": false,
            },
        ],
    }, {
        "name": EDITORIAL,
        "title": "Editorial review",
        "description": REVIEW_ABOUT,
        "arguments": [
            { "name": "checks", "description": "Comma-separated enabled IDs from list_editorial_checks.", "required": true },
            { "name": "scope", "description": "Scene, section or manuscript IDs, separated by commas, or all. Use scene:id or section:id for ambiguous IDs.", "required": true },
        ]
    }] })
}

/// `prompts/get`.
pub fn get(project: &Project, params: &Value) -> Result<Value, RpcError> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::invalid_params("prompts/get needs a prompt `name`"))?;
    if name != FIND_PROBLEMS && name != EDITORIAL {
        return Err(RpcError::invalid_params(format!("unknown prompt: {name}")));
    }
    let argument = |key: &str| match params.get("arguments").and_then(|a| a.get(key)) {
        None | Some(Value::Null) => Ok(""),
        Some(Value::String(text)) => Ok(text.trim()),
        Some(other) => Err(RpcError::invalid_params(format!("`{key}` must be a string, not {other}"))),
    };
    if name == EDITORIAL {
        let brief = project.editorial_brief(argument("checks")?, argument("scope")?)
            .map_err(|e| RpcError::invalid_params(e.to_string()))?;
        let text = format!("{}\nBefore reviewing, read project_info, get_style_sheet and each selected read_editorial_check. \
            Consult list_findings with status all, including the writer’s dismissal reasons. Read only these scenes \
            for review with read_scene, using the Codex, timeline and surrounding passages for context. \
            Use one begin_task and end_task. Pass each check ID as check to add_finding, evidence as references \
            actually consulted and uncertain when appropriate. Extend your own open finding via update_finding. \
            Never rewrite the prose, propose fixes, dismiss, resolve or reopen. Report by check, including omissions.", brief.text);
        return Ok(json!({
            "description": REVIEW_ABOUT,
            "messages": [{ "role": "user", "content": { "type": "text", "text": text } }]
        }));
    }
    let scenes = scope(project, argument("scope")?).map_err(RpcError::invalid_params)?;
    let kinds = kinds(argument("kinds")?).map_err(RpcError::invalid_params)?;
    Ok(json!({
        "description": FIND_PROBLEMS_ABOUT,
        "messages": [{
            "role": "user",
            "content": { "type": "text", "text": find_problems(project, scenes.as_deref(), &kinds) },
        }],
    }))
}

/// The words of an argument: separated by commas or spaces.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split([',', ' ', '\n', '\t']).filter(|w| !w.is_empty())
}

/// The scenes to read, in reading order; `None` for the whole novel.
fn scope(project: &Project, text: &str) -> Result<Option<Vec<Slug>>, String> {
    if text.is_empty() || text.eq_ignore_ascii_case("all") {
        return Ok(None);
    }
    project.review_scope(text).map(Some).map_err(|error| error.to_string())
}

fn kinds(text: &str) -> Result<Vec<FindingKind>, String> {
    if text.is_empty() || text.eq_ignore_ascii_case("all") {
        return Ok(FindingKind::ALL.to_vec());
    }
    words(text).map(kind_arg).collect()
}

fn find_problems(project: &Project, scenes: Option<&[Slug]>, kinds: &[FindingKind]) -> String {
    let title = project.title();
    let reading = match scenes {
        None => "Read every scene in reading order (`list_structure` gives it, then `read_scene` each with \
                 `numbered`)."
            .to_owned(),
        Some(scenes) => {
            let ids: Vec<String> = scenes.iter().map(|id| format!("`{id}`")).collect();
            format!(
                "Look for problems in these scenes, in this order: {}. `read_scene` each with `numbered`; read \
                 others where you need them to judge one, and quote from them too if they are involved.",
                ids.join(", ")
            )
        }
    };
    let kinds: String = kinds.iter().map(|k| format!("- `{}`: {}\n", k.key(), k.meaning())).collect();
    format!(
        "Find problems in the story of \"{title}\", and record each as a finding for the writer. Describe the \
problems; never suggest how to fix them.

Kinds to look for:

{kinds}
How to work:

1. Call `list_findings` with `status: \"all\"` first. Don't raise again what is listed, and above all not what \
the writer dismissed; read their reasons, which tell you what they consider intended.
2. Call `begin_task` with a short title such as \"Find problems in the story\".
3. {reading} Keep `get_timeline`, `get_knowledge`, `get_threads`, and `audit_travel` beside them: when things happen, who knows \
what and from when, which threads are still open, whether any character travels between locations faster than the travel-time floor allows (verify with `estimate_travel` when needed), and any time-spanned Codex `changes` (such as married names, \
changing titles, climates, borders, polities, roles, or item ownership; `read_entity` with `at_scene` shows resolved values). The manuscript is right where a record disagrees only \
because it is stale.
4. For each problem, call `add_finding` with its kind, a summary of what is wrong (at most 400 characters) and \
an exact quote from every passage involved, with a note on what each contributes. Name the records involved. \
One finding per problem: extend yours with `update_finding` when you meet another passage of it, and withdraw \
it if a later scene settles it.
5. Call `end_task`.

Rules:

- Never propose a solution, a rewrite or an alternative, in a summary, a note or your report. Don't add \
suggestions or comments while doing this.
- Only raise what the text shows. A question the story means to leave open isn't a loose end; if you can't \
tell, say in the summary what is left open rather than that it is wrong.
- Matters of style, taste or pacing aren't findings.

End with a short report: how many findings you added of each kind, and a line on each.
"
    )
}
