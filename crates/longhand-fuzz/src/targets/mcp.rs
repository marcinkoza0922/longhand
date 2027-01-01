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
    session(data, |_, _| {});
}

fn session(data: &[u8], mut inspect: impl FnMut(&str, &Value)) {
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
        let response: Value = serde_json::from_str(&response).expect("a response is JSON");
        let messages = response.as_array().map_or(std::slice::from_ref(&response), Vec::as_slice);
        for reply in messages {
            // An echoed argument or a search hit can contain the same words.
            if reply.pointer("/result/isError").and_then(Value::as_bool) == Some(true) {
                let detail = reply.pointer("/result/content/0/text").and_then(Value::as_str).unwrap_or_default();
                assert!(!detail.starts_with("internal error in "), "a tool panicked: {detail}");
            }
            inspect(message, reply);
        }
    }
    server.finish();

    let outside: Vec<_> = fs::read_dir(sandbox.path()).expect("the sandbox").flatten().map(|e| e.file_name()).collect();
    assert_eq!(outside, ["project"], "the agent wrote outside the project");
    let project = Project::open(&root).expect("the project still opens");
    assert!(project.problems.len() <= problems, "the agent broke a file: {:?}", project.problems);
}

#[test]
fn seed_calls_succeed_and_the_dictionary_covers_the_catalogue() {
    let mut errors = Vec::new();
    let mut catalogue_size = 0;
    for seed in crate::seeds::mcp() {
        let text = std::str::from_utf8(&seed).unwrap();
        let expected = text.lines().count();
        assert!((1..=MESSAGES).contains(&expected));
        let mut replies = 0;
        session(&seed, |message, reply| {
            replies += 1;
            if reply.get("error").is_some() || reply.pointer("/result/isError") == Some(&Value::Bool(true)) {
                errors.push(format!("{message}: {reply}"));
            }
            if let Some(tools) = reply.pointer("/result/tools").and_then(Value::as_array) {
                catalogue_size += tools.len();
                for tool in tools {
                    let name = tool["name"].as_str().unwrap();
                    assert!(crate::seeds::MCP.contains(&name), "missing tool {name}");
                }
            }
        });
        assert_eq!(replies, expected, "expected one reply per seed request:\n{text}");
    }
    assert!(catalogue_size > 0, "a tools/list seed must return tools");
    assert!(errors.is_empty(), "{}", errors.join("\n"));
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
