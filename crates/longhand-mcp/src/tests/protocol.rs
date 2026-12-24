//! The JSON-RPC protocol: the handshake, protocol errors, the tool list and
//! argument checks; and finding the project to serve.

use serde_json::{Value, json};

use super::{Harness, sample_project};

#[test]
fn initialize_handshake() {
    let mut h = Harness::new();
    assert_eq!(h.server.agent().name, "test-client");
    let response = h.request("initialize", json!({ "protocolVersion": "2025-06-18", "clientInfo": { "name": "Claude Code" } }));
    let result = &response["result"];
    assert_eq!(result["protocolVersion"], "2025-06-18");
    assert_eq!(result["capabilities"], json!({ "tools": { "listChanged": false }, "prompts": { "listChanged": false } }));
    assert_eq!(result["serverInfo"]["name"], "longhand");
    assert!(result["instructions"].as_str().unwrap().contains("AGENTS.md"));
    assert_eq!(h.server.agent().author(), "agent:claude-code");

    let older = h.request("initialize", json!({ "protocolVersion": "2024-11-05", "clientInfo": { "name": "x" } }));
    assert_eq!(older["result"]["protocolVersion"], "2024-11-05");
    let unknown = h.request("initialize", json!({ "protocolVersion": "2099-01-01", "clientInfo": { "name": "x" } }));
    assert_eq!(unknown["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(h.request("ping", json!(null))["result"], json!({}));
}

#[test]
fn protocol_errors() {
    let mut h = Harness::new();
    let code = |v: &Value| v["error"]["code"].as_i64().unwrap();
    assert_eq!(code(&h.request("resources/list", json!({}))), -32601);
    assert_eq!(code(&h.request("tools/call", json!({ "arguments": {} }))), -32602);
    assert_eq!(code(&h.request("tools/call", json!({ "name": "rewrite_scene" }))), -32602);
    assert_eq!(code(&h.request("tools/call", json!({ "name": "read_scene", "arguments": [] }))), -32602);

    let parse = serde_json::from_str::<Value>(&h.server.handle_line("{not json").unwrap()).unwrap();
    assert_eq!((code(&parse), &parse["id"]), (-32700, &Value::Null));
    let invalid = h.send(json!({ "jsonrpc": "2.0", "id": 9 })).unwrap();
    assert_eq!((code(&invalid), &invalid["id"]), (-32600, &json!(9)));
    // Notifications and responses get no answer; blank lines are skipped.
    assert_eq!(h.send(json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 1 } })), None);
    assert_eq!(h.send(json!({ "jsonrpc": "2.0", "id": 5, "result": {} })), None);
    assert_eq!(h.server.handle_line("   "), None);

    let batch = h.server.handle_line(r#"[{"jsonrpc":"2.0","id":"a","method":"ping"},{"jsonrpc":"2.0","method":"x"}]"#).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&batch).unwrap(), json!([{ "jsonrpc": "2.0", "id": "a", "result": {} }]));
}

#[test]
fn lists_the_tools() {
    let mut h = Harness::new();
    let response = h.request("tools/list", json!({}));
    let tools = response["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "project_info", "get_style_sheet", "list_structure", "read_scene", "list_entity_types", "list_entities", "read_entity",
            "search", "list_mentions", "list_annotations", "get_timeline", "get_knowledge", "get_threads",
            "list_stale", "get_world_travel", "estimate_travel", "audit_travel", "upsert_route", "upsert_unit",
            "upsert_travel_mode", "upsert_coordinate_frame", "upsert_entity", "upsert_entity_type", "upsert_event", "upsert_fact", "upsert_thread",
            "list_editorial_checks", "read_editorial_check", "list_findings", "add_finding", "update_finding",
            "add_annotation", "resolve_annotation", "list_proposals", "begin_task", "end_task",
            "list_datasets", "describe_dataset", "query_dataset",
            "list_views", "preview_view", "propose_field", "propose_field_values", "propose_view",
        ]
    );
    for tool in tools {
        assert!(tool["description"].as_str().unwrap().len() > 80, "{}", tool["name"]);
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object");
        for required in schema["required"].as_array().unwrap() {
            assert!(schema["properties"].get(required.as_str().unwrap()).is_some(), "{}", tool["name"]);
        }
    }
}

#[test]
fn checks_arguments() {
    let mut h = Harness::new();
    assert!(h.err("read_scene", json!({})).contains("needs `scene`"));
    assert!(h.err("read_scene", json!({ "scene": "dockside", "page": 2 })).contains("no argument `page`"));
    assert!(h.err("project_info", json!({ "x": 1 })).contains("takes no arguments"));
    assert!(h.err("read_scene", json!({ "scene": 3 })).contains("must be a string"));
    assert!(h.err("read_scene", json!({ "scene": "Not A Slug" })).contains("invalid id"));
    assert!(h.err("read_scene", json!({ "scene": "dockside", "numbered": "yes" })).contains("true or false"));
}

#[test]
fn finds_the_project_above() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    sample_project(&root);
    let deep = root.join("codex/characters");
    assert_eq!(crate::find_project(&deep), Some(root.clone()));
    assert_eq!(crate::find_project(dir.path()), None);
}

#[test]
fn editorial_guidance_is_read_only_and_current() {
    let mut h = Harness::new();
    assert!(h.ok("get_style_sheet", json!({})).contains("No style sheet"));
    let dir = h.root.join("editorial");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("style.md"), "**One word** for harbourmaster.").unwrap();
    let manifest_path = h.root.join(longhand_core::manifest::MANIFEST_FILE);
    let manifest = std::fs::read_to_string(&manifest_path).unwrap();
    std::fs::write(
        &manifest_path,
        format!("{manifest}\n[manuscript.agent]\ninstructions = \"The narrator misremembers dates.\"\n"),
    )
    .unwrap();
    let response = h.request("initialize", json!({}));
    let instructions = response["result"]["instructions"].as_str().unwrap();
    assert!(instructions.contains("misremembers dates"));
    assert!(!instructions.contains("harbourmaster"));
    assert_eq!(h.ok("get_style_sheet", json!({})), "**One word** for harbourmaster.");
    let matches = h.ok("search", json!({ "query": "harbourmaster", "scope": "editorial" }));
    assert!(matches.contains("editorial `editorial/style.md`"), "{matches}");
    assert!(h.err("get_style_sheet", json!({"path": "AGENTS.md"})).contains("takes no arguments"));
    let updated = std::fs::read_to_string(&manifest_path)
        .unwrap()
        .replace("The narrator misremembers dates.", "Dates are reliable now.");
    std::fs::write(&manifest_path, updated).unwrap();
    assert!(h.ok("project_info", json!({})).contains("Dates are reliable now."));
}
