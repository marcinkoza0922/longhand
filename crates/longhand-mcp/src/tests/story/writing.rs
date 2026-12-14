//! The story upserts: events, facts and threads, with their proposals for
//! the writer's records.

use serde_json::json;

use super::{file, proposal_id, story_harness};

#[test]
fn upserts_events() {
    let mut h = story_harness();
    let created = h.ok(
        "upsert_event",
        json!({
            "title": "The Kestrel sails", "time": "1182-01-10", "participants": ["mara-voss"],
            "threads": ["the-inheritance"], "leads_to": ["mara-arrives"], "sources": ["untitled-scene"],
        }),
    );
    assert!(
        created.contains(
            "Created event `the-kestrel-sails` (timeline/events/the-kestrel-sails.toml), with provenance `agent`."
        ),
        "{created}"
    );
    assert!(created.contains("Its time shows as: 10 Thaw 1182 AC."), "{created}");
    assert!(created.contains("Stamped its sources with the current text of `untitled-scene`."), "{created}");
    let text = file(&h, "timeline/events/the-kestrel-sails.toml");
    assert!(text.contains("time = { at = \"1182-01-10\" }") && text.contains("provenance = \"agent\""), "{text}");
    assert!(text.contains("source_hashes = { untitled-scene = \"b3:"), "{text}");
    let duplicate = h.err("upsert_event", json!({ "title": "the kestrel sails" }));
    assert!(duplicate.contains("the-kestrel-sails") && duplicate.contains("Nothing was written"), "{duplicate}");

    // An `agent` event is changed in place; null removes a value.
    let updated = h.ok("upsert_event", json!({
        "id": "mara-arrives", "summary": null, "time": { "from": "1182-01-14", "to": "1182-01-15", "label": "mid-Thaw" },
    }));
    assert!(
        updated.contains("Updated event `mara-arrives`")
            && updated.contains("Its time shows as: mid-Thaw (14 – 15 Thaw 1182 AC)."),
        "{updated}"
    );
    assert!(updated.contains("It is still stale: scene `untitled-scene` changed"), "no sources given: {updated}");
    let text = file(&h, "timeline/events/mara-arrives.toml");
    assert!(!text.contains("summary") && text.contains("provenance = \"agent\""), "{text}");
    let same = h.ok("upsert_event", json!({ "id": "mara-arrives", "location": "dockside" }));
    assert!(same.starts_with("No change: event `mara-arrives` already says that."), "{same}");

    // A time in another calendar shows in both.
    let gregorian = h.ok(
        "upsert_event",
        json!({ "id": "the-kestrel-sails", "time": { "at": "1985-01-01", "calendar": "gregorian" } }),
    );
    assert!(gregorian.contains("[in `gregorian`: 1 January 1985]"), "{gregorian}");

    // The writer's event gets a proposal; the file is untouched.
    let before = file(&h, "timeline/events/mara-is-born.toml");
    let proposed =
        h.ok("upsert_event", json!({ "id": "mara-is-born", "location": "dockside", "note": "Scene 3 says so." }));
    assert!(
        proposed.contains("event `mara-is-born` is the writer's") && proposed.contains("proposal `p-"),
        "{proposed}"
    );
    assert_eq!(file(&h, "timeline/events/mara-is-born.toml"), before);
    let id = proposal_id(&proposed);
    let listed = h.ok("list_proposals", json!({}));
    assert!(
        listed.contains(&format!("- `{id}` by agent:test-client"))
            && listed.contains("event `mara-is-born` (timeline/events/mara-is-born.toml)"),
        "{listed}"
    );
    assert!(h.ok("list_proposals", json!({ "id": id })).contains("location = \"dockside\""));
    assert!(
        h.ok("get_timeline", json!({ "id": "mara-is-born" }))
            .contains(&format!("Open proposal `{id}` by agent:test-client: Scene 3 says so."))
    );
    // Proposing again builds on it, keeping its id.
    let again = h.ok("upsert_event", json!({ "id": "mara-is-born", "summary": "In the cove house." }));
    assert_eq!(proposal_id(&again), id);

    // Refusals say what to do instead, and write nothing.
    let refusals = [
        (json!({ "id": "mara-arrives", "participants": ["nobody"] }), "there's no entity nobody"),
        (json!({ "id": "mara-arrives", "time": "1182-13-01" }), "time"),
        (json!({ "id": "mara-arrives", "time": "soon" }), "A time is"),
        (json!({ "id": "mara-arrives", "time": { "after": { "event": "the-flood" } } }), "no event the-flood"),
        (
            json!({ "id": "mara-arrives", "time": { "after": { "event": "the-run-to-the-teeth", "offset": "1d" } } }),
            "has no time",
        ),
        (json!({ "id": "mara-arrives", "leads_to": ["mara-arrives"] }), "itself"),
        (json!({ "id": "mara-arrives", "depicted_in": ["chapter-9"] }), "list_structure"),
        (json!({ "id": "mara-arrives", "title": null }), "can't be blank"),
        (json!({ "summary": "No title." }), "give its `title`"),
        (json!({ "id": "the-flood", "summary": "x" }), "To create one with that id, give its `title` too"),
        (json!({ "id": "mara-arrives", "sources": ["nowhere"] }), "`sources`: there's no scene `nowhere`"),
    ];
    for (args, needle) in refusals {
        let text = h.err("upsert_event", args.clone());
        assert!(text.contains(needle), "{args}: {text}");
    }
    assert!(
        h.err("upsert_event", json!({ "id": "mara-arrives", "colour": "red" })).contains("has no argument `colour`")
    );
    assert_eq!(file(&h, "timeline/events/mara-is-born.toml"), before);
}

#[test]
fn upserts_facts() {
    let mut h = story_harness();
    let created = h.ok("upsert_fact", json!({
        "statement": "The Guild owns the Lantern.", "truth": false,
        "states": {
            "tobin-hale": [{ "state": "knows", "from": "start" }],
            "mara-voss": [{ "state": "believes false", "at_scene": "the-lantern", "belief": "Tobin owns it.", "source": "tobin-hale" }],
            "@reader": [{ "state": "suspects", "at_event": "supper-at-the-lantern" }],
        },
        "sources": ["the-lantern"],
    }));
    assert!(created.contains("Created fact `the-guild-owns-the-lantern`"), "{created}");
    let text = file(&h, "knowledge/the-guild-owns-the-lantern.toml");
    assert!(text.contains("truth = false"), "{text}");
    assert!(text.contains("changes = [ { state = \"believes_false\", at_scene = \"the-lantern\", belief = \"Tobin owns it.\", source = \"tobin-hale\" } ]"), "{text}");
    let read = h.ok("get_knowledge", json!({ "fact": "the-guild-owns-the-lantern" }));
    assert!(read.contains("**Not true** (`truth = false`)"), "{read}");

    // States merge by character: given ones are replaced, null removes one.
    h.ok("upsert_fact", json!({
        "id": "the-guild-owns-the-lantern",
        "states": { "@reader": null, "mara-voss": [{ "state": "unaware", "from": "start" }, { "state": "knows", "at_scene": "the-letter" }] },
    }));
    let text = file(&h, "knowledge/the-guild-owns-the-lantern.toml");
    assert!(!text.contains("@reader") && text.contains("who = \"tobin-hale\""), "{text}");
    assert!(text.contains("changes = [\n  { state = \"unaware\", from = \"start\" },\n  { state = \"knows\", at_scene = \"the-letter\" },\n]"), "{text}");

    let proposed = h.ok("upsert_fact", json!({
        "id": "admiral-is-maras-father", "states": { "tobin-hale": [{ "state": "knows", "at_scene": "the-letter" }] },
    }));
    assert!(proposed.contains("fact `admiral-is-maras-father` is the writer's"), "{proposed}");
    assert!(
        h.ok("list_proposals", json!({}))
            .contains("fact `admiral-is-maras-father` (knowledge/admiral-is-maras-father.toml)")
    );

    let refusals = [
        (
            json!({ "id": "tobin-owes-the-guild", "states": { "tobin-hale": [{ "state": "guesses", "from": "start" }] } }),
            "unaware, suspects, knows, believes_false, forgot",
        ),
        (json!({ "id": "tobin-owes-the-guild", "states": { "tobin-hale": [{ "state": "knows" }] } }), "one of from"),
        (
            json!({ "id": "tobin-owes-the-guild", "states": { "tobin-hale": [{ "state": "knows", "from": "start", "at_scene": "the-lantern" }] } }),
            "only one of",
        ),
        (json!({ "id": "tobin-owes-the-guild", "states": { "the-harbourmaster": [] } }), "@reader"),
        (
            json!({ "id": "tobin-owes-the-guild", "states": { "tobin-hale": [{ "state": "knows", "at_event": "the-flood" }] } }),
            "no event the-flood",
        ),
        (json!({ "id": "tobin-owes-the-guild", "truth": "maybe" }), "true or false"),
        (json!({ "truth": true }), "give its `statement`"),
    ];
    for (args, needle) in refusals {
        let text = h.err("upsert_fact", args.clone());
        assert!(text.contains(needle), "{args}: {text}");
    }
}

#[test]
fn upserts_threads() {
    let mut h = story_harness();
    let created = h.ok(
        "upsert_thread",
        json!({ "title": "Mara's Arc", "kind": "Arc", "events": ["mara-arrives", "mara-reads-the-letter"] }),
    );
    assert!(
        created.contains("Created thread `mara-s-arc`") || created.contains("Created thread `maras-arc`"),
        "{created}"
    );
    let id = created.split('`').nth(1).unwrap().to_owned();
    let text = file(&h, &format!("threads/{id}.toml"));
    assert!(text.contains("kind = \"arc\"") && text.contains("color = \"thread-3\""), "the first free color: {text}");
    let threads = h.ok("get_threads", json!({ "id": id }));
    assert!(threads.contains("1. **14 Thaw 1182 AC, 18:00**: event `mara-arrives`"), "{threads}");

    let updated = h.ok(
        "upsert_thread",
        json!({ "id": "smuggling-ring", "events": ["tobin-borrows", "the-run-to-the-teeth"], "summary": null }),
    );
    assert!(updated.contains("Updated thread `smuggling-ring`"), "{updated}");
    assert!(!file(&h, "threads/smuggling-ring.toml").contains("summary"));
    let proposed = h.ok("upsert_thread", json!({ "id": "the-inheritance", "kind": "subplot" }));
    assert!(proposed.contains("proposal `p-"), "{proposed}");

    assert!(
        h.err("upsert_thread", json!({ "id": "smuggling-ring", "kind": "romance" })).contains("main, subplot and arc")
    );
    assert!(h.err("upsert_thread", json!({ "id": "smuggling-ring", "color": "red" })).contains("thread-1"));
    assert!(
        h.err("upsert_thread", json!({ "id": "smuggling-ring", "events": ["the-flood"] }))
            .contains("no event the-flood")
    );
}
