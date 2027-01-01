//! The server driven in-process, message by message, on a sample project.
//! The task and commit machinery is also tested with writes simulated by
//! `Server::record_write`. This file holds the sample project and the
//! harness; the tests are in `tests/…`, by the tools they exercise.

use std::fs;
use std::path::{Path, PathBuf};

use longhand_core::annotation::{Annotation, Kind};
use longhand_core::entity::Provenance;
use longhand_core::record_suggestion::{RecordSuggestion, Target};
use longhand_core::vcs::{Author, Vcs};
use longhand_core::{Project, Slug};
use serde_json::{Value, json};

use crate::{Options, Server};

const PROSE: &str = "The ship came in on the evening tide, and *nobody* was waiting.\n\n\
Mara Voss stood on the quay. The harbourmaster had gone home.\n\n\
Mara’s trunk was the last thing off the ship.\n";

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// A project with a chapter of two documents, a few entities (one `agent`),
/// annotations by the writer and by the test client, and one record suggestion,
/// all committed.
fn sample_project(root: &Path) -> Project {
    let mut project = Project::create(root, "The Tide").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    let dockside = project.append_document(&chapter, "Dockside").unwrap();
    project.save_document_prose(&dockside, PROSE).unwrap();
    let mut meta = project.document(&dockside).unwrap().meta().clone();
    meta.synopsis = "Mara arrives in Port Calder and is met by no one.".into();
    meta.pov = Some(slug("mara-voss"));
    project.set_document_meta(meta).unwrap();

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
    let record_suggestion = RecordSuggestion {
            status: Default::default(),
            decided_at: None,
            issue: None,
        id: "p-0001".into(),
        author: "agent:test-client".into(),
        created: "2026-12-14T10:00:00Z".into(),
        task: None,
        note: "Her eyes are green in scene 3.".into(),
        target: Target::Entity(mara),
        path: "codex/characters/mara-voss.md".into(),
        base: base.clone(),
        proposed: base.replace("Grey eyes", "Green eyes"),
        extra: toml::Table::new(),
    };
    fs::write(root.join(RecordSuggestion::file_path(&record_suggestion.id)), record_suggestion.to_toml().unwrap()).unwrap();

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

mod datasets;
mod views;
mod findings;
mod review;
mod protocol;
mod reading;
mod story;
mod tasks;
mod world;
mod writes;

mod properties;
