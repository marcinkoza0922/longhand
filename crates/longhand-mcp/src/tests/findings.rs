//! The findings tools and the `find_problems` prompt.

use longhand_core::issue::{IssueKind, IssueStatus};
use serde_json::{Value, json};

use super::{Harness, git_log, head_file, slug};

fn add(h: &mut Harness) -> String {
    h.ok("add_issue", json!({
        "kind": "contradiction",
        "summary": "Nobody is waiting, yet the harbourmaster has only just gone home.",
        "locations": [
            { "scene": "dockside", "quote": "*nobody* was waiting", "note": "The quay is empty." },
            { "scene": "dockside", "quote": "Mara", "paragraph": 2 },
        ],
        "records": ["entity:mara-voss"],
    }))
}

const ID: &str = "nobody-is-waiting-yet-the-harbourmaster";

#[test]
fn findings_are_added_listed_changed_and_withdrawn() {
    let mut h = Harness::new();
    assert!(h.ok("list_issues", json!({})).contains("no issues yet"));
    h.ok("begin_task", json!({ "title": "Find problems in the story" }));
    let added = add(&mut h);
    assert!(added.contains(ID), "{added}");

    let listed = h.ok("list_issues", json!({ "scene": "dockside", "kind": "contradiction" }));
    assert!(listed.contains("by agent:test-client (you)"), "{listed}");
    assert!(listed.contains("1. `dockside`, paragraph 1: \"*nobody* was waiting\" (The quay is empty.)"), "{listed}");
    assert!(listed.contains("2. `dockside`, paragraph 2: \"Mara\"") && listed.contains("entity:mara-voss"), "{listed}");
    assert!(h.ok("project_info", json!({})).contains("Open issues: 1 (1 yours"));

    let second = h.server.project.finding(&slug(ID)).unwrap().finding().passages[1].id.clone();
    let updated = h.ok("update_issue", json!({
        "id": ID, "kind": "continuity", "remove_locations": [second],
        "add_locations": [{ "scene": "dockside", "quote": "The harbourmaster had gone home" }],
    }));
    assert!(updated.contains("continuity") && updated.contains("2. `dockside`, paragraph 2: \"The harb"), "{updated}");
    h.ok("end_task", json!({}));
    let path = format!("issues/{ID}.toml");
    assert!(head_file(&h.root, &path).unwrap().contains("kind = \"continuity\""));
    assert!(git_log(&h.root)[0].3.starts_with("Find problems in the story\n\n- Found a contradiction: Nobody is"));

    h.ok("begin_task", json!({ "title": "Second thoughts" }));
    h.ok("update_issue", json!({ "id": ID, "withdraw": true }));
    h.ok("end_task", json!({}));
    assert!(head_file(&h.root, &path).is_none());
}

#[test]
fn mistakes_are_explained() {
    let mut h = Harness::new();
    add(&mut h);
    let mut bad = |passage: Value| {
        h.err("add_issue", json!({ "kind": "other", "summary": "S", "locations": [passage] }))
    };
    assert!(bad(json!({ "scene": "dockside", "quote": "Mara" })).contains("occurs"));
    assert!(bad(json!({ "scene": "nowhere", "quote": "Mara" })).contains("no scene `nowhere`"));
    assert!(bad(json!({ "scene": "dockside", "quote": "Mara", "fix": "Cut it" })).contains("unknown key `fix`"));
    assert!(bad(json!("Mara")).contains("list of objects"));
    assert!(h.err("add_issue", json!({ "kind": "typo", "summary": "S", "locations": [] })).contains("plot-hole"));
    assert!(h.err("list_issues", json!({ "status": "closed" })).contains("resolved or all"));
    assert!(h.err("update_issue", json!({ "id": ID, "remove_locations": [0] })).contains("must be strings"));
    assert!(h.err("update_issue", json!({ "id": ID, "withdraw": true, "kind": "other" })).contains("alone"));
    assert!(h.err("update_issue", json!({ "id": "nope", "kind": "other" })).contains("no issue nope"));
}

#[test]
fn what_the_writer_dismissed_stays_dismissed() {
    let mut h = Harness::new();
    add(&mut h);
    h.server.project.set_finding_status(&slug(ID), IssueStatus::Dismissed, Some("She misses him")).unwrap();
    assert!(h.ok("list_issues", json!({})).contains("No issues match (1 in all"));
    assert!(h.ok("list_issues", json!({ "status": "all" })).contains("(reason: \"She misses him\")"));
    let again = h.err("add_issue", json!({
        "kind": "contradiction", "summary": "Again", "locations": [{ "scene": "dockside", "quote": "was waiting" }],
    }));
    assert!(again.contains("dismissed") && again.contains("She misses him"), "{again}");
}

#[test]
fn find_problems_is_offered_as_a_prompt() {
    let mut h = Harness::new();
    let listed = h.request("prompts/list", json!({}));
    let prompt = &listed["result"]["prompts"][0];
    assert_eq!(prompt["name"], "find_problems");
    assert_eq!(prompt["arguments"].as_array().unwrap().len(), 2);

    let text = |v: &Value| v["result"]["messages"][0]["content"]["text"].as_str().unwrap().to_owned();
    let all = text(&h.request("prompts/get", json!({ "name": "find_problems" })));
    assert!(all.contains("`status: \"all\"` first") && all.contains("every scene in reading order"), "{all}");
    for kind in IssueKind::ALL {
        assert!(all.contains(&format!("- `{kind}`:")), "{kind}");
    }

    let arguments = json!({ "scope": "dockside", "kinds": "plot-hole, loose-end" });
    let some = text(&h.request("prompts/get", json!({ "name": "find_problems", "arguments": arguments })));
    assert!(some.contains("`dockside`") && !some.contains("- `continuity`:"), "{some}");
    let chapter = text(&h.request("prompts/get", json!({ "name": "find_problems", "arguments": { "scope": "chapter-1" } })));
    assert!(chapter.contains("in this order: `untitled-scene`, `dockside`"), "{chapter}");

    let code = |v: Value| v["error"]["code"].as_i64();
    for params in [
        json!({}),
        json!({ "name": "fix_problems" }),
        json!({ "name": "find_problems", "arguments": { "scope": "nowhere" } }),
        json!({ "name": "find_problems", "arguments": { "kinds": "typos" } }),
    ] {
        assert_eq!(code(h.request("prompts/get", params)), Some(-32602));
    }
}
