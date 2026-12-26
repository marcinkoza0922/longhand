//! Staleness: records whose source scenes changed, list_stale, updating
//! them, and how story writes are committed.

use std::fs;

use serde_json::json;

use super::{file, proposal_id, revise_scene, story_harness};
use crate::tests::{git_log, head_file};

#[test]
fn the_staleness_loop() {
    let mut h = story_harness();
    let stale = h.ok("list_stale", json!({}));
    assert!(stale.starts_with("# Stale records\n\n2 records are stale, based on 2 scenes"), "{stale}");
    let (first, second) = (
        stale.find("## Scene `untitled-scene` (Arrival): changed").unwrap(),
        stale.find("## Scene `the-lantern`").unwrap(),
    );
    assert!(first < second, "in reading order: {stale}");
    assert!(
        stale.contains("- event `mara-arrives`, \"Mara arrives in Port Calder\" (provenance `agent`): upsert_event"),
        "{stale}"
    );
    assert!(stale.contains("- fact `tobin-owes-the-guild`, \"Tobin owes the Tide Guild more than he can pay.\" (provenance `agent`): upsert_fact"), "{stale}");

    // Still right: only the sources change.
    let marked = h.ok("upsert_event", json!({ "id": "mara-arrives", "sources": ["untitled-scene"] }));
    assert!(
        marked.starts_with(
            "Updated the sources of event `mara-arrives` (codex/events/mara-arrives.md); nothing else changed."
        ),
        "{marked}"
    );
    assert!(!marked.contains("still stale"), "{marked}");
    let fixed = h.ok("upsert_fact", json!({
        "id": "tobin-owes-the-guild", "states": { "@reader": [{ "state": "knows", "at_scene": "the-lantern" }] }, "sources": ["the-lantern"],
    }));
    assert!(fixed.starts_with("Updated fact `tobin-owes-the-guild`"), "{fixed}");
    assert_eq!(
        h.ok("list_stale", json!({})),
        "No stale records: every record is up to date with the scenes it was based on.\n"
    );
    assert!(h.ok("project_info", json!({})).contains("- Stale records: 0 (0 yours"));

    // The writer's record takes new sources directly, keeping its provenance.
    let human = h.ok("upsert_event", json!({ "id": "the-audience-held", "sources": ["the-audience"] }));
    assert!(human.starts_with("Updated the sources of event `the-audience-held`"), "{human}");
    let text = file(&h, "codex/events/the-audience-held.md");
    assert!(
        text.contains("provenance: confirmed") && text.contains("source_hashes:") && text.contains("the-audience: b3:"),
        "{text}"
    );
    assert!(!h.ok("list_suggestions", json!({"mine":true})).contains("record:"));

    // The writer revises a scene: the records based on it go stale.
    revise_scene(&h, "the-audience", "The Admiral did not look up.");
    let stale = h.ok("list_stale", json!({}));
    assert!(stale.contains("## Scene `the-audience` (The Audience): changed\n\n- event `the-audience-held`, \"The Admiral receives Mara\" (provenance `confirmed`): upsert_event"), "{stale}");
    assert!(h.ok("get_timeline", json!({})).contains("**stale**: scene `the-audience` changed"));
    // A proposal for it, then taking the change back with the new sources:
    // the proposal is withdrawn and the sources written.
    let proposed = h.ok(
        "upsert_event",
        json!({ "id": "the-audience-held", "title": "The Admiral snubs Mara", "sources": ["the-audience"] }),
    );
    let id = proposal_id(&proposed);
    assert!(proposed.contains("Stamped the suggestion's sources"), "{proposed}");
    let back = h.ok(
        "upsert_event",
        json!({ "id": "the-audience-held", "title": "The Admiral receives Mara", "sources": ["the-audience"] }),
    );
    assert!(back.starts_with("Updated the sources of event `the-audience-held`"), "{back}");
    assert!(back.contains(&format!("Your open suggestion `{id}` for it was withdrawn")), "{back}");
    assert_eq!(h.server.project.record_suggestion(&id).unwrap().status, longhand_core::record_suggestion::Decision::Rejected);
    assert!(h.ok("list_stale", json!({})).starts_with("No stale records"));

    // A deleted scene: dropped from the sources when named.
    h.ok("upsert_fact", json!({ "id": "tobin-owes-the-guild", "sources": ["untitled-scene"] }));
    fs::remove_file(h.root.join("manuscript/scenes/untitled-scene.html")).unwrap();
    let stale = h.ok("list_stale", json!({}));
    assert!(stale.contains("## Scene `untitled-scene`: deleted"), "{stale}");
    assert!(stale.contains("event `mara-arrives`") && stale.contains("fact `tobin-owes-the-guild`"), "{stale}");
    let dropped = h.ok("upsert_fact", json!({ "id": "tobin-owes-the-guild", "sources": ["untitled-scene"] }));
    assert!(dropped.contains("Dropped `untitled-scene` from its sources (deleted scenes)."), "{dropped}");
    assert!(!file(&h, "codex/facts/tobin-owes-the-guild.toml").contains("untitled-scene"));
    // A scene that's neither a scene nor a source is a mistake.
    assert!(
        h.err("upsert_fact", json!({ "id": "tobin-owes-the-guild", "sources": ["untitled-scene"] }))
            .contains("no scene `untitled-scene`")
    );
}

#[test]
fn entities_take_sources_and_show_staleness() {
    let mut h = story_harness();
    let created =
        h.ok("upsert_entity", json!({ "type": "location", "name": "The Lantern", "sources": ["the-lantern"] }));
    assert!(
        created.contains("Created location `the-lantern`")
            && created.contains("Stamped its sources with the current text of `the-lantern`."),
        "{created}"
    );
    assert!(file(&h, "codex/locations/the-lantern.md").contains("source_hashes:"));

    // Sources alone on the writer's entity are written, not proposed.
    let human = h.ok("upsert_entity", json!({ "type": "character-supporting", "id": "tobin-hale", "sources": ["the-lantern"] }));
    assert!(human.starts_with("Updated the sources of character-supporting `tobin-hale`"), "{human}");
    assert!(!h.ok("list_suggestions", json!({"mine":true})).contains("record:"));

    revise_scene(&h, "the-lantern", "Tobin paid for the stew.");
    let tobin = h.ok("read_entity", json!({ "id": "tobin-hale" }));
    assert!(tobin.contains("Stale: scene `the-lantern` changed since it was written"), "{tobin}");
    let list = h.ok("list_entities", json!({ "type": "character" }));
    assert!(list.contains("`tobin-hale`: Tobin Hale (aliases: Tobin, Hale); provenance `human`; **stale**: scene `the-lantern` changed"), "{list}");
    let stale = h.ok("list_stale", json!({}));
    assert!(
        stale.contains(
            "- entity `tobin-hale`, \"Tobin Hale\" (character-supporting; provenance `human`): upsert_entity with type `character-supporting`"
        ),
        "{stale}"
    );
    let proposed = h.ok(
        "upsert_entity",
        json!({ "type": "character-supporting", "id": "tobin-hale", "fields": { "role": "rival" }, "sources": ["the-lantern"] }),
    );
    assert!(proposed.contains("suggestion `p-") && proposed.contains("Stamped the suggestion's sources"), "{proposed}");
    assert!(!proposed.contains("still stale"), "{proposed}");
}

#[test]
fn story_writes_are_committed() {
    let mut h = story_harness();
    h.ok("begin_task", json!({ "title": "Story records for chapter 1" }));
    h.ok("upsert_event", json!({ "title": "The Kestrel sails", "time": "1182-01-10" }));
    h.ok("upsert_event", json!({ "id": "mara-arrives", "sources": ["untitled-scene"] }));
    let proposed = h.ok("upsert_fact", json!({ "id": "admiral-is-maras-father", "truth": false, "note": "A twist." }));
    let id = proposal_id(&proposed);
    h.ok("upsert_thread", json!({ "id": "smuggling-ring", "kind": "main" }));
    let ended = h.ok("end_task", json!({}));
    assert!(ended.contains("committed 4 changes"), "{ended}");
    let log = git_log(&h.root);
    assert_eq!(log[0].0, "test-client (agent)");
    let message = &log[0].3;
    assert!(
        message.starts_with(&format!(
            "Story records for chapter 1\n\n- Created event the-kestrel-sails\n- Updated the sources of event \
             mara-arrives\n- Proposed a change to fact admiral-is-maras-father ({id})\n- Updated thread smuggling-ring\n"
        )),
        "{message}"
    );
    assert!(head_file(&h.root, "codex/events/the-kestrel-sails.md").is_some());
    assert!(head_file(&h.root, &format!("suggestions/{id}.toml")).is_some());
    assert!(head_file(&h.root, "threads/smuggling-ring.toml").unwrap().contains("kind = \"main\""));
    let mara_arrives = head_file(&h.root, "codex/events/mara-arrives.md").unwrap();
    assert!(mara_arrives.contains("source_hashes:") && mara_arrives.contains("untitled-scene: b3:"));
}
