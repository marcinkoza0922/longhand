//! Drive proposals through MCP, then act as the writer through the project API.

use super::*;

fn submit(h: &mut Harness, tool: &str, args: Value) -> String {
    serde_json::from_str::<Value>(&h.ok(tool, args)).unwrap()["pending"][0].as_str().unwrap().into()
}

const VIEW: &str =
    "version=1\nid='agency'\nname='Agency'\nsource='scenes'\n[chart]\ntype='distribution'\nx='custom.agency'";

fn batch(h: &mut Harness) -> (String, String) {
    let field = submit(
        h,
        "propose_field",
        json!({"field":{"key":"agency","target":"scene","name":"Agency",
        "kind":"enum","options":["Active","Reactive"]},"reason":"Track choices"}),
    );
    let answer = submit(
        h,
        "propose_field_values",
        json!({"pending":[field],"values":[{
            "item":"dockside","target":"scene","key":"agency","value":"Active","reason":"Arrives alone",
            "reading":"subjective","passages":[{"scene":"dockside","quote":"stood on the quay"}]
        }]}),
    );
    (field, answer)
}

#[test]
fn preview_and_task_are_read_only_until_review() {
    let mut h = Harness::new();
    let path = h.server.project.scene_path(&slug("dockside"));
    let before = fs::read(&path).unwrap();
    h.ok("begin_task", json!({"title":"Chart agency"}));
    let (field, answer) = batch(&mut h);
    let args = json!({"definition":VIEW,"pending":[field,answer]});
    assert!(h.err("preview_view", json!({"definition":VIEW})).contains("custom.agency"));
    let response = h.request("tools/call", json!({"name":"preview_view","arguments":args}));
    let blocks = &response["result"]["content"];
    let summary: Value = serde_json::from_str(blocks[0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(summary["marks"], 2);
    assert_eq!(summary["pending"][1], answer);
    assert_eq!(blocks[1]["mimeType"], "image/png");
    assert!(!h.root.join("views/agency.toml").exists());
    let view =
        submit(&mut h, "propose_view", json!({"definition":VIEW,"pending":[field,answer],"reason":"Track changes"}));
    h.ok("end_task", json!({}));
    assert_eq!(before, fs::read(&path).unwrap());
    let p = &mut h.server.project;
    assert!(p.accept_proposal(&answer).is_err());
    assert!(p.accept_proposal(&view).is_err());
    let selection = [&view, &answer, &field].map(|id| p.proposal(id).unwrap());
    p.accept_planning(&selection).unwrap();
    let p = Project::open(&h.root).unwrap();
    let id = slug("dockside");
    assert_eq!(p.scene(&id).unwrap().prose(), PROSE);
    assert_eq!(p.scene(&id).unwrap().meta().custom["agency"], "Active");
    let saved = p.assessment("scene", &id, "agency").unwrap();
    assert_eq!(saved.task.as_deref(), Some("Chart agency"));
    assert!(saved.explanation().contains("stood on the quay"));
    assert!(h.ok("list_views", json!({})).contains("custom.agency"));
}

#[test]
fn changed_evidence_or_a_filled_blank_blocks_acceptance() {
    let mut h = Harness::new();
    let (field, answer) = batch(&mut h);
    let p = &mut h.server.project;
    let id = slug("dockside");
    p.accept_proposal(&field).unwrap();
    p.set_scene_field(&id, "agency", Some(json!("Reactive"))).unwrap();
    assert!(p.accept_proposal(&answer).is_err());
    assert_eq!(p.scene(&id).unwrap().meta().custom["agency"], "Reactive");
    p.set_scene_field(&id, "agency", None).unwrap();
    p.save_scene_prose(&id, "Gone.").unwrap();
    assert!(p.accept_proposal(&answer).is_err());
    assert!(p.proposal(&answer).is_ok());
    p.reject_proposal(&answer).unwrap();
    assert_eq!(p.scene(&id).unwrap().prose(), "Gone.");
    assert!(p.scene(&id).unwrap().meta().custom.is_empty());
    assert!(h.err("preview_view", json!({"definition":VIEW,"pending":["../secret"]})).contains("invalid"));
}

#[test]
fn headless_layered_preview_of_existing_data_needs_no_proposals() {
    let mut h = Harness::new();
    let catalogue: Value = serde_json::from_str(&h.ok("list_views", json!({}))).unwrap();
    let definition = &catalogue["layered"];
    let r = h.ok("preview_view", json!({"definition":definition}));
    assert!(r.contains("dockside"));
    let proposal = submit(&mut h, "propose_view", json!({"definition":definition,"reason":"Track the cast"}));
    assert!(!h.root.join("views/cast.toml").exists());
    h.server.project.accept_proposal(&proposal).unwrap();
    assert!(h.root.join("views/cast.toml").exists());
}
