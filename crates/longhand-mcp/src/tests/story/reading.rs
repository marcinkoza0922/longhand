//! Reading the story: project_info's counts, the timeline, knowledge and
//! threads.

use serde_json::json;

use super::story_harness;

#[test]
fn project_info_counts_story_records() {
    let mut h = story_harness();
    let info = h.ok("project_info", json!({}));
    assert!(
        info.contains("- Story records: 8 events, 2 facts, 2 threads; dates in Calder Reckoning (`calder`)"),
        "{info}"
    );
    assert!(info.contains("- Stale records: 2 (0 yours; list_stale)"), "{info}");
}

#[test]
fn reads_the_timeline() {
    let mut h = story_harness();
    let story = h.ok("get_timeline", json!({}));
    assert!(story.starts_with("# Timeline in story order\n"), "{story}");
    assert!(story.contains("8 events, 8 scenes; 1 stale event (list_stale)"), "{story}");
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
            "the-passenger-list",
            "the-crossing",
            "the-audience",
            "the-audience-held",
            "the-counterfoil",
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
        then.starts_with("# Knowledge as of scene `the-lantern` (The Lantern), scene 2 of 8 in reading order"),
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
    assert!(one.contains("1 of 2 facts") && one.contains("File: codex/facts/tobin-owes-the-guild.toml"), "{one}");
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
        "undated members retain their listed position: {all}"
    );
    assert!(all.contains("; in scene `the-summer-house`; leads to `mara-is-born`"), "{all}");
    assert!(
        all.contains("## Links between threads\n\n- `mara-arrives` (`smuggling-ring`, `the-inheritance`) leads to `the-audience-held` (`the-inheritance`)"),
        "{all}"
    );

    let one = h.ok("get_threads", json!({ "id": "smuggling-ring" }));
    assert!(one.starts_with("# Thread `smuggling-ring`: The Smuggling Ring\n"), "{one}");
    assert!(one.contains("File: threads/smuggling-ring.toml") && one.contains("events = [\"tobin-borrows\", \"mara-arrives\", \"supper-at-the-lantern\", \"the-run-to-the-teeth\"]"), "{one}");
    assert!(h.err("get_threads", json!({ "id": "inheritance" })).contains("Did you mean `the-inheritance`?"));
}
