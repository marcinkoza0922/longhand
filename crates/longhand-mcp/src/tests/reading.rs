//! The read tools: the overview, the manuscript, the Codex, search,
//! mentions, annotations and proposals.

use std::fs;

use longhand_core::Project;
use longhand_core::annotation::{Annotation, Kind};
use serde_json::json;

use super::{Harness, PROSE, sample_project, slug};
use crate::Options;

#[test]
fn project_info_and_structure() {
    let mut h = Harness::new();
    let info = h.ok("project_info", json!({}));
    assert!(info.starts_with("# The Tide\n"), "{info}");
    assert!(info.contains("1 chapter, 2 scenes"), "{info}");
    assert!(info.contains("3 entities (2 characters, 1 location)"), "{info}");
    assert!(info.contains("1 not reviewed yet"), "{info}");
    assert!(info.contains("Open comments: 1 (0 yours)"), "{info}");
    assert!(info.contains("Open suggestions: 2 (2 yours)"), "{info}");
    assert!(info.contains("You are `agent:test-client`"), "{info}");
    assert!(info.contains("No task in progress"), "{info}");

    let structure = h.ok("list_structure", json!({}));
    assert!(structure.contains("## Chapter 1: Chapter 1 (`chapter-1`)"), "{structure}");
    assert!(structure.contains("1. `untitled-scene`: Untitled scene (draft, 0 words)"), "{structure}");
    assert!(
        structure.contains("2. `dockside`: Dockside (draft, 32 words, POV `mara-voss`): Mara arrives in Port Calder"),
        "{structure}"
    );
}

#[test]
fn folder_synopsis_and_built_in_authors_appear_in_structure() {
    let mut h = Harness::new();
    let mut project = Project::open(&h.root).unwrap();
    project.set_section_author(&slug("chapter-1"), Some("Chapter Author".into())).unwrap();
    project.set_section_synopsis(&slug("chapter-1"), "Mara arrives.\nNobody meets her.").unwrap();
    let mut meta = project.scene(&slug("dockside")).unwrap().meta().clone();
    meta.author = Some("Scene Author".into());
    project.set_scene_meta(meta).unwrap();
    h.server.project = Project::open(&h.root).unwrap();
    let structure = h.ok("list_structure", json!({}));
    assert!(structure.contains("author = Chapter Author"), "{structure}");
    assert!(structure.contains("Synopsis: Mara arrives. Nobody meets her."), "{structure}");
    assert!(structure.contains("author Scene Author"), "{structure}");
    // Clearing scene author inherits the chapter author in read_document.
    let mut meta = project.scene(&slug("dockside")).unwrap().meta().clone();
    meta.author = None;
    project.set_scene_meta(meta).unwrap();
    h.server.project = Project::open(&h.root).unwrap();
    let scene = h.ok("read_document", json!({ "scene": "dockside" }));
    assert!(scene.contains("Effective author: Chapter Author (inherited)."), "{scene}");
}

#[test]
fn an_explicit_role_names_the_manuscripts_and_scopes_findings() {
    use longhand_core::structure::schema::LevelChange;
    let mut h = Harness::new();
    let mut project = Project::open(&h.root).unwrap();
    project.convert_to_series("The Tide").unwrap();
    project.change_levels(&LevelChange::Rename { level: slug("manuscript"), name: "Volume".into() }).unwrap();
    project.create_section(&slug("volume"), "Second Tide", None).unwrap();
    for tool in ["project_info", "list_structure"] {
        let text = h.ok(tool, json!({}));
        assert!(text.contains("Volume (`volume`) has role `manuscript`"), "{text}");
        assert!(text.contains("(`the-tide`)") && text.contains("(`second-tide`)"), "{text}");
    }
    let prompt = json!({ "name": "find_problems", "arguments": { "scope": "the-tide" } });
    assert!(h.request("prompts/get", prompt).to_string().contains("dockside"));
}

#[test]
fn levels_are_nested_and_named() {
    let mut h = Harness::new();
    let manifest = h.root.join("longhand.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let levels = "\n[[manuscript.level]]\nid = \"part\"\nname = \"Act\"\n\n[[manuscript.level]]\nid = \"chapter\"\nname = \"Sequence\"\nin = \"part\"\n\n[[manuscript.level]]\nid = \"scene\"\nname = \"Scene\"\nin = \"chapter\"\nin_book = false\n";
    fs::write(&manifest, format!("{text}{levels}")).unwrap();
    let section = |level: &str, id: &str, rest: &str| format!("[[section]]\nlevel = \"{level}\"\nid = \"{id}\"\n{rest}\n");
    let structure = [
        section("chapter", "prologue", "title = \"Prologue\"\nscenes = [\"untitled-scene\"]"),
        section("part", "one", "title = \"The Harbour\""),
        section("chapter", "arrival", "in = \"one\"\ntitle = \"Arrival\"\nscenes = [\"dockside\"]"),
        section("part", "two", "title = \"The Sea\""),
    ];
    fs::write(h.root.join("manuscript/structure.toml"), structure.concat()).unwrap();

    let structure = h.ok("list_structure", json!({}));
    assert!(structure.starts_with("# The Tide: acts, sequences and scenes in reading order\n"), "{structure}");
    assert!(structure.contains("## Sequence 1: Prologue (`prologue`), 0 words"), "{structure}");
    assert!(structure.contains("## Act 1: The Harbour (`one`), 32 words\n\n### Sequence 2: Arrival (`arrival`)"), "{structure}");
    assert!(structure.contains("## Act 2: The Sea (`two`), 0 words\n\nEmpty.\n"), "{structure}");

    assert!(h.ok("project_info", json!({})).contains("- Manuscript: 2 acts, 2 sequences, 2 scenes, 32 words"));
    let scene = h.ok("read_document", json!({ "scene": "dockside" }));
    assert!(scene.contains("Scene 1 of 1 in sequence 2, Arrival (`arrival`), in The Harbour; 32 words"), "{scene}");

    // A whole act can be looked through.
    let prompt = json!({ "name": "find_problems", "arguments": { "scope": "one" } });
    let prompt = h.request("prompts/get", prompt).to_string();
    assert!(prompt.contains("`dockside`") && !prompt.contains("`untitled-scene`"), "{prompt}");
}

#[test]
fn project_info_reports_goals_and_writing() {
    let mut h = Harness::new();
    let info = h.ok("project_info", json!({}));
    assert!(info.contains("- Manuscript: 1 chapter, 2 scenes, 32 words\n"), "{info}");
    assert!(info.contains("- Goals: none set (`[goals]` in longhand.toml)"), "{info}");
    assert!(info.contains("- Writing sessions (stats/sessions.jsonl): none recorded yet"), "{info}");

    let manifest = h.root.join("longhand.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    let goals = "[goals]\nwords = 1000\ndeadline = \"2026-12-23\"\ndaily = 10\nsession = 5\n";
    fs::write(&manifest, format!("{text}\n{goals}")).unwrap();
    let mut session = longhand_core::stats::Session::start("2026-12-14T09:00:00Z".parse().unwrap(), None);
    session.record("dockside", 0, 32);
    longhand_core::stats::append(&h.root, &session).unwrap();
    // The tool works it out at the time it's called; the lines at a fixed time:
    h.ok("project_info", json!({}));
    let lines = crate::read::progress_lines(
        &h.server.project,
        "2026-12-14T18:00:00Z".parse().unwrap(),
        &jiff::tz::TimeZone::UTC,
    );
    assert_eq!(
        lines,
        [
            "Goals: manuscript 1000 words (32 written, 968 left); deadline 2026-12-23 (10 days left, 97 words a day \
             needed); 10 words a day; sessions of 5 words",
            "Writing sessions (stats/sessions.jsonl): 32 words today; 1 day in a row meeting the daily goal; 2 words a \
             day over the last 14 days (the 968 words left at that pace: done on 2028-02-10)",
        ]
    );
    let info = h.ok("project_info", json!({}));
    assert!(info.contains("- Goals: manuscript 1000 words (32 written, 968 left)"), "{info}");
}

#[test]
fn reads_scenes() {
    let mut h = Harness::new();
    let plain = h.ok("read_document", json!({ "scene": "dockside" }));
    assert!(plain.starts_with("# Scene `dockside`: Dockside\n"), "{plain}");
    assert!(plain.contains("Scene 2 of 2 in chapter 1, Chapter 1 (`chapter-1`); 32 words; 2 open"), "{plain}");
    assert!(plain.contains("Mentions: Mara Voss (`mara-voss`) ×2."), "{plain}");
    assert!(plain.contains("```toml\nid = \"dockside\"\ntitle = \"Dockside\"\npov = \"mara-voss\""), "{plain}");
    assert!(plain.contains(PROSE.trim_end()), "{plain}");

    let numbered = h.ok("read_document", json!({ "scene": "dockside", "numbered": true }));
    assert!(numbered.contains("[1] The ship came in"), "{numbered}");
    assert!(numbered.contains("\n[2] Mara Voss stood on the quay."), "{numbered}");
    assert!(numbered.contains("\n[3] Mara’s trunk"), "{numbered}");

    let missing = h.err("read_document", json!({ "scene": "docksid" }));
    assert!(missing.contains("no scene `docksid`") && missing.contains("Did you mean `dockside`?"), "{missing}");
}

#[test]
fn reads_the_codex() {
    let mut h = Harness::new();
    let types = h.ok("list_types", json!({}));
    assert!(types.contains("## Character (`character`): 2 sheets in codex/characters/"), "{types}");
    assert!(types.contains("key = \"role\"\nkind = \"enum\""), "{types}");

    let all = h.ok("list_entries", json!({}));
    assert!(all.contains("- `mara-voss`: Mara Voss (aliases: Mara); provenance `human`; A young woman"), "{all}");
    assert!(all.contains("- `tobin`: Tobin; provenance `agent`"), "{all}");
    assert!(all.contains("`port-calder`"), "{all}");
    let places = h.ok("list_entries", json!({ "type": "location" }));
    assert!(places.contains("port-calder") && !places.contains("mara-voss"), "{places}");
    assert!(h.err("list_entries", json!({ "type": "ship" })).contains("`character`"));

    let mara = h.ok("read_entry", json!({ "id": "mara-voss" }));
    assert!(mara.starts_with("# Mara Voss (`mara-voss`), a character\n"), "{mara}");
    assert!(mara.contains("File: codex/characters/mara-voss.md"), "{mara}");
    assert!(mara.contains("Provenance: `human`: written or edited by the writer; your changes become suggestions"), "{mara}");
    assert!(mara.contains("Open suggestion `record:p-0001` by agent:test-client"), "{mara}");
    assert!(mara.contains("Mentioned 2 times in 1 scene"), "{mara}");
    assert!(mara.contains("role = \"protagonist\""), "{mara}");
    assert!(mara.contains("Grey eyes, a sailor's walk."), "{mara}");
    assert!(mara.contains("- `role` (enum: one of protagonist, antagonist, ally, rival, mentor, other)"), "{mara}");
    assert!(h.err("read_entry", json!({ "id": "mara" })).contains("Did you mean `mara-voss`?"));
}

#[test]
fn subtypes_are_read_and_written() {
    let mut h = Harness::new();
    h.ok("upsert_entry", json!({ "type": "character-minor", "name": "Reyes", "fields": { "role": "ally" } }));
    let minor = h.ok("list_entries", json!({ "type": "character-minor" }));
    assert!(minor.contains("- `reyes`: Reyes") && !minor.contains("mara-voss"), "{minor}");
    // Listing the parent type includes subtypes.
    let chars = h.ok("list_entries", json!({ "type": "character" }));
    assert!(chars.contains("`reyes`: Reyes") && chars.contains("`mara-voss`: Mara Voss"), "{chars}");
    let read = h.ok("read_entry", json!({ "id": "reyes" }));
    assert!(read.contains("Subtype of `character`.") && read.contains("`role`"), "{read}");

    // Subtypes keep their parent and hidden_fields when omitted in an update.
    let ship = json!({
        "id": "vehicle-ship",
        "name": "Ship",
        "parent": "vehicle",
        "fields": [{ "key": "hull", "kind": "text" }]
    });
    h.ok("upsert_type", ship);
    let navy = json!({
        "id": "vehicle-ship-navy",
        "name": "Navy",
        "parent": "vehicle-ship",
        "hidden_fields": ["hull"],
        "fields": [],
    });
    h.ok("upsert_type", navy);
    let types = h.ok("list_types", json!({}));
    assert!(types.contains("parent = \"vehicle-ship\"") && types.contains("hidden_fields = [\"hull\"]"), "{types}");
    let rig = json!({ "id": "vehicle-ship-navy", "fields": [{ "key": "rig", "kind": "text" }] });
    h.ok("upsert_type", rig);
    let proposals = h.server.project.proposals().0;
    let navy_prop = proposals.iter().find(|p| p.path == "codex/types/vehicle-ship-navy.toml").unwrap();
    assert!(
        navy_prop.proposed.contains("parent = \"vehicle-ship\"")
            && navy_prop.proposed.contains("hidden_fields = [\"hull\"]")
            && navy_prop.proposed.contains("rig"),
        "{}",
        navy_prop.proposed
    );
}

#[test]
fn searches() {
    let mut h = Harness::new();
    let phrase = h.ok("search", json!({ "query": "Nobody Was" }));
    assert!(phrase.starts_with("1 match for"), "{phrase}");
    assert!(phrase.contains("- scene `dockside` ¶1: The ship came in on the evening tide, and *nobody* was waiting."), "{phrase}");

    let quotes = h.ok("search", json!({ "query": "mara's trunk" }));
    assert!(quotes.contains("scene `dockside` ¶3"), "{quotes}");

    let mara = h.ok("search", json!({ "query": "mara" }));
    assert!(mara.contains("scene `dockside` synopsis") && mara.contains("entity `mara-voss` (character) name"), "{mara}");
    let only = h.ok("search", json!({ "query": "mara", "in": "entities", "limit": 1 }));
    assert!(only.contains("entity `mara-voss`") && !only.contains("scene `"), "{only}");
    assert!(only.contains("more result"), "{only}");

    let words = h.ok("search", json!({ "query": "home harbourmaster" }));
    assert!(words.starts_with("No exact matches for the phrase") && words.contains("¶2"), "{words}");
    let fuzzy = h.ok("search", json!({ "query": "harbormaster" }));
    assert!(fuzzy.contains("approximate") && fuzzy.contains("The harbourmaster had gone home"), "{fuzzy}");
    let field = h.ok("search", json!({ "query": "inheritance" }));
    assert!(field.contains("entity `mara-voss` (character) field `summary`"), "{field}");
    assert!(h.ok("search", json!({ "query": "zeppelin" })).starts_with("No matches"));
    assert!(h.err("search", json!({ "query": "x", "in": "notes" })).contains("`in`"));
}

#[test]
fn bookmark_search_respects_page_kind_and_section() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let mut project = sample_project(&root);
    let page = concat!(
        "```longhand-web-v1\n",
        r#"{"url":"https://example.test/privatequery","author":"HiddenAuthor","publication":"HiddenPaper","accessed":"2024-02-29"}"#, "\n",
        r#"{"id":"12345678-abcd-4abc-8def-123456789abc","text":"SecretPassage","url":"https://example.test/oldaddress","author":"OldAuthor","publication":"OldPaper","accessed":"2023-01-01"}"#, "\n",
        "```\nVisibleObservation [Quay](https://example.test/inlineport)"
    );
    fs::write(root.join("notes/Wharf.md"), page).unwrap();
    fs::write(root.join("notes/Broken.md"), "```longhand-web-v99\nrepairable\n```\n").unwrap();
    fs::write(root.join("research/Hidden.md"), page.replace("Quay", "SecretQuay")).unwrap();
    project.refresh();
    let mut h = Harness::serve(dir, root, project, Options::default());
    for query in ["Wharf", "inlineport", "VisibleObservation", "repairable"] {
        let result = h.ok("search", json!({"query":query,"scope":"everything"}));
        assert!(result.starts_with("1 match in 1 document"), "{result}");
        for excluded in ["privatequery", "SecretQuay", "SecretPassage", "HiddenAuthor", "OldAuthor"] {
            assert!(!result.contains(excluded), "{result}");
        }
        assert!(h.ok("search", json!({"query":query})).starts_with("No matches"));
    }
    for query in ["privatequery", "HiddenAuthor", "HiddenPaper", "2024-02-29", "SecretPassage",
        "oldaddress", "OldAuthor", "OldPaper", "2023-01-01", "SecretQuay", "Hidden.md"] {
        assert!(h.ok("search", json!({"query":query,"scope":"everything"})).starts_with("No matches"));
        assert!(h.ok("search", json!({"query":query})).starts_with("No matches"));
    }
    assert!(h.ok("search", json!({"query":"SecretPasage"})).starts_with("No matches"));
}

#[test]
fn searches_exactly_with_find_in_projects_options() {
    let mut h = Harness::new();
    let exact = h.ok("search", json!({ "query": "mara", "scope": "manuscript" }));
    assert!(exact.starts_with("2 matches in 1 document for \"mara\" (manuscript)"), "{exact}");
    assert!(exact.contains("- scene `dockside` ¶2 at "), "{exact}");
    assert!(exact.contains("**Mara**’s trunk"), "{exact}");

    let cased = h.ok("search", json!({ "query": "Mara", "match_case": true, "whole_word": true }));
    assert!(cased.contains("entity `mara-voss` (character) name at 0"), "{cased}");
    assert!(cased.contains("entity `mara-voss` (character) aliases at 0"), "{cased}");
    // No folding of emphasis: the markers are text.
    assert!(h.ok("search", json!({ "query": "*nobody*", "scope": "manuscript" })).starts_with("1 match"));
    let regex = h.ok("search", json!({ "query": r"harbour\w+", "regex": true, "scope": "manuscript" }));
    assert!(regex.contains("**harbourmaster**"), "{regex}");
    assert!(h.ok("search", json!({ "query": "zeppelin", "regex": false })).starts_with("No matches"));
    assert!(h.err("search", json!({ "query": "(", "regex": true })).contains("unclosed group"));
    assert!(h.err("search", json!({ "query": "x", "scope": "notes" })).contains("`scope`"));
    assert!(h.err("search", json!({ "query": "x", "in": "all", "match_case": true })).contains("`scope`"));
}

#[test]
fn lists_mentions() {
    let mut h = Harness::new();
    let scene = h.ok("list_mentions", json!({ "scene": "dockside" }));
    assert!(scene.contains("- `mara-voss`: Mara Voss (character), 2 times"), "{scene}");
    let entity = h.ok("list_mentions", json!({ "entity": "mara-voss" }));
    assert!(entity.contains("- `dockside`: Dockside (chapter `chapter-1`), 2 times"), "{entity}");
    let none = h.ok("list_mentions", json!({ "entity": "tobin" }));
    assert!(none.contains("No scene mentions Tobin"), "{none}");
    assert!(h.err("list_mentions", json!({})).contains("either `scene`"));
    assert!(h.err("list_mentions", json!({ "scene": "dockside", "entity": "tobin" })).contains("either"));
}

#[test]
fn lists_annotations_and_proposals() {
    let mut h = Harness::new();
    let scene = h.ok("list_annotations", json!({ "scene": "dockside" }));
    assert!(scene.contains("comment by human (the writer), ¶1: \"nobody\"\n  Too bleak?"), "{scene}");
    assert!(
        scene.contains("suggestion by agent:test-client (you), ¶2: \"harbourmaster\" → \"harbour-master\""),
        "{scene}"
    );
    let all = h.ok("list_annotations", json!({}));
    assert!(all.contains("## Scene `dockside` (Dockside)") && all.contains("Too bleak?"), "{all}");
    let empty = h.ok("list_annotations", json!({ "scene": "untitled-scene" }));
    assert!(empty.contains("No open annotations."), "{empty}");

    let mine = h.ok("list_suggestions", json!({}));
    assert!(mine.contains("- `p-0001` by agent:test-client"), "{mine}");
    assert!(mine.contains("entity `mara-voss` (codex/characters/mara-voss.md); waiting for the writer"), "{mine}");
    assert!(mine.contains("Note: Her eyes are green in scene 3."), "{mine}");
    let one = h.ok("list_suggestions", json!({ "id": "p-0001" }));
    assert!(one.contains("Green eyes, a sailor's walk."), "{one}");
    assert!(h.err("list_suggestions", json!({ "id": "p-9999" })).contains("No matching record suggestion"));

    h.request("initialize", json!({ "clientInfo": { "name": "other" } }));
    assert!(h.ok("list_suggestions", json!({"mine":true})).contains("No suggestions match"));
    assert!(h.ok("list_suggestions", json!({})).contains("p-0001"));
}

#[test]
fn revision_marks_and_writing_aids_are_not_listed_and_survive_agent_writes() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let mut project = sample_project(&root);
    let dockside = slug("dockside");
    let mut annotations = project.annotations(&dockside);
    let at = PROSE.find("evening").unwrap();
    annotations.add(Annotation::revision("dialogue", "morning"), Some(at..at + "evening".len()), PROSE);
    // An empty mark: text the writer deleted.
    let at = PROSE.find(" The harbourmaster").unwrap();
    annotations.add(Annotation::revision("dialogue", " Nobody else."), Some(at..at), PROSE);
    let aids = [Kind::NextTime, Kind::Cut, Kind::SceneVersion, Kind::ReaderHighlight];
    for kind in aids.iter().cloned() {
        let mut note = Annotation::new(kind, "human");
        note.body = "Alternate ending".into();
        annotations.add(note, Some(at..at), PROSE);
    }
    project.set_annotations(&dockside, annotations).unwrap();
    let mut h = Harness::serve(dir, root.clone(), Project::open(&root).unwrap(), Options::default());

    let listed = h.ok("list_annotations", json!({ "scene": "dockside", "include_closed": true }));
    assert!(!listed.contains("revision") && !listed.contains("morning"), "{listed}");
    assert!(!listed.contains("Alternate ending"), "{listed}");
    assert!(listed.contains("Too bleak?"), "{listed}");
    let all = h.ok("list_annotations", json!({}));
    assert!(!all.contains("revision"), "{all}");
    assert!(!all.contains("Alternate ending"), "{all}");

    h.ok("add_annotation", json!({ "scene": "dockside", "kind": "comment", "quote": "quay", "body": "Which quay?" }));
    let file = fs::read_to_string(root.join("annotations/dockside.jsonl")).unwrap();
    assert_eq!(file.matches("Alternate ending").count(), aids.len());
    assert_eq!(file.matches(r#""kind":"revision""#).count(), 2, "{file}");
    assert!(file.contains(r#""original":"morning""#) && file.contains(r#""original":" Nobody else.""#), "{file}");
    let id = file.lines().find(|l| l.contains("morning")).and_then(|l| l.split('"').nth(3)).unwrap().to_owned();
    let refused = h.err("resolve_annotation", json!({ "scene": "dockside", "id": id }));
    assert!(refused.contains("the writer"), "{refused}");
}
