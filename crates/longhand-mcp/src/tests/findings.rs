//! The findings tools and the `find_problems` prompt.

use longhand_core::finding::{FindingKind, FindingStatus};
use serde_json::{Value, json};

use super::{Harness, git_log, head_file, slug};

fn add(h: &mut Harness) -> String {
    h.ok("add_finding", json!({
        "kind": "contradiction",
        "summary": "Nobody is waiting, yet the harbourmaster has only just gone home.",
        "passages": [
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
    assert!(h.ok("list_findings", json!({})).contains("no findings yet"));
    h.ok("begin_task", json!({ "title": "Find problems in the story" }));
    let added = add(&mut h);
    assert!(added.contains(ID), "{added}");

    let listed = h.ok("list_findings", json!({ "scene": "dockside", "kind": "contradiction" }));
    assert!(listed.contains("by agent:test-client (you)"), "{listed}");
    assert!(listed.contains("1. `dockside`, paragraph 1: \"*nobody* was waiting\" (The quay is empty.)"), "{listed}");
    assert!(listed.contains("2. `dockside`, paragraph 2: \"Mara\"") && listed.contains("entity:mara-voss"), "{listed}");
    assert!(h.ok("project_info", json!({})).contains("Open findings: 1 (1 yours"));

    let updated = h.ok("update_finding", json!({
        "id": ID, "kind": "continuity", "remove_passages": [2],
        "add_passages": [{ "scene": "dockside", "quote": "The harbourmaster had gone home" }],
    }));
    assert!(updated.contains("continuity") && updated.contains("2. `dockside`, paragraph 2: \"The harb"), "{updated}");
    h.ok("end_task", json!({}));
    let path = format!("findings/{ID}.toml");
    assert!(head_file(&h.root, &path).unwrap().contains("kind = \"continuity\""));
    assert!(git_log(&h.root)[0].3.starts_with("Find problems in the story\n\n- Found a contradiction: Nobody is"));

    h.ok("begin_task", json!({ "title": "Second thoughts" }));
    h.ok("update_finding", json!({ "id": ID, "withdraw": true }));
    h.ok("end_task", json!({}));
    assert!(head_file(&h.root, &path).is_none());
}

#[test]
fn mistakes_are_explained() {
    let mut h = Harness::new();
    add(&mut h);
    let mut bad = |passage: Value| {
        h.err("add_finding", json!({ "kind": "other", "summary": "S", "passages": [passage] }))
    };
    assert!(bad(json!({ "scene": "dockside", "quote": "Mara" })).contains("occurs"));
    assert!(bad(json!({ "scene": "nowhere", "quote": "Mara" })).contains("no scene `nowhere`"));
    assert!(bad(json!({ "scene": "dockside", "quote": "Mara", "fix": "Cut it" })).contains("unknown key `fix`"));
    assert!(bad(json!("Mara")).contains("list of objects"));
    assert!(h.err("add_finding", json!({ "kind": "typo", "summary": "S", "passages": [] })).contains("plot-hole"));
    assert!(h.err("list_findings", json!({ "status": "closed" })).contains("resolved or all"));
    assert!(h.err("update_finding", json!({ "id": ID, "remove_passages": [0] })).contains("numbers from 1"));
    assert!(h.err("update_finding", json!({ "id": ID, "withdraw": true, "kind": "other" })).contains("alone"));
    assert!(h.err("update_finding", json!({ "id": "nope", "kind": "other" })).contains("no finding nope"));
}

#[test]
fn what_the_writer_dismissed_stays_dismissed() {
    let mut h = Harness::new();
    add(&mut h);
    h.server.project.set_finding_status(&slug(ID), FindingStatus::Dismissed, Some("She misses him")).unwrap();
    assert!(h.ok("list_findings", json!({})).contains("No findings match (1 in all"));
    assert!(h.ok("list_findings", json!({ "status": "all" })).contains("(reason: \"She misses him\")"));
    let again = h.err("add_finding", json!({
        "kind": "contradiction", "summary": "Again", "passages": [{ "scene": "dockside", "quote": "was waiting" }],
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
    for kind in FindingKind::ALL {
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

fn checks(h: &mut Harness) {
    use longhand_core::editorial::Check;
    for (id, name) in [("place", "Earth references"), ("voice", "Character voice"), ("old", "Old check")] {
        let check = Check::compose(None, slug(id), name, id != "old", &format!("Check {name}.")).unwrap();
        h.server.project.save_check(None, &check).unwrap();
    }
}

#[test]
fn editorial_review_requires_enabled_checks_and_an_explicit_valid_scope() {
    let mut h = Harness::new();
    checks(&mut h);
    let names = h.ok("list_editorial_checks", json!({}));
    assert!(names.contains("Earth references") && names.contains("voice") && !names.contains("Old check"));
    assert!(h.ok("read_editorial_check", json!({"id": "place"})).contains("Check Earth references."));
    assert!(h.err("read_editorial_check", json!({"id": "old"})).contains("disabled"));
    let get = |h: &mut Harness, args| h.request("prompts/get", json!({ "name":"editorial_review", "arguments":args }));
    for invalid in [
        json!({"checks":"voice"}), json!({"scope":"all"}),
        json!({"checks":"old,voice","scope":"dockside"}), json!({"checks":"missing","scope":"all"}),
        json!({"checks":"voice","scope":"missing,dockside"}), json!({"checks":"voice","scope":"  ,  "}),
    ] {
        assert_eq!(get(&mut h, invalid)["error"]["code"], -32602);
    }
    let response = get(&mut h, json!({"checks":"voice","scope":"scene:dockside"}));
    let text = response["result"]["messages"][0]["content"]["text"].as_str().unwrap();
    assert!(text.contains("Check Character voice.") && text.contains("`dockside`"));
    assert!(text.contains("skipped") && text.contains("uncertain"));
    assert!(!text.contains("Earth references") && !text.contains("untitled-scene"));
}

#[test]
fn checked_overlap_is_per_question_and_the_original_evidence_survives_removal() {
    let mut h = Harness::new();
    checks(&mut h);
    let args = |id: &str, kind: &str| json!({
        "check":id, "kind":kind, "summary":format!("Question {id}"),
        "passages":[{"scene":"dockside","quote":"the quay"}],
        "evidence":["A sailing chart"], "uncertain":true
    });
    h.ok("add_finding", args("place", "other"));
    h.ok("add_finding", args("voice", "other"));
    assert!(h.err("add_finding", args("voice", "continuity")).contains("question-voice"));
    assert!(h.err("update_finding", json!({"id":"question-voice","check":"place"})).contains("question-place"));
    h.server.project.set_finding_status(&slug("question-place"), FindingStatus::Dismissed, Some("Deliberate")).unwrap();
    assert!(h.err("add_finding", args("place", "other")).contains("Deliberate"));
    let listed = h.ok("list_findings", json!({"check":"place","status":"all"}));
    assert!(listed.contains("A sailing chart") && listed.contains("Uncertain") && !listed.contains("question-voice"));
    let new = h.ok("update_finding", json!({"id":"question-voice","uncertain":false,"evidence":["Diary"]}));
    assert!(new.contains("Diary") && !new.contains("Uncertain"));
    let check = h.server.project.enabled_check(&slug("place")).unwrap().clone();
    h.server.project.delete_check(&check).unwrap();
    let listed = h.ok("list_findings", json!({"check":"place","status":"all"}));
    assert!(listed.contains("Earth references") && listed.contains("check changed or removed"));
    assert_ne!(h.server.project.fresh_check_id(slug("place")), slug("place"));
}
