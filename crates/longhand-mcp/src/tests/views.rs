//! Drive proposals through MCP, then act as the writer through the project API.

use super::*;

fn submit(h: &mut Harness, tool: &str, args: Value) -> String {
    serde_json::from_str::<Value>(&h.ok(tool, args)).unwrap()["pending"][0].as_str().unwrap().into()
}

const VIEW: &str =
    "version=1\nid='agency'\nname='Agency'\nsource='scenes'\n[chart]\ntype='distribution'\nx='custom.agency'";

#[test]
fn preview_and_task_are_read_only_until_review() {
    let mut h = Harness::new();
    let path = h.server.project.scene_path(&slug("dockside"));
    let before = fs::read(&path).unwrap();
    h.ok("begin_task", json!({"title":"Chart agency"}));
    assert!(h.err("preview_view", json!({"definition":VIEW})).contains("custom.agency"));
    let err = h.err(
        "propose_field",
        json!({"field":{"key":"agency","target":"scene","name":"Agency",
        "kind":"enum","options":["Active","Reactive"]},"reason":"Track choices"}),
    );
    assert!(err.contains("removed"), "{err}");
    let view = submit(
        &mut h,
        "propose_view",
        json!({"definition":"version=1\nid='pace'\nname='Pace'\nsource='scenes'\n[chart]\ntype='line'\nx='start_words'\ny='words'","reason":"Track pace"}),
    );
    assert!(!view.is_empty());
    h.ok("end_task", json!({}));
    assert_eq!(before, fs::read(&path).unwrap());
}

#[test]
fn changed_evidence_or_a_filled_blank_blocks_acceptance() {
    let mut h = Harness::new();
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
