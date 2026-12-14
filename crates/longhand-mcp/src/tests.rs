//! The server driven in-process, message by message, on a sample project.
//! The task and commit machinery is also tested with writes simulated by
//! `Server::record_write`. The story tools are in `tests/story.rs`.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use longhand_core::annotation::{Annotation, Kind};
use longhand_core::entity::Provenance;
use longhand_core::proposal::{Proposal, Target};
use longhand_core::vcs::{Author, Vcs};
use longhand_core::{Project, Slug};
use serde_json::{Value, json};

use crate::{Options, Server, serve};

const PROSE: &str = "The ship came in on the evening tide, and *nobody* was waiting.\n\n\
Mara Voss stood on the quay. The harbourmaster had gone home.\n\n\
Mara’s trunk was the last thing off the ship.\n";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with a chapter of two scenes, a few entities (one `agent`),
/// annotations by the writer and by the test client, and one proposal,
/// all committed.
fn sample_project(root: &Path) -> Project {
    let mut project = Project::create(root, "The Tide").unwrap();
    let chapter = project.structure.chapters[0].id.clone();
    let dockside = project.create_scene(&chapter, "Dockside").unwrap();
    project.save_scene_prose(&dockside, PROSE).unwrap();
    let mut meta = project.scene(&dockside).unwrap().meta().clone();
    meta.synopsis = "Mara arrives in Port Calder and is met by no one.".into();
    meta.pov = Some(slug("mara-voss"));
    project.set_scene_meta(meta).unwrap();

    let character = slug("character");
    let mara = project.create_entity(&character, "Mara Voss").unwrap();
    let mut meta = project.entity(&mara).unwrap().meta().clone();
    meta.set_field("aliases", Some(json!(["Mara"])));
    meta.set_field("role", Some(json!("protagonist")));
    meta.set_field("summary", Some(json!("A young woman come to claim an inheritance.")));
    project.save_entity(meta, "Grey eyes, a sailor's walk.\n\nShe distrusts the Admiralty.\n").unwrap();
    let tobin = project.create_entity(&character, "Tobin").unwrap();
    project.set_entity_provenance(&tobin, Provenance::Agent).unwrap();
    project.create_entity(&slug("location"), "Port Calder").unwrap();

    let mut annotations = project.annotations(&dockside);
    let at = PROSE.find("nobody").unwrap();
    let mut comment = Annotation::new(Kind::Comment, "human");
    comment.body = "Too bleak?".into();
    annotations.add(comment, Some(at..at + "nobody".len()), PROSE);
    let at = PROSE.find("harbourmaster").unwrap();
    let mut suggestion = Annotation::new(Kind::Suggestion, "agent:test-client");
    suggestion.replacement = Some("harbour-master".into());
    annotations.add(suggestion, Some(at..at + "harbourmaster".len()), PROSE);
    project.set_annotations(&dockside, annotations).unwrap();

    let path = project.entity_path(&mara).unwrap();
    let base = fs::read_to_string(&path).unwrap();
    let proposal = Proposal {
        id: "p-0001".into(),
        author: "agent:test-client".into(),
        created: "2026-12-14T10:00:00Z".into(),
        task: None,
        note: "Her eyes are green in scene 3.".into(),
        target: Target::Entity(mara),
        path: "bible/characters/mara-voss.md".into(),
        base: base.clone(),
        proposed: base.replace("Grey eyes", "Green eyes"),
        extra: toml::Table::new(),
    };
    fs::write(root.join(Proposal::file_path(&proposal.id)), proposal.to_toml().unwrap()).unwrap();

    let mut vcs = Vcs::open_or_init(root).unwrap();
    let author = vcs.author(&project.manifest.author);
    vcs.commit_all(Some("Sample project"), &author, &project.manifest.versioning).unwrap();
    Project::open(root).unwrap()
}

struct Harness {
    _dir: tempfile::TempDir,
    root: PathBuf,
    server: Server,
    next_id: u64,
}

impl Harness {
    /// A server on the sample project, initialized by "Test Client".
    fn new() -> Self {
        Self::with_options(Options::default())
    }

    fn with_options(options: Options) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("novel");
        let project = sample_project(&root);
        Self::serve(dir, root, project, options)
    }

    /// A server on `project`, in `dir`, initialized by "Test Client".
    fn serve(dir: tempfile::TempDir, root: PathBuf, project: Project, options: Options) -> Self {
        let server = Server::new(project, options).unwrap();
        let mut h = Self { _dir: dir, root, server, next_id: 0 };
        h.request("initialize", json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "Test Client", "version": "1.0" },
        }));
        assert_eq!(h.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })), None);
        h
    }

    fn send(&mut self, message: Value) -> Option<Value> {
        let line = self.server.handle_line(&message.to_string())?;
        Some(serde_json::from_str(&line).unwrap())
    }

    /// The whole response to a request.
    fn request(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let id = self.next_id;
        let response = self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })).unwrap();
        assert_eq!(response["jsonrpc"], "2.0");
        assert_eq!(response["id"], id);
        response
    }

    /// A tool's text and whether it is an error.
    fn call(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let response = self.request("tools/call", json!({ "name": tool, "arguments": arguments }));
        let result = &response["result"];
        assert!(result.is_object(), "{tool}: {response}");
        assert_eq!(result["content"][0]["type"], "text");
        (result["content"][0]["text"].as_str().unwrap().to_owned(), result["isError"].as_bool().unwrap())
    }

    fn ok(&mut self, tool: &str, arguments: Value) -> String {
        let (text, is_error) = self.call(tool, arguments);
        assert!(!is_error, "{tool} failed: {text}");
        text
    }

    fn err(&mut self, tool: &str, arguments: Value) -> String {
        let (text, is_error) = self.call(tool, arguments);
        assert!(is_error, "{tool} should have failed: {text}");
        text
    }

    fn writer(&self) -> Author {
        Vcs::open_or_init(&self.root).unwrap().author(&self.server.project().manifest.author)
    }
}

/// HEAD's commits, newest first: (author name, author email, committer name, message).
fn git_log(root: &Path) -> Vec<(String, String, String, String)> {
    let repo = gix::open(root).unwrap();
    let mut out = Vec::new();
    let mut next = repo.head_id().ok().map(|id| id.detach());
    while let Some(id) = next {
        let commit = repo.find_commit(id).unwrap();
        let author = commit.author().unwrap();
        out.push((
            author.name.to_string(),
            author.email.to_string(),
            commit.committer().unwrap().name.to_string(),
            commit.message_raw().unwrap().to_string(),
        ));
        next = commit.parent_ids().next().map(|p| p.detach());
    }
    out
}

/// A file's content in HEAD.
fn head_file(root: &Path, path: &str) -> Option<String> {
    let repo = gix::open(root).unwrap();
    let entry = repo.head_tree().unwrap().lookup_entry_by_path(path).unwrap()?;
    Some(String::from_utf8(entry.object().unwrap().data.clone()).unwrap())
}

// ---- Protocol -------------------------------------------------------------

#[test]
fn initialize_handshake() {
    let mut h = Harness::new();
    assert_eq!(h.server.agent().name, "test-client");
    let response = h.request("initialize", json!({ "protocolVersion": "2025-06-18", "clientInfo": { "name": "Claude Code" } }));
    let result = &response["result"];
    assert_eq!(result["protocolVersion"], "2025-06-18");
    assert_eq!(result["capabilities"], json!({ "tools": { "listChanged": false } }));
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
            "project_info", "list_structure", "read_scene", "list_entity_types", "list_entities", "read_entity",
            "search", "list_mentions", "list_annotations", "get_timeline", "get_knowledge", "get_threads",
            "list_stale", "upsert_entity", "upsert_entity_type", "upsert_event", "upsert_fact", "upsert_thread",
            "add_annotation", "resolve_annotation", "list_proposals", "begin_task", "end_task",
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

// ---- Read tools -------------------------------------------------------------

#[test]
fn project_info_and_structure() {
    let mut h = Harness::new();
    let info = h.ok("project_info", json!({}));
    assert!(info.starts_with("# The Tide\n"), "{info}");
    assert!(info.contains("1 chapter, 2 scenes"), "{info}");
    assert!(info.contains("3 entities (2 characters, 1 location)"), "{info}");
    assert!(info.contains("1 not reviewed yet"), "{info}");
    assert!(info.contains("Open comments and suggestions: 2 (1 yours)"), "{info}");
    assert!(info.contains("Open proposals: 1 (1 yours)"), "{info}");
    assert!(info.contains("You are `agent:test-client`"), "{info}");
    assert!(info.contains("No task in progress"), "{info}");

    let structure = h.ok("list_structure", json!({}));
    assert!(structure.contains("## 1. Chapter 1 (`chapter-1`)"), "{structure}");
    assert!(structure.contains("1. `untitled-scene`: Untitled scene (draft, 0 words)"), "{structure}");
    assert!(
        structure.contains("2. `dockside`: Dockside (draft, 32 words, POV `mara-voss`): Mara arrives in Port Calder"),
        "{structure}"
    );
}

#[test]
fn project_info_reports_goals_and_writing() {
    let mut h = Harness::new();
    let info = h.ok("project_info", json!({}));
    assert!(info.contains("- Manuscript: 1 chapter, 2 scenes, 32 words\n"), "{info}");
    assert!(info.contains("- Goals: none set (`[goals]` in longhand.toml)"), "{info}");
    assert!(info.contains("- Writing sessions (stats/sessions.jsonl): none recorded yet"), "{info}");

    let manifest = h.root.join("longhand.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    let goals = "[goals]\nwords = 1000\ndeadline = \"2026-12-23\"\ndaily = 10\nsession = 5\n";
    std::fs::write(&manifest, format!("{text}\n{goals}")).unwrap();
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
    let plain = h.ok("read_scene", json!({ "scene": "dockside" }));
    assert!(plain.starts_with("# Scene `dockside`: Dockside\n"), "{plain}");
    assert!(plain.contains("Scene 2 of 2 in chapter 1, Chapter 1 (`chapter-1`); 32 words; 2 open"), "{plain}");
    assert!(plain.contains("Mentions: Mara Voss (`mara-voss`) ×2."), "{plain}");
    assert!(plain.contains("```toml\nid = \"dockside\"\ntitle = \"Dockside\"\npov = \"mara-voss\""), "{plain}");
    assert!(plain.contains(PROSE.trim_end()), "{plain}");

    let numbered = h.ok("read_scene", json!({ "scene": "dockside", "numbered": true }));
    assert!(numbered.contains("[1] The ship came in"), "{numbered}");
    assert!(numbered.contains("\n[2] Mara Voss stood on the quay."), "{numbered}");
    assert!(numbered.contains("\n[3] Mara’s trunk"), "{numbered}");

    let missing = h.err("read_scene", json!({ "scene": "docksid" }));
    assert!(missing.contains("no scene `docksid`") && missing.contains("Did you mean `dockside`?"), "{missing}");
}

#[test]
fn reads_the_bible() {
    let mut h = Harness::new();
    let types = h.ok("list_entity_types", json!({}));
    assert!(types.contains("## Character (`character`): 2 sheets in bible/characters/"), "{types}");
    assert!(types.contains("key = \"role\"\nkind = \"enum\""), "{types}");

    let all = h.ok("list_entities", json!({}));
    assert!(all.contains("- `mara-voss`: Mara Voss (aliases: Mara); provenance `human`; A young woman"), "{all}");
    assert!(all.contains("- `tobin`: Tobin; provenance `agent`"), "{all}");
    assert!(all.contains("`port-calder`"), "{all}");
    let places = h.ok("list_entities", json!({ "type": "location" }));
    assert!(places.contains("port-calder") && !places.contains("mara-voss"), "{places}");
    assert!(h.err("list_entities", json!({ "type": "ship" })).contains("`character`"));

    let mara = h.ok("read_entity", json!({ "id": "mara-voss" }));
    assert!(mara.starts_with("# Mara Voss (`mara-voss`), a character\n"), "{mara}");
    assert!(mara.contains("File: bible/characters/mara-voss.md"), "{mara}");
    assert!(mara.contains("Provenance: `human`: written or edited by the writer; your changes become proposals"), "{mara}");
    assert!(mara.contains("Open proposal `p-0001` by agent:test-client"), "{mara}");
    assert!(mara.contains("Mentioned 2 times in 1 scene"), "{mara}");
    assert!(mara.contains("role = \"protagonist\""), "{mara}");
    assert!(mara.contains("Grey eyes, a sailor's walk."), "{mara}");
    assert!(mara.contains("- `role` (enum: one of protagonist, antagonist, supporting, minor)"), "{mara}");
    assert!(h.err("read_entity", json!({ "id": "mara" })).contains("Did you mean `mara-voss`?"));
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

    let mine = h.ok("list_proposals", json!({}));
    assert!(mine.contains("- `p-0001` by agent:test-client"), "{mine}");
    assert!(mine.contains("entity `mara-voss` (bible/characters/mara-voss.md); waiting for the writer"), "{mine}");
    assert!(mine.contains("Note: Her eyes are green in scene 3."), "{mine}");
    let one = h.ok("list_proposals", json!({ "id": "p-0001" }));
    assert!(one.contains("Green eyes, a sailor's walk."), "{one}");
    assert!(h.err("list_proposals", json!({ "id": "p-9999" })).contains("no open proposal"));

    h.request("initialize", json!({ "clientInfo": { "name": "other" } }));
    assert!(h.ok("list_proposals", json!({})).contains("You (agent:other) have no open proposals"));
    assert!(h.ok("list_proposals", json!({ "all": true })).contains("p-0001"));
}

#[test]
fn revision_marks_are_not_listed_and_survive_agent_writes() {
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
    project.set_annotations(&dockside, annotations).unwrap();
    let mut h = Harness::serve(dir, root.clone(), Project::open(&root).unwrap(), Options::default());

    let listed = h.ok("list_annotations", json!({ "scene": "dockside", "include_closed": true }));
    assert!(!listed.contains("revision") && !listed.contains("morning"), "{listed}");
    assert!(listed.contains("Too bleak?"), "{listed}");
    let all = h.ok("list_annotations", json!({}));
    assert!(!all.contains("revision"), "{all}");

    h.ok("add_annotation", json!({ "scene": "dockside", "kind": "comment", "quote": "quay", "body": "Which quay?" }));
    let file = fs::read_to_string(root.join("annotations/dockside.jsonl")).unwrap();
    assert_eq!(file.matches(r#""kind":"revision""#).count(), 2, "{file}");
    assert!(file.contains(r#""original":"morning""#) && file.contains(r#""original":" Nobody else.""#), "{file}");
    let id = file.lines().find(|l| l.contains("morning")).and_then(|l| l.split('"').nth(3)).unwrap().to_owned();
    let refused = h.err("resolve_annotation", json!({ "scene": "dockside", "id": id }));
    assert!(refused.contains("the writer"), "{refused}");
}

// ---- Refused writes ---------------------------------------------------------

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

    assert!(h.err("upsert_entity_type", json!({ "id": "ship", "fields": [] })).contains("give its `name`"));
    let kind = h.err("upsert_entity_type", json!({ "id": "ship", "name": "Ship", "fields": [{ "key": "tonnage", "kind": "weight" }] }));
    assert!(kind.contains("field 1 isn't valid") && kind.contains("unknown variant"), "{kind}");
    let key = h.err("upsert_entity_type", json!({ "id": "ship", "name": "Ship", "fields": [{ "key": "x", "kind": "text", "colour": "red" }] }));
    assert!(key.contains("unknown key `colour`"), "{key}");

    assert!(h.err("resolve_annotation", json!({ "scene": "dockside", "id": "zzzz" })).contains("no annotation `zzzz`"));
    // There's no tool that writes to a scene at all.
    assert!(h.request("tools/call", json!({ "name": "write_scene", "arguments": {} }))["error"].is_object());
    assert!(h.server.work.paths.is_empty(), "nothing was written");
}

// ---- Tasks and commits ------------------------------------------------------

/// What an agent write does, as far as the server is concerned: a file
/// changed and a line for the commit message.
fn simulate_write(h: &mut Harness, path: &str, text: &str, change: &str) {
    let abs = h.root.join(path);
    fs::create_dir_all(abs.parent().unwrap()).unwrap();
    fs::write(&abs, text).unwrap();
    h.server.record_write([abs], change.to_owned());
}

#[test]
fn tasks_commit_the_writers_changes_then_the_agents() {
    let mut h = Harness::new();
    let commits = git_log(&h.root).len();
    let writer = h.writer();

    // The writer has a saved but uncommitted edit.
    fs::write(h.root.join("notes/ideas.md"), "A lighthouse.").unwrap();
    let begun = h.ok("begin_task", json!({ "title": "Build the bible for chapter 1" }));
    assert!(begun.contains("The writer's outstanding changes were committed first."), "{begun}");
    let log = git_log(&h.root);
    assert_eq!(log.len(), commits + 1);
    assert_eq!((log[0].0.as_str(), log[0].2.as_str()), (writer.name.as_str(), writer.name.as_str()));
    assert!(log[0].3.starts_with("Before agent task: Build the bible for chapter 1\n"), "{}", log[0].3);
    assert!(h.ok("project_info", json!({})).contains("Current task: \"Build the bible for chapter 1\""));
    assert!(h.err("begin_task", json!({ "title": "Another" })).contains("still in progress"));

    simulate_write(&mut h, "bible/characters/tobin.md", "---\nid: tobin\ntype: character\nname: Tobin\nprovenance: agent\n---\n\nA boatman.\n", "Updated character tobin");
    simulate_write(&mut h, "proposals/p-0002.toml", "id = 'p-0002'\n", "Proposed a change to character mara-voss (p-0002)");
    // Meanwhile the writer edits a scene: not the agent's to commit.
    fs::write(h.root.join("notes/ideas.md"), "A lighthouse, and a storm.").unwrap();
    h.server.tick(Instant::now() + Duration::from_secs(3600));
    assert_eq!(git_log(&h.root).len(), commits + 1, "no idle commit during a task");

    let ended = h.ok("end_task", json!({}));
    assert!(ended.contains("committed 2 changes"), "{ended}");
    let log = git_log(&h.root);
    assert_eq!(log.len(), commits + 2);
    let (author, email, committer, message) = &log[0];
    assert_eq!(author, "test-client (agent)");
    assert_eq!(email, "test-client@agents.longhand.invalid");
    assert_eq!(committer, &writer.name);
    assert!(message.starts_with("Build the bible for chapter 1\n\n- Updated character tobin\n- Proposed a change"), "{message}");
    assert!(head_file(&h.root, "bible/characters/tobin.md").unwrap().contains("A boatman."));
    assert!(head_file(&h.root, "proposals/p-0002.toml").is_some());
    assert_eq!(head_file(&h.root, "notes/ideas.md").as_deref(), Some("A lighthouse."), "the writer's edit isn't the agent's");

    assert!(h.err("end_task", json!({})).contains("no task in progress"));
    h.ok("begin_task", json!({ "title": "Nothing much" }));
    assert!(h.ok("end_task", json!({})).contains("nothing to commit"));
}

#[test]
fn writes_outside_a_task_are_committed_when_idle() {
    let mut h = Harness::with_options(Options { idle_commit: Duration::from_secs(120) });
    let commits = git_log(&h.root).len();
    simulate_write(&mut h, "bible/characters/tobin.md", "changed", "Updated character tobin");
    h.server.tick(Instant::now() + Duration::from_secs(60));
    assert_eq!(git_log(&h.root).len(), commits, "not idle long enough");
    h.server.tick(Instant::now() + Duration::from_secs(121));
    let log = git_log(&h.root);
    assert_eq!(log.len(), commits + 1);
    assert_eq!(log[0].0, "test-client (agent)");
    assert!(log[0].3.starts_with("Updated character tobin\n"), "{}", log[0].3);

    // Writes before a task are committed on their own when it begins.
    simulate_write(&mut h, "bible/locations/port-calder.md", "changed", "Updated location port-calder");
    simulate_write(&mut h, "bible/characters/tobin.md", "again", "Updated character tobin");
    let begun = h.ok("begin_task", json!({ "title": "Next" }));
    assert!(begun.contains("earlier writes outside a task were committed"), "{begun}");
    assert!(git_log(&h.root)[0].3.starts_with("Updated location port-calder, and 1 more change\n"));

    // At the end of the session, what's left goes in with the task's title.
    simulate_write(&mut h, "bible/characters/tobin.md", "last", "Updated character tobin");
    h.server.finish();
    let log = git_log(&h.root);
    assert_eq!((log[0].0.as_str(), log[0].3.lines().next()), ("test-client (agent)", Some("Next")));
}

#[test]
fn serve_commits_on_idle_and_at_the_end() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let project = sample_project(&root);
    let mut server = Server::new(project, Options { idle_commit: Duration::from_millis(40) }).unwrap();
    let commits = git_log(&root).len();
    fs::write(root.join("bible/characters/tobin.md"), "idle").unwrap();
    server.record_write([PathBuf::from("bible/characters/tobin.md")], "Updated character tobin".into());

    let (reader, mut writer) = std::io::pipe().unwrap();
    let thread_root = root.clone();
    let handle = std::thread::spawn(move || {
        let mut output = Vec::new();
        serve(std::io::BufReader::new(reader), &mut output, &mut server).unwrap();
        assert_eq!(git_log(&thread_root).len(), commits + 1, "nothing left to commit at the end");
        String::from_utf8(output).unwrap()
    });
    writeln!(writer, r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"2025-06-18","clientInfo":{{"name":"pipe"}}}}}}"#).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while git_log(&root).len() == commits && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(git_log(&root).len(), commits + 1, "committed after the idle delay");
    assert!(git_log(&root)[0].3.starts_with("Updated character tobin"));
    writeln!(writer, r#"{{"jsonrpc":"2.0","id":2,"method":"ping"}}"#).unwrap();
    drop(writer);
    let output = handle.join().unwrap();
    let lines: Vec<Value> = output.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(lines[1], json!({ "jsonrpc": "2.0", "id": 2, "result": {} }));
}

#[test]
fn finds_the_project_above() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    sample_project(&root);
    let deep = root.join("bible/characters");
    assert_eq!(crate::find_project(&deep), Some(root.clone()));
    assert_eq!(crate::find_project(dir.path()), None);
}

// ---- Writes through longhand-core ---------------------------------------------

#[test]
fn upserts_entities_and_proposes_changes_to_the_writers() {
    let mut h = Harness::new();
    let created = h.ok("upsert_entity", json!({
        "type": "character", "name": "Captain Reyes",
        "fields": { "aliases": ["Reyes", "the captain"], "role": "supporting" },
        "prose": "Commands the *Gull*.",
    }));
    assert!(created.contains("Created character `captain-reyes`"), "{created}");
    let reyes = h.ok("read_entity", json!({ "id": "captain-reyes" }));
    assert!(reyes.contains("Provenance: `agent`") && reyes.contains("\"Reyes\",") && reyes.contains("\"the captain\","), "{reyes}");

    let updated = h.ok("upsert_entity", json!({ "type": "character", "id": "tobin", "fields": { "role": "minor" } }));
    assert!(updated.contains("Updated character `tobin`"), "{updated}");
    let same = h.ok("upsert_entity", json!({ "type": "character", "id": "tobin", "fields": { "role": "minor" } }));
    assert!(same.contains("No change"), "{same}");

    let proposed = h.ok("upsert_entity", json!({
        "type": "character", "id": "mara-voss", "fields": { "role": "antagonist" }, "note": "Scene 9.",
    }));
    assert!(proposed.contains("proposal `p-"), "{proposed}");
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
    assert!(head_file(&h.root, "bible/locations/the-quay.md").is_some());
}

#[test]
fn creates_types_and_proposes_type_changes() {
    let mut h = Harness::new();
    let created = h.ok("upsert_entity_type", json!({
        "id": "ship", "name": "Ship",
        "fields": [{ "key": "home_port", "kind": "ref", "to": "location" }, { "key": "rig", "kind": "enum", "options": ["brig", "sloop"] }],
    }));
    assert!(created.contains("Created entity type `ship`"), "{created}");
    assert!(h.ok("list_entity_types", json!({})).contains("bible/ships/"));
    h.ok("upsert_entity", json!({ "type": "ship", "name": "The Gull", "fields": { "home_port": "port-calder", "rig": "sloop" } }));

    let proposed = h.ok("upsert_entity_type", json!({ "id": "character", "fields": [{ "key": "aliases", "kind": "list" }], "note": "Simpler." }));
    assert!(proposed.contains("proposal `p-"), "{proposed}");
    assert!(h.ok("list_proposals", json!({})).contains("entity type `character`"));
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
    assert_eq!(head_file(&h.root, "manuscript/scenes/dockside.md").unwrap().matches("nobody").count(), 1, "prose untouched");
}

mod story;
