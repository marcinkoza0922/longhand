//! Tasks and commits: what is committed when, by whom and with what message,
//! in a task, on idle, and when `serve` ends.

use std::fs;
use std::io::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{Harness, git_log, head_file, sample_project};
use crate::{Options, Server, serve};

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
    let begun = h.ok("begin_task", json!({ "title": "Build the Codex for chapter 1" }));
    assert!(begun.contains("The writer's outstanding changes were committed first."), "{begun}");
    let log = git_log(&h.root);
    assert_eq!(log.len(), commits + 1);
    assert_eq!((log[0].0.as_str(), log[0].2.as_str()), (writer.name.as_str(), writer.name.as_str()));
    assert!(log[0].3.starts_with("Before agent task: Build the Codex for chapter 1\n"), "{}", log[0].3);
    assert!(h.ok("project_info", json!({})).contains("Current task: \"Build the Codex for chapter 1\""));
    assert!(h.err("begin_task", json!({ "title": "Another" })).contains("still in progress"));

    simulate_write(&mut h, "codex/characters/tobin.md", "---\nid: tobin\ntype: character\nname: Tobin\nprovenance: agent\n---\n\nA boatman.\n", "Updated character tobin");
    simulate_write(&mut h, "suggestions/p-0002.toml", "id = 'p-0002'\n", "Proposed a change to character mara-voss (p-0002)");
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
    assert!(message.starts_with("Build the Codex for chapter 1\n\n- Updated character tobin\n- Proposed a change"), "{message}");
    assert!(head_file(&h.root, "codex/characters/tobin.md").unwrap().contains("A boatman."));
    assert!(head_file(&h.root, "suggestions/p-0002.toml").is_some());
    assert_eq!(head_file(&h.root, "notes/ideas.md").as_deref(), Some("A lighthouse."), "the writer's edit isn't the agent's");

    assert!(h.err("end_task", json!({})).contains("no task in progress"));
    h.ok("begin_task", json!({ "title": "Nothing much" }));
    assert!(h.ok("end_task", json!({})).contains("nothing to commit"));
}

#[test]
fn writes_that_couldnt_be_committed_are_not_committed_as_the_writers() {
    let mut h = Harness::new();
    let commits = git_log(&h.root).len();
    simulate_write(&mut h, "codex/characters/tobin.md", "changed", "Updated character tobin");
    // The agent's commit fails; the writer's would have been tried next.
    let (git, away) = (h.root.join(".git"), h.root.join("../git-away"));
    fs::rename(&git, &away).unwrap();
    let begun = h.ok("begin_task", json!({ "title": "Next" }));
    assert!(begun.contains("they'll go with this task"), "{begun}");
    assert!(begun.contains("The writer's changes weren't committed first"), "{begun}");
    assert!(!begun.contains("couldn't be committed first"), "not tried: {begun}");

    fs::rename(&away, &git).unwrap();
    h.ok("end_task", json!({}));
    let log = git_log(&h.root);
    assert_eq!(log.len(), commits + 1);
    assert_eq!((log[0].0.as_str(), log[0].3.lines().next()), ("test-client (agent)", Some("Next")));
}

#[test]
fn writes_outside_a_task_are_committed_when_idle() {
    let mut h = Harness::with_options(Options { idle_commit: Duration::from_secs(120) });
    let commits = git_log(&h.root).len();
    simulate_write(&mut h, "codex/characters/tobin.md", "changed", "Updated character tobin");
    h.server.tick(Instant::now() + Duration::from_secs(60));
    assert_eq!(git_log(&h.root).len(), commits, "not idle long enough");
    h.server.tick(Instant::now() + Duration::from_secs(121));
    let log = git_log(&h.root);
    assert_eq!(log.len(), commits + 1);
    assert_eq!(log[0].0, "test-client (agent)");
    assert!(log[0].3.starts_with("Updated character tobin\n"), "{}", log[0].3);

    // Writes before a task are committed on their own when it begins.
    simulate_write(&mut h, "codex/locations/port-calder.md", "changed", "Updated location port-calder");
    simulate_write(&mut h, "codex/characters/tobin.md", "again", "Updated character tobin");
    let begun = h.ok("begin_task", json!({ "title": "Next" }));
    assert!(begun.contains("earlier writes outside a task were committed"), "{begun}");
    assert!(git_log(&h.root)[0].3.starts_with("Updated location port-calder, and 1 more change\n"));

    // At the end of the session, what's left goes in with the task's title.
    simulate_write(&mut h, "codex/characters/tobin.md", "last", "Updated character tobin");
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
    fs::write(root.join("codex/characters/tobin.md"), "idle").unwrap();
    server.record_write([PathBuf::from("codex/characters/tobin.md")], "Updated character tobin".into());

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
