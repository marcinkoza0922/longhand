//! The write tools: writes refused before anything is written, and
//! entity, type and annotation writes through `longhand_core::agent`.

use serde_json::json;

use super::{Harness, git_log, head_file};

#[test]
fn refuses_bad_writes_before_writing() {
    let mut h = Harness::new();
    let unknown = h.err("upsert_entity", json!({ "type": "ship", "name": "The Gull" }));
    assert!(unknown.contains("no entity type `ship`") && unknown.contains("upsert_entity_type"), "{unknown}");
    assert!(h.err("upsert_entity", json!({ "type": "character" })).contains("give its `name`"));
    assert!(h.err("upsert_entity", json!({ "type": "character", "id": "nobody" })).contains("no entity `nobody`"));
    assert!(h.err("upsert_entity", json!({ "type": "character", "name": "X", "fields": [] })).contains("object"));

    assert!(h.err("add_annotation", json!({ "scene": "dockside", "kind": "edit", "quote": "tide" })).contains("`kind`"));
    assert!(h.err("add_annotation", json!({ "scene": "dockside", "kind": "comment", "body": "Hm" })).contains("`quote` is required"));
    assert!(h.err("add_annotation", json!({ "scene": "dockside", "kind": "comment", "quote": "tide" })).contains("needs a `body`"));
    assert!(h.err("add_annotation", json!({ "scene": "dockside", "kind": "suggestion", "quote": "tide" })).contains("`replacement`"));
    assert!(h.err("add_annotation", json!({ "scene": "dockside", "kind": "link", "quote": "Mara" })).contains("`target`"));
    assert!(h.err("add_annotation", json!({ "scene": "dockside", "kind": "link", "quote": "Mara", "target": "nobody" })).contains("no entity"));
    assert!(h.err("add_annotation", json!({ "scene": "nowhere", "kind": "comment", "quote": "x", "body": "y" })).contains("no scene"));
    assert!(h.err("add_annotation", json!({ "scene": "dockside", "kind": "comment", "quote": "tide", "body": "y", "reply_to": "abcd" })).contains("without `quote`"));

    let top_level = h.err("upsert_entity_type", json!({ "id": "ship", "name": "Ship", "fields": [] }));
    assert!(
        top_level.contains("top-level Codex types are built in")
            && top_level.contains("character")
            && top_level.contains("concept")
            && top_level.contains("race")
            && top_level.contains("creature")
            && top_level.contains("plant"),
        "{top_level}"
    );
    let missing_parent = h.err("upsert_entity_type", json!({ "id": "ship", "parent": "nonexistent", "name": "Ship", "fields": [] }));
    assert!(missing_parent.contains("does not exist"), "{missing_parent}");
    assert!(h.err("upsert_entity_type", json!({ "id": "vehicle-ship", "parent": "vehicle", "fields": [] })).contains("give its `name`"));
    let kind = h.err("upsert_entity_type", json!({ "id": "vehicle-ship", "parent": "vehicle", "name": "Ship", "fields": [{ "key": "tonnage", "kind": "weight" }] }));
    assert!(kind.contains("field 1 isn't valid") && kind.contains("unknown variant"), "{kind}");
    let key = h.err("upsert_entity_type", json!({ "id": "vehicle-ship", "parent": "vehicle", "name": "Ship", "fields": [{ "key": "x", "kind": "text", "colour": "red" }] }));
    assert!(key.contains("unknown key `colour`"), "{key}");
    let bad_builtin = h.err("upsert_entity_type", json!({ "id": "character", "fields": [{ "key": "first_name", "kind": "number" }] }));
    assert!(bad_builtin.contains("built-in field `first_name`") && bad_builtin.contains("hidden_fields"), "{bad_builtin}");

    assert!(h.err("resolve_annotation", json!({ "scene": "dockside", "id": "zzzz" })).contains("no annotation `zzzz`"));
    // There's no tool that writes to a scene at all.
    assert!(h.request("tools/call", json!({ "name": "write_scene", "arguments": {} }))["error"].is_object());
    assert!(h.server.work.paths.is_empty(), "nothing was written");
}

#[test]
fn upserts_entities_and_proposes_changes_to_the_writers() {
    let mut h = Harness::new();
    let created = h.ok("upsert_entity", json!({
        "type": "character", "name": "Captain Reyes",
        "fields": { "aliases": ["Reyes", "the captain"], "role": "ally" },
        "prose": "Commands the *Gull*.",
    }));
    assert!(created.contains("Created character `captain-reyes`"), "{created}");
    let reyes = h.ok("read_entity", json!({ "id": "captain-reyes" }));
    assert!(reyes.contains("Provenance: `agent`") && reyes.contains("\"Reyes\",") && reyes.contains("\"the captain\","), "{reyes}");

    let updated = h.ok("upsert_entity", json!({ "type": "character", "id": "tobin", "fields": { "role": "rival" } }));
    assert!(updated.contains("Updated character `tobin`"), "{updated}");
    let same = h.ok("upsert_entity", json!({ "type": "character", "id": "tobin", "fields": { "role": "rival" } }));
    assert!(same.contains("No change"), "{same}");

    let proposed = h.ok("upsert_entity", json!({
        "type": "character", "id": "mara-voss", "fields": { "role": "antagonist" }, "note": "Scene 9.",
    }));
    assert!(proposed.contains("suggestion `p-"), "{proposed}");
    let mara = h.ok("read_entity", json!({ "id": "mara-voss" }));
    assert!(mara.contains("role = \"protagonist\""), "the writer's record is unchanged: {mara}");

    let refused = h.err("upsert_entity", json!({ "type": "character", "id": "tobin", "fields": { "role": "villain" } }));
    assert!(refused.contains("protagonist") && refused.contains("Nothing was written"), "{refused}");

    let ended = {
        h.ok("begin_task", json!({ "title": "Characters" }));
        h.ok("upsert_entity", json!({ "type": "location", "name": "The Quay" }));
        h.ok("end_task", json!({}))
    };
    assert!(ended.contains("Created location the-quay"), "{ended}");
    assert_eq!(git_log(&h.root)[0].0, "test-client (agent)");
    assert!(head_file(&h.root, "codex/locations/the-quay.md").is_some());
}

#[test]
fn creates_types_and_proposes_type_changes() {
    let mut h = Harness::new();
    let created = h.ok("upsert_entity_type", json!({
        "id": "vehicle-ship", "name": "Ship", "parent": "vehicle",
        "fields": [{ "key": "home_port", "kind": "ref", "to": "location" }, { "key": "rig", "kind": "enum", "options": ["brig", "sloop"] }],
    }));
    assert!(created.contains("Created entity type `vehicle-ship`"), "{created}");
    assert!(h.ok("list_entity_types", json!({})).contains("codex/vehicle-ships/"));
    h.ok("upsert_entity", json!({ "type": "vehicle-ship", "name": "The Gull", "fields": { "home_port": "port-calder", "rig": "sloop" } }));

    let proposed = h.ok("upsert_entity_type", json!({ "id": "character", "fields": [{ "key": "nickname", "kind": "text" }], "note": "Useful." }));
    assert!(proposed.contains("suggestion `p-"), "{proposed}");
    assert!(h.ok("list_suggestions", json!({})).contains("entity type `character`"));

    // Updating a built-in type ignores matching built-in field keys, locks name/plural/parent,
    // and supports hidden_fields.
    let hidden = h.ok("upsert_entity_type", json!({
        "id": "character",
        "name": "Ignored Name",
        "plural": "ignored-plural",
        "hidden_fields": ["appearance"],
        "fields": [{ "key": "first_name", "kind": "text" }, { "key": "nickname", "kind": "text" }],
        "note": "Hide appearance."
    }));
    assert!(hidden.contains("suggestion `p-"), "{hidden}");
    let char_prop = h.server.project.proposals().0.into_iter().find(|p| p.path == "codex/types/character.toml").unwrap();
    assert!(char_prop.proposed.contains("hidden_fields = [\"appearance\"]"), "{}", char_prop.proposed);
    assert!(char_prop.proposed.contains("nickname"), "{}", char_prop.proposed);
    assert!(!char_prop.proposed.contains("Ignored Name"), "{}", char_prop.proposed);
    assert!(!char_prop.proposed.contains("ignored-plural"), "{}", char_prop.proposed);

    // Subtypes support shown_fields to re-show an ancestor-hidden field.
    let shown = h.ok("upsert_entity_type", json!({
        "id": "vehicle-ship-shown",
        "name": "Shown Ship",
        "parent": "vehicle-ship",
        "shown_fields": ["rig"],
        "fields": [],
    }));
    assert!(shown.contains("Created entity type `vehicle-ship-shown`"), "{shown}");
    assert!(h.ok("list_entity_types", json!({})).contains("shown_fields = [\"rig\"]"));
}

#[test]
fn annotates_and_resolves() {
    let mut h = Harness::new();
    h.ok("begin_task", json!({ "title": "Read-through" }));
    let added = h.ok("add_annotation", json!({
        "scene": "dockside", "kind": "comment", "quote": "quay", "body": "Which quay?",
    }));
    assert!(added.contains("Added comment `") && added.contains("paragraph 2"), "{added}");
    let ambiguous = h.err("add_annotation", json!({ "scene": "dockside", "kind": "comment", "quote": "ship", "body": "x" }));
    assert!(ambiguous.contains('1') && ambiguous.contains('3'), "names the paragraphs: {ambiguous}");
    h.ok("add_annotation", json!({ "scene": "dockside", "kind": "comment", "quote": "ship", "paragraph": 3, "body": "Same ship?" }));
    h.ok("add_annotation", json!({ "scene": "dockside", "kind": "link", "quote": "Mara", "paragraph": 3, "target": "mara-voss" }));

    let listed = h.ok("list_annotations", json!({ "scene": "dockside" }));
    assert!(listed.contains("comment by agent:test-client (you), ¶2: \"quay\""), "{listed}");
    let id = listed.lines().find(|l| l.contains("\"quay\"")).unwrap().split('`').nth(1).unwrap().to_owned();
    let human = listed.lines().find(|l| l.contains("Too bleak") || l.contains("by human")).unwrap().split('`').nth(1).unwrap().to_owned();
    assert!(h.err("resolve_annotation", json!({ "scene": "dockside", "id": human })).contains("Nothing was written"));
    assert!(h.ok("resolve_annotation", json!({ "scene": "dockside", "id": id })).contains("Resolved comment"));
    let suggestion = listed.lines().find(|l| l.contains("suggestion")).unwrap().split('`').nth(1).unwrap().to_owned();
    assert!(h.ok("resolve_annotation", json!({ "scene": "dockside", "id": suggestion })).contains("Withdrew suggestion"));

    h.ok("end_task", json!({}));
    let log = git_log(&h.root);
    assert_eq!(log[0].0, "test-client (agent)");
    assert!(log[0].3.starts_with("Read-through\n\n- Added a comment on scene dockside"), "{}", log[0].3);
    assert!(head_file(&h.root, "annotations/dockside.jsonl").unwrap().contains("Which quay?"));
    assert_eq!(head_file(&h.root, "manuscript/scenes/dockside.html").unwrap().matches("nobody").count(), 1, "prose untouched");
}

#[test]
fn upserts_and_resolves_timed_entity_changes() {
    let mut h = Harness::new();
    let created = h.ok("upsert_entity", json!({
        "type": "character",
        "name": "Elena Vance",
        "changes": [
            {
                "field": "last_name",
                "from": { "at": "1182-06-15" },
                "value": "Mercer",
                "note": "Married mid-story"
            }
        ],
    }));
    assert!(created.contains("Created character `elena-vance`"), "{created}");

    let before = h.ok("read_entity", json!({ "id": "elena-vance", "at_date": "1182-01-01" }));
    assert!(before.contains("Display name: Elena Vance"), "{before}");

    let after = h.ok("read_entity", json!({ "id": "elena-vance", "at_date": "1182-09-01" }));
    assert!(after.contains("Display name: **Elena Mercer** (base: Elena Vance)"), "{after}");
    assert!(after.contains("Married mid-story"), "{after}");

    let listed = h.ok("list_entities", json!({ "type": "character", "at_date": "1182-09-01" }));
    assert!(listed.contains("`elena-vance`: Elena Mercer (base: Elena Vance)"), "{listed}");

    // Rejects invalid change field / anchor before writing.
    let bad = h.err("upsert_entity", json!({
        "type": "character",
        "id": "elena-vance",
        "changes": [{ "field": "last_name", "from": { "event": "no-such-event" }, "value": "X" }],
    }));
    assert!(bad.contains("no event no-such-event"), "{bad}");
}

#[test]
fn round_trips_language_lexicon() {
    let mut h = Harness::new();
    let created = h.ok("upsert_entity", json!({
        "type": "language",
        "name": "Aelish",
        "fields": {
            "kind": "language",
            "script": "Runic",
            "lexicon": [
                {
                    "term": "darin",
                    "forms": ["darini"],
                    "kind": "word",
                    "meaning": "hearth-guard"
                },
                "qareth"
            ]
        },
        "prose": "Spoken in the northern reach."
    }));
    assert!(created.contains("Created language `aelish`"), "{created}");

    let read = h.ok("read_entity", json!({ "id": "aelish" }));
    assert!(read.contains("term = \"darin\""), "{read}");
    assert!(read.contains("\"darini\""), "{read}");
    assert!(read.contains("meaning = \"hearth-guard\""), "{read}");
    assert!(read.contains("term = \"qareth\""), "{read}");
    assert!(read.contains("`lexicon` (lexicon:"), "{read}");

    let bad = h.err("upsert_entity", json!({
        "type": "language",
        "id": "aelish",
        "fields": { "lexicon": "not-a-list" }
    }));
    assert!(bad.contains("lexicon must be a list of entries"), "{bad}");
}
