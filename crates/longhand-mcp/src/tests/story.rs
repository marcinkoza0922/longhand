//! The story tools on the sample project of `crates/xtask/sample`: a
//! calendar of its own, events, facts and threads of every provenance, and
//! two stale records.

use std::fs;
use std::path::Path;

use longhand_core::Project;
use longhand_core::vcs::Vcs;
use serde_json::{Value, json};

use super::{Harness, git_log, head_file};
use crate::Options;

/// The xtask sample (as `cargo xtask shot` makes it), committed.
fn story_harness() -> Harness {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("harbour");
    let project = Project::create(&root, "Harbour").unwrap();
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../xtask/sample"), project.root());
    let manifest = root.join(longhand_core::manifest::MANIFEST_FILE);
    let mut table: toml::Table = fs::read_to_string(&manifest).unwrap().parse().unwrap();
    table.insert("timeline".into(), toml::Table::from_iter([("calendar".to_owned(), "calder".into())]).into());
    fs::write(&manifest, toml::to_string(&table).unwrap()).unwrap();
    let project = Project::open(&root).unwrap();
    assert!(project.problems.is_empty(), "{:?}", project.problems);
    let mut vcs = Vcs::open_or_init(&root).unwrap();
    let author = vcs.author(&project.manifest.author);
    vcs.commit_all(Some("Sample project"), &author, &project.manifest.versioning).unwrap();
    Harness::serve(dir, root, project, Options::default())
}

fn copy_dir(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// Change a scene's prose on disk, as the writer does.
fn revise_scene(h: &Harness, scene: &str, extra: &str) {
    let path = h.root.join(format!("manuscript/scenes/{scene}.md"));
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, format!("{}\n\n{extra}\n", text.trim_end())).unwrap();
}

fn file(h: &Harness, path: &str) -> String {
    fs::read_to_string(h.root.join(path)).unwrap()
}

/// The proposal id in a write's text: "… proposal `p-…` …".
fn proposal_id(text: &str) -> String {
    let at = text.find("proposal `p-").expect("a proposal") + "proposal `".len();
    text[at..].split('`').next().unwrap().to_owned()
}

// ---- Tool definitions ---------------------------------------------------------

/// Check a schema against the JSON Schema keywords the server uses: known
/// keywords only, valid types, `required` naming properties, enum values of
/// the declared type, and subschemas likewise.
fn check_schema(schema: &Value, at: &str) {
    const TYPES: &[&str] = &["string", "number", "integer", "boolean", "object", "array", "null"];
    let object = schema.as_object().unwrap_or_else(|| panic!("{at}: a schema is an object"));
    let types: Vec<&str> = match object.get("type") {
        None => Vec::new(),
        Some(Value::String(t)) => vec![t.as_str()],
        Some(Value::Array(list)) => {
            assert!(!list.is_empty(), "{at}: empty type list");
            list.iter().map(|t| t.as_str().unwrap_or_else(|| panic!("{at}: type names are strings"))).collect()
        }
        Some(other) => panic!("{at}: type is {other}"),
    };
    for t in &types {
        assert!(TYPES.contains(t), "{at}: unknown type {t}");
    }
    for (key, value) in object {
        match key.as_str() {
            "type" => {}
            "description" => assert!(value.is_string(), "{at}: description"),
            "minimum" => assert!(value.is_number(), "{at}: minimum"),
            "properties" => {
                for (name, sub) in value.as_object().unwrap_or_else(|| panic!("{at}: properties")) {
                    check_schema(sub, &format!("{at}.{name}"));
                }
            }
            "required" => {
                for name in value.as_array().unwrap_or_else(|| panic!("{at}: required")) {
                    let name = name.as_str().unwrap();
                    assert!(object.get("properties").and_then(|p| p.get(name)).is_some(), "{at}: requires {name}");
                }
            }
            "additionalProperties" => match value {
                Value::Bool(_) => {}
                sub => check_schema(sub, &format!("{at}.*")),
            },
            "items" => check_schema(value, &format!("{at}[]")),
            "enum" => {
                let values = value.as_array().unwrap_or_else(|| panic!("{at}: enum"));
                assert!(!values.is_empty(), "{at}: empty enum");
                for v in values {
                    let kind = match v {
                        Value::String(_) => "string",
                        Value::Bool(_) => "boolean",
                        Value::Null => "null",
                        Value::Number(_) => "number",
                        Value::Array(_) => "array",
                        Value::Object(_) => "object",
                    };
                    assert!(types.is_empty() || types.contains(&kind), "{at}: enum value {v} isn't a {types:?}");
                }
            }
            other => panic!("{at}: unexpected keyword {other}"),
        }
    }
}

#[test]
fn every_tool_has_a_valid_schema() {
    let mut h = story_harness();
    let response = h.request("tools/list", json!({}));
    let tools = response["result"]["tools"].as_array().unwrap();
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        let schema = &tool["inputSchema"];
        check_schema(schema, name);
        assert_eq!(schema["additionalProperties"], false, "{name}");
    }
    let description = |name: &str| {
        let tool = tools.iter().find(|t| t["name"] == name).unwrap();
        tool["description"].as_str().unwrap().to_owned()
    };
    for name in ["upsert_event", "upsert_fact", "upsert_thread"] {
        let text = description(name);
        for needle in ["`sources`", "proposal", "`human`", "null removes"] {
            assert!(text.contains(needle), "{name} lacks {needle}: {text}");
        }
    }
    let event = description("upsert_event");
    for needle in ["\"1182-03-14\"", "\"from\": \"1182-03\"", "\"offset\": \"2d\"", "\"calendar\"", "\"label\""] {
        assert!(event.contains(needle), "{needle}: {event}");
    }
    let fact = description("upsert_fact");
    for needle in ["believes_false", "\"@reader\"", "at_scene", "\"from\": \"start\""] {
        assert!(fact.contains(needle), "{needle}: {fact}");
    }
    assert!(description("upsert_entity").contains("`sources`"));
    assert!(description("list_stale").contains("read_scene"));
}

// ---- Reading ------------------------------------------------------------------

#[test]
fn project_info_counts_story_records() {
    let mut h = story_harness();
    let info = h.ok("project_info", json!({}));
    assert!(
        info.contains("- Story records: 8 events, 2 facts, 2 threads; dates in Calder Reckoning (`calder`)"),
        "{info}"
    );
    assert!(info.contains("- Stale records: 2, based on scenes that changed since (list_stale)"), "{info}");
}

#[test]
fn reads_the_timeline() {
    let mut h = story_harness();
    let story = h.ok("get_timeline", json!({}));
    assert!(story.starts_with("# Timeline in story order\n"), "{story}");
    assert!(story.contains("8 events, 5 scenes; 1 stale event (list_stale)"), "{story}");
    // Dated items by start; a label shown with the dates it stands for.
    let order: Vec<&str> =
        story.lines().filter(|l| l.starts_with("- **")).map(|l| l.split('`').nth(1).unwrap()).collect();
    assert_eq!(
        order,
        [
            "the-summer-house",
            "the-affair",
            "mara-is-born",
            "tobin-borrows",
            "untitled-scene",
            "mara-arrives",
            "the-lantern",
            "supper-at-the-lantern",
            "the-audience",
            "the-audience-held",
            "the-letter",
            "mara-reads-the-letter",
            "the-run-to-the-teeth",
        ]
    );
    assert!(story.contains("- **the summer of 1157 (Highsun – Reaping 1157 AC)**: event `the-affair`"), "{story}");
    assert!(
        story.contains("time = { from = \"1157-05\", to = \"1157-07\", label = \"the summer of 1157\" }"),
        "{story}"
    );
    assert!(story.contains("- **14 Thaw 1182 AC, 21:00** (3 hours later): scene `the-lantern`"), "{story}");
    assert!(story.contains("time = { after = { event = \"mara-arrives\", offset = \"3h\" } }"), "{story}");
    assert!(story.contains("event `mara-arrives`, \"Mara arrives in Port Calder\"; provenance `agent`; **stale**: scene `untitled-scene` changed"), "{story}");
    assert!(story.contains("participants: `mara-voss`, `tobin-hale`; location `dockside`"), "{story}");
    assert!(story.contains("no time of its own: dated by the events it depicts; POV `mara-voss`"), "{story}");
    assert!(story.contains("## Undated, in reading order\n\n- **undated**: event `the-run-to-the-teeth`"), "{story}");
    assert!(story.contains("- `calder`: Calder Reckoning (the default); years are written \"1182 AC\"; months: 1 Thaw (30), 2 Seedfall (30)"), "{story}");
    assert!(story.contains("- `gregorian`: Gregorian (built in)"), "{story}");
    assert!(!story.contains("```toml"), "calendars in full only when asked");

    let reading = h.ok("get_timeline", json!({ "order": "reading" }));
    let order: Vec<&str> =
        reading.lines().filter(|l| l.starts_with("- **")).map(|l| l.split('`').nth(1).unwrap()).collect();
    assert_eq!(&order[..4], ["untitled-scene", "mara-arrives", "the-lantern", "supper-at-the-lantern"]);
    assert!(reading.contains("## Not in reading order"), "{reading}");
    assert!(reading.split("## Not in reading order").nth(1).unwrap().contains("event `mara-is-born`"), "{reading}");

    let thread = h.ok("get_timeline", json!({ "thread": "smuggling-ring" }));
    assert!(thread.contains("Only thread `smuggling-ring`."), "{thread}");
    assert!(thread.contains("`tobin-borrows`") && thread.contains("`the-lantern`"), "{thread}");
    assert!(!thread.contains("`mara-is-born`") && !thread.contains("`the-audience`"), "{thread}");
    let who = h.ok("get_timeline", json!({ "who": "admiral-hale" }));
    assert!(who.contains("2 events, 1 scene"), "{who}");
    assert!(who.contains("scene `the-summer-house`") && who.contains("event `the-audience-held`"), "{who}");

    let calendars = h.ok("get_timeline", json!({ "calendars": true }));
    assert!(
        calendars.contains("```toml\n# The reckoning of Port Calder")
            && calendars.contains("name = \"Calder Reckoning\""),
        "{calendars}"
    );
    assert!(calendars.contains("name = \"Gregorian\""), "{calendars}");

    let one = h.ok("get_timeline", json!({ "id": "mara-arrives" }));
    assert!(one.starts_with("# Event `mara-arrives`: Mara arrives in Port Calder\n"), "{one}");
    assert!(one.contains("When: 14 Thaw 1182 AC, 18:00 (time = { at = \"1182-01-14T18:00\" })"), "{one}");
    assert!(one.contains("Stale: scene `untitled-scene` changed"), "{one}");
    assert!(one.contains("In thread `the-inheritance`: 3 of 5 events."), "{one}");
    assert!(
        one.contains("```toml\nid = \"mara-arrives\"") && one.contains("source_hashes = { untitled-scene"),
        "{one}"
    );
    let born = h.ok("get_timeline", json!({ "id": "mara-is-born" }));
    assert!(
        born.contains("Caused by: `the-affair`.")
            && born.contains("Provenance: `human`: written or edited by the writer"),
        "{born}"
    );

    assert!(h.err("get_timeline", json!({ "id": "the-lantern" })).contains("is a scene, not an event"));
    assert!(h.err("get_timeline", json!({ "id": "mara-arives" })).contains("Did you mean `mara-arrives`?"));
    assert!(h.err("get_timeline", json!({ "thread": "smuggling" })).contains("no thread `smuggling`"));
    assert!(h.err("get_timeline", json!({ "who": "nobody" })).contains("no entity `nobody`"));
    assert!(h.err("get_timeline", json!({ "order": "time" })).contains("\"story\" or \"reading\""));
}

#[test]
fn reads_knowledge() {
    let mut h = story_harness();
    let all = h.ok("get_knowledge", json!({}));
    assert!(
        all.contains("## `admiral-is-maras-father`: Admiral Hale is Mara's father.\n\nTrue; provenance `human`."),
        "{all}"
    );
    assert!(
        all.contains("- `mara-voss` (Mara Voss): unaware from the start; suspects at scene `the-audience`; knows at scene `the-letter` (source: her mother's letter)"),
        "{all}"
    );
    assert!(
        all.contains("- `tobin-hale` (Tobin Hale): believes_false from the start (belief: Mara's father died at sea.)"),
        "{all}"
    );
    assert!(all.contains("- `@reader` (the reader): knows at scene `the-summer-house`"), "{all}");
    assert!(all.contains("provenance `agent`; **stale**: scene `the-lantern` changed."), "{all}");

    let then = h.ok("get_knowledge", json!({ "at_scene": "the-lantern" }));
    assert!(
        then.starts_with("# Knowledge as of scene `the-lantern` (The Lantern), scene 2 of 5 in reading order"),
        "{then}"
    );
    assert!(then.contains("- `mara-voss` (Mara Voss): **unaware**, from the start"), "{then}");
    assert!(then.contains("- `admiral-hale` (Admiral Hale): **suspects**, from the start"), "{then}");
    assert!(then.contains("- `@reader` (the reader): **unaware** (no change yet)"), "{then}");
    assert!(then.contains("- `mara-voss` (Mara Voss): **suspects**, since event `supper-at-the-lantern`"), "{then}");

    let mara = h.ok("get_knowledge", json!({ "who": "mara-voss", "at_scene": "the-letter" }));
    assert!(
        mara.contains("- `mara-voss` (Mara Voss): **knows**, since scene `the-letter` (source: her mother's letter)"),
        "{mara}"
    );
    assert!(!mara.contains("`tobin-hale`"), "{mara}");

    let one = h.ok("get_knowledge", json!({ "fact": "tobin-owes-the-guild" }));
    assert!(one.contains("1 of 2 facts") && one.contains("File: knowledge/tobin-owes-the-guild.toml"), "{one}");
    assert!(
        one.contains("[[state]]\nwho = \"tobin-hale\"\nchanges = [ { state = \"knows\", from = \"start\" } ]"),
        "{one}"
    );

    assert!(h.err("get_knowledge", json!({ "fact": "nope" })).contains("get_knowledge lists the facts"));
    assert!(h.err("get_knowledge", json!({ "who": "nobody" })).contains("no entity `nobody`"));
    assert!(h.err("get_knowledge", json!({ "at_scene": "nowhere" })).contains("no scene `nowhere`"));
}

#[test]
fn reads_threads() {
    let mut h = story_harness();
    let all = h.ok("get_threads", json!({}));
    assert!(all.starts_with("# Threads\n\n2 threads."), "{all}");
    assert!(
        all.contains(
            "## The Inheritance (`the-inheritance`)\n\nMain plot (`main`); color `thread-1`; provenance `human`."
        ),
        "{all}"
    );
    assert!(
        all.contains(
            "1. **1181 AC**: event `tobin-borrows`, \"Tobin borrows from the Guild\"; leads to `the-run-to-the-teeth`"
        ),
        "{all}"
    );
    assert!(
        all.contains("4. **undated**: event `the-run-to-the-teeth`"),
        "members not listed come after, in story order: {all}"
    );
    assert!(all.contains("; in scene `the-summer-house`; leads to `mara-is-born`"), "{all}");
    assert!(
        all.contains("## Links between threads\n\n- `mara-arrives` (`smuggling-ring`, `the-inheritance`) leads to `the-audience-held` (`the-inheritance`)"),
        "{all}"
    );

    let one = h.ok("get_threads", json!({ "id": "smuggling-ring" }));
    assert!(one.starts_with("# Thread `smuggling-ring`: The Smuggling Ring\n"), "{one}");
    assert!(one.contains("File: threads/smuggling-ring.toml") && one.contains("events = [\"tobin-borrows\"]"), "{one}");
    assert!(h.err("get_threads", json!({ "id": "inheritance" })).contains("Did you mean `the-inheritance`?"));
}

// ---- Writing ------------------------------------------------------------------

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

// ---- Staleness ----------------------------------------------------------------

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
            "Updated the sources of event `mara-arrives` (timeline/events/mara-arrives.toml); nothing else changed."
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
    assert!(h.ok("project_info", json!({})).contains("- Stale records: none"));

    // The writer's record takes new sources directly, keeping its provenance.
    let human = h.ok("upsert_event", json!({ "id": "the-audience-held", "sources": ["the-audience"] }));
    assert!(human.starts_with("Updated the sources of event `the-audience-held`"), "{human}");
    let text = file(&h, "timeline/events/the-audience-held.toml");
    assert!(
        text.contains("provenance = \"confirmed\"") && text.contains("source_hashes = { the-audience = \"b3:"),
        "{text}"
    );
    assert!(h.ok("list_proposals", json!({})).contains("no open proposals"));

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
    assert!(proposed.contains("Stamped the proposal's sources"), "{proposed}");
    let back = h.ok(
        "upsert_event",
        json!({ "id": "the-audience-held", "title": "The Admiral receives Mara", "sources": ["the-audience"] }),
    );
    assert!(back.starts_with("Updated the sources of event `the-audience-held`"), "{back}");
    assert!(back.contains(&format!("Your open proposal `{id}` for it was withdrawn")), "{back}");
    assert!(!h.root.join(format!("proposals/{id}.toml")).exists());
    assert!(h.ok("list_stale", json!({})).starts_with("No stale records"));

    // A deleted scene: dropped from the sources when named.
    h.ok("upsert_fact", json!({ "id": "tobin-owes-the-guild", "sources": ["untitled-scene"] }));
    fs::remove_file(h.root.join("manuscript/scenes/untitled-scene.md")).unwrap();
    let stale = h.ok("list_stale", json!({}));
    assert!(stale.contains("## Scene `untitled-scene`: deleted"), "{stale}");
    assert!(stale.contains("event `mara-arrives`") && stale.contains("fact `tobin-owes-the-guild`"), "{stale}");
    let dropped = h.ok("upsert_fact", json!({ "id": "tobin-owes-the-guild", "sources": ["untitled-scene"] }));
    assert!(dropped.contains("Dropped `untitled-scene` from its sources (deleted scenes)."), "{dropped}");
    assert!(!file(&h, "knowledge/tobin-owes-the-guild.toml").contains("untitled-scene"));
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
    assert!(file(&h, "bible/locations/the-lantern.md").contains("source_hashes:"));

    // Sources alone on the writer's entity are written, not proposed.
    let human = h.ok("upsert_entity", json!({ "type": "character", "id": "tobin-hale", "sources": ["the-lantern"] }));
    assert!(human.starts_with("Updated the sources of character `tobin-hale`"), "{human}");
    assert!(h.ok("list_proposals", json!({})).contains("no open proposals"));

    revise_scene(&h, "the-lantern", "Tobin paid for the stew.");
    let tobin = h.ok("read_entity", json!({ "id": "tobin-hale" }));
    assert!(tobin.contains("Stale: scene `the-lantern` changed since it was written"), "{tobin}");
    let list = h.ok("list_entities", json!({ "type": "character" }));
    assert!(list.contains("`tobin-hale`: Tobin Hale (aliases: Tobin, Hale); provenance `human`; **stale**: scene `the-lantern` changed"), "{list}");
    let stale = h.ok("list_stale", json!({}));
    assert!(
        stale.contains(
            "- entity `tobin-hale`, \"Tobin Hale\" (character; provenance `human`): upsert_entity with type `character`"
        ),
        "{stale}"
    );
    let proposed = h.ok(
        "upsert_entity",
        json!({ "type": "character", "id": "tobin-hale", "fields": { "role": "minor" }, "sources": ["the-lantern"] }),
    );
    assert!(proposed.contains("proposal `p-") && proposed.contains("Stamped the proposal's sources"), "{proposed}");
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
    assert!(head_file(&h.root, "timeline/events/the-kestrel-sails.toml").is_some());
    assert!(head_file(&h.root, &format!("proposals/{id}.toml")).is_some());
    assert!(head_file(&h.root, "threads/smuggling-ring.toml").unwrap().contains("kind = \"main\""));
    assert!(
        head_file(&h.root, "timeline/events/mara-arrives.toml")
            .unwrap()
            .contains("source_hashes = { untitled-scene = \"b3:")
    );
}
