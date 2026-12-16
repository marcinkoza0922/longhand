//! `mcp`: an agent's messages to `longhand mcp`, on a copy of the sample
//! project. No message may panic, break a file the project had, or touch
//! anything outside the project.

use std::fs;
use std::path::Path;

use longhand_core::Project;
use longhand_mcp::{Options, Server};
use serde_json::{Value, json};

use crate::input::Input;

/// At most this many messages a session: each can write files and commit.
const MESSAGES: usize = 6;

/// Input: a message per line: JSON-RPC as it is, or `tool {arguments}`,
/// short for a `tools/call`.
pub fn run(data: &[u8]) {
    let Some(text) = Input::new(data).text() else { return };
    let messages: Vec<String> = text.lines().take(MESSAGES).map(message).collect();
    // Cheap to check, dear to run: a project is made for each input.
    if !messages.iter().any(|m| serde_json::from_str::<Value>(m).is_ok()) {
        return;
    }
    let sandbox = tempfile::tempdir().expect("a temporary folder");
    let root = sandbox.path().join("project");
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../longhand-core/sample");
    Project::create(&root, "Harbour").expect("a new project");
    copy_dir(&sample, &root);
    let project = Project::open(&root).expect("the sample project opens");
    let problems = project.problems.len();

    let mut server = Server::new(project, Options::default()).expect("a server starts");
    for message in &messages {
        let Some(response) = server.handle_line(message) else { continue };
        assert!(serde_json::from_str::<Value>(&response).is_ok(), "a response is JSON: {response}");
        assert!(!response.contains("internal error in "), "a tool panicked: {response}");
    }
    server.finish();

    let outside: Vec<_> = fs::read_dir(sandbox.path()).expect("the sandbox").flatten().map(|e| e.file_name()).collect();
    assert_eq!(outside, ["project"], "the agent wrote outside the project");
    let project = Project::open(&root).expect("the project still opens");
    assert!(project.problems.len() <= problems, "the agent broke a file: {:?}", project.problems);
}

fn message(line: &str) -> String {
    match line.split_once(' ') {
        Some((tool, arguments)) if !line.starts_with(['{', '[']) => {
            let Ok(arguments) = serde_json::from_str::<Value>(arguments) else { return String::new() };
            let params = json!({ "name": tool, "arguments": arguments });
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params }).to_string()
        }
        _ => line.to_owned(),
    }
}

fn copy_dir(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).expect("the sample project").flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            fs::create_dir_all(&target).expect("a temporary folder is writable");
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("a temporary folder is writable");
        }
    }
}
