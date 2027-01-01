//! The prompts: instructions a client offers the writer as a command
//! (Claude Code: `/mcp__longhand__find_problems`), for the agent to follow.

use longhand_core::issue::IssueKind;
use longhand_core::{Project, Slug};
use serde_json::{Value, json};

use crate::findings::kind_arg;
use crate::rpc::RpcError;

const FIND_PROBLEMS: &str = "find_problems";
const FIND_PROBLEMS_ABOUT: &str =
    "Read the novel and list plot holes, loose ends, contradictions and other problems as issues, without fixing them.";

/// `prompts/list`.
pub fn definitions() -> Value {
    let kinds = IssueKind::ALL.map(IssueKind::key).join(", ");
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
    }] })
}

/// `prompts/get`.
pub fn get(project: &Project, params: &Value) -> Result<Value, RpcError> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| RpcError::invalid_params("prompts/get needs a prompt `name`"))?;
    if name != FIND_PROBLEMS {
        return Err(RpcError::invalid_params(format!("unknown prompt: {name}")));
    }
    let argument = |key: &str| match params.get("arguments").and_then(|a| a.get(key)) {
        None | Some(Value::Null) => Ok(""),
        Some(Value::String(text)) => Ok(text.trim()),
        Some(other) => Err(RpcError::invalid_params(format!("`{key}` must be a string, not {other}"))),
    };
    let documents = scope(project, argument("scope")?).map_err(RpcError::invalid_params)?;
    let kinds = kinds(argument("kinds")?).map_err(RpcError::invalid_params)?;
    Ok(json!({
        "description": FIND_PROBLEMS_ABOUT,
        "messages": [{
            "role": "user",
            "content": { "type": "text", "text": find_problems(project, documents.as_deref(), &kinds) },
        }],
    }))
}

/// The words of an argument: separated by commas or spaces.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split([',', ' ', '\n', '\t']).filter(|w| !w.is_empty())
}

/// Documents in reading order, or `None` for the whole novel.
fn scope(project: &Project, text: &str) -> Result<Option<Vec<Slug>>, String> {
    if text.is_empty() || text.eq_ignore_ascii_case("all") {
        return Ok(None);
    }
    let mut selected = std::collections::BTreeSet::new();
    for raw in words(text) {
        let (explicit, id_text) = match raw.split_once(':') {
            Some(("scene", id)) => (Some("scene"), id),
            Some(("section", id)) => (Some("section"), id),
            Some((other, _)) => {
                return Err(format!("unknown scope prefix `{other}`; use `scene:` or `section:`"));
            }
            None => (None, raw),
        };
        let id = Slug::new(id_text).map_err(|e| format!("invalid id `{id_text}`: {e}"))?;
        let is_document = explicit != Some("section") && project.document(&id).is_some();
        let is_section = explicit != Some("scene")
            && project
                .structure
                .section(&id)
                .is_some_and(|s| !s.is_file(project.levels()));
        if explicit.is_none() && is_document && is_section {
            return Err(format!("`{id}` matches both a scene and a section; use `scene:{id}` or `section:{id}`"));
        }
        if is_document {
            selected.insert(id);
        } else if is_section {
            selected.extend(project.structure.documents_in(&id).cloned());
        } else {
            return Err(format!("no scene or section `{id}`"));
        }
    }
    let mut ordered: Vec<Slug> = project.structure.documents().filter(|id| selected.contains(*id)).cloned().collect();
    for id in selected {
        if !ordered.contains(&id) {
            ordered.push(id);
        }
    }
    Ok(Some(ordered))
}

fn kinds(text: &str) -> Result<Vec<IssueKind>, String> {
    if text.is_empty() || text.eq_ignore_ascii_case("all") {
        return Ok(IssueKind::ALL.to_vec());
    }
    words(text).map(kind_arg).collect()
}

fn find_problems(project: &Project, documents: Option<&[Slug]>, kinds: &[IssueKind]) -> String {
    let title = project.title();
    let reading = match documents {
        None => "Read every scene in reading order (`list_structure` gives it, then `read_document` each with \
                 `numbered`)."
            .to_owned(),
        Some(documents) => {
            let ids: Vec<String> = documents.iter().map(|id| format!("`{id}`")).collect();
            format!(
                "Look for problems in these scenes, in this order: {}. `read_document` each with `numbered`; read \
                 others where you need them to judge one, and quote from them too if they are involved.",
                ids.join(", ")
            )
        }
    };
    let kinds: String = kinds.iter().map(|k| format!("- `{}`: {}\n", k.key(), k.meaning())).collect();
    format!(
        "Find problems in the story of \"{title}\", and record each as an issue for the writer. Describe the \
problems; never suggest how to fix them.

Kinds to look for:

{kinds}
How to work:

1. Call `list_issues` with `status: \"all\"` first. Don't raise again what is listed, and above all not what \
the writer dismissed; read their reasons, which tell you what they consider intended.
2. Call `begin_task` with a short title such as \"Find problems in the story\".
3. {reading} Keep `get_timeline`, `get_knowledge`, `get_threads`, and `audit_travel` beside them: when things happen, who knows \
what and from when, which threads are still open, whether any character travels between locations faster than the travel-time floor allows (verify with `estimate_travel` when needed), and any time-spanned Codex `changes` (such as married names, \
changing titles, climates, borders, polities, roles, or item ownership; `read_entry` with `at_scene` shows resolved values). The manuscript is right where a record disagrees only \
because it is stale.
4. For each problem, call `add_issue` with its kind, a summary of what is wrong (at most 400 characters) and \
a locations array. Give scene and exact quote for every passage, or entry and slot for Codex evidence. Include key for a field. Explain what each contributes in note. Name the records involved. \
One issue per problem: extend yours with `update_issue` when you meet another passage of it, and withdraw \
it if a later scene settles it.
5. Call `end_task`.

Rules:

- Stay within the requested scope and kinds regardless of stage. Never propose a solution, a rewrite or an alternative, in a summary, a note or your report. Don't add \
suggestions or comments while doing this.
- Only raise what the text shows. A question the story means to leave open isn't a loose end; if you can't \
tell, say in the summary what is left open rather than that it is wrong.
- Matters of style, taste or pacing aren't issues.

End with a short report: how many issues you added of each kind, and a line on each.
"
    )
}
