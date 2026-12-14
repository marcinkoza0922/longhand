//! Files Longhand generates for agents (`docs/design/agents/milestone-5.md`,
//! "Generated files"): `AGENTS.md` (how to work with the project), `CLAUDE.md`
//! (`@AGENTS.md`) and `.mcp.json` (registers `longhand mcp`).
//!
//! They are written when a project is created and checked whenever it
//! opens. A file is only written when its content changes, and the
//! writer's own text is kept: in `AGENTS.md` only the part between the
//! markers is Longhand's, `CLAUDE.md` is written only if missing, and
//! `.mcp.json` only gains a `longhand` server if it has none.

use std::fs;
use std::path::Path;

use crate::Problem;
use crate::fsutil::write_atomic;

pub const AGENTS_FILE: &str = "AGENTS.md";
pub const CLAUDE_FILE: &str = "CLAUDE.md";
pub const MCP_FILE: &str = ".mcp.json";

pub const BEGIN_MARKER: &str = "<!-- longhand:begin -->";
pub const END_MARKER: &str = "<!-- longhand:end -->";

/// Longhand's part of `AGENTS.md`, markers included.
pub const AGENTS_SECTION: &str = include_str!("defaults/agents.md");

const CLAUDE_TEXT: &str = "@AGENTS.md\n";

/// The name of Longhand's entry in `.mcp.json`'s `mcpServers`.
pub const MCP_SERVER_NAME: &str = "longhand";

/// A file's new text given its current text (`None`: missing), or `None`
/// if it needs no change; `Err` if Longhand can't safely change it.
type Update = fn(Option<&str>) -> Result<Option<String>, String>;

/// Bring the generated files in `root` up to date. Returns problems (a
/// file that couldn't be read or written, or that Longhand can't safely
/// change), which never stop a project from opening.
pub fn update_agent_files(root: &Path) -> Vec<Problem> {
    let mut problems = Vec::new();
    let files: [(&str, Update); 3] =
        [(AGENTS_FILE, updated_agents_md), (CLAUDE_FILE, updated_claude_md), (MCP_FILE, updated_mcp_json)];
    for (name, update) in files {
        let path = root.join(name);
        let existing = match fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                problems.push(Problem { path, message: e.to_string() });
                continue;
            }
        };
        match update(existing.as_deref()) {
            Ok(Some(text)) => {
                if let Err(e) = write_atomic(&path, text.as_bytes()) {
                    problems.push(Problem { path, message: e.to_string() });
                }
            }
            Ok(None) => {}
            Err(message) => problems.push(Problem { path, message }),
        }
    }
    problems
}

/// `AGENTS.md` with Longhand's part current, or `None` if it already is.
/// The writer's text outside the markers is kept; a file without markers
/// gets Longhand's part appended.
pub fn updated_agents_md(existing: Option<&str>) -> Result<Option<String>, String> {
    let Some(text) = existing else { return Ok(Some(AGENTS_SECTION.to_owned())) };
    let begin = text.find(BEGIN_MARKER);
    let end = text.find(END_MARKER);
    let incomplete = || {
        format!(
            "Longhand's part of {AGENTS_FILE} should be between {BEGIN_MARKER} and {END_MARKER}, \
             but the markers are incomplete; the file was left alone"
        )
    };
    let updated = match (begin, end) {
        (Some(begin), Some(end)) if begin < end => {
            let (Some(head), Some(tail)) = (text.get(..begin), text.get(end + END_MARKER.len()..)) else {
                return Err(incomplete());
            };
            // The section ends with a newline; take the file's along with it.
            let tail = tail.strip_prefix('\n').unwrap_or(tail);
            format!("{head}{AGENTS_SECTION}{tail}")
        }
        (None, None) => {
            let mut out = text.trim_end().to_owned();
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(AGENTS_SECTION);
            out
        }
        _ => return Err(incomplete()),
    };
    Ok((updated != text).then_some(updated))
}

/// `CLAUDE.md`, only if it doesn't exist.
pub fn updated_claude_md(existing: Option<&str>) -> Result<Option<String>, String> {
    Ok(existing.is_none().then(|| CLAUDE_TEXT.to_owned()))
}

/// `.mcp.json` with a `longhand` server added, or `None` if it has one.
/// Other entries are kept.
pub fn updated_mcp_json(existing: Option<&str>) -> Result<Option<String>, String> {
    let mut config = match existing {
        Some(text) if !text.trim().is_empty() => serde_json::from_str::<serde_json::Value>(text)
            .map_err(|e| format!("{MCP_FILE} isn't valid JSON ({e}); the longhand server wasn't added"))?,
        _ => serde_json::json!({}),
    };
    let not_an_object = || format!("{MCP_FILE} doesn't have the expected shape; the longhand server wasn't added");
    let servers = config
        .as_object_mut()
        .ok_or_else(not_an_object)?
        .entry("mcpServers")
        .or_insert_with(|| serde_json::json!({}))
        .as_object_mut()
        .ok_or_else(not_an_object)?;
    if servers.contains_key(MCP_SERVER_NAME) {
        return Ok(None);
    }
    servers.insert(MCP_SERVER_NAME.to_owned(), serde_json::json!({ "command": "longhand", "args": ["mcp"] }));
    let mut text = serde_json::to_string_pretty(&config).expect("JSON values serialize");
    text.push('\n');
    Ok(Some(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agents_md_keeps_the_writers_text() {
        let fresh = updated_agents_md(None).unwrap().unwrap();
        assert_eq!(fresh, AGENTS_SECTION);
        assert_eq!(updated_agents_md(Some(&fresh)).unwrap(), None, "current: nothing to write");

        let stale = format!("# My rules\n\nBe kind.\n\n{BEGIN_MARKER}\nold text\n{END_MARKER}\n\nMore of mine.\n");
        let updated = updated_agents_md(Some(&stale)).unwrap().unwrap();
        assert_eq!(updated, format!("# My rules\n\nBe kind.\n\n{AGENTS_SECTION}\nMore of mine.\n"));
        assert_eq!(updated_agents_md(Some(&updated)).unwrap(), None);

        let own = "# Mine only\n";
        let appended = updated_agents_md(Some(own)).unwrap().unwrap();
        assert_eq!(appended, format!("# Mine only\n\n{AGENTS_SECTION}"));
        assert_eq!(updated_agents_md(Some(&appended)).unwrap(), None);

        let broken = format!("{BEGIN_MARKER}\nno end\n");
        assert!(updated_agents_md(Some(&broken)).is_err());
    }

    #[test]
    fn agents_section_is_marked() {
        assert!(AGENTS_SECTION.starts_with(BEGIN_MARKER));
        assert!(AGENTS_SECTION.trim_end().ends_with(END_MARKER));
        assert!(AGENTS_SECTION.ends_with('\n'));
    }

    #[test]
    fn claude_md_only_when_missing() {
        assert_eq!(updated_claude_md(None).unwrap().as_deref(), Some("@AGENTS.md\n"));
        assert_eq!(updated_claude_md(Some("my own")).unwrap(), None);
    }

    #[test]
    fn mcp_json_gains_a_server() {
        let fresh = updated_mcp_json(None).unwrap().unwrap();
        let value: serde_json::Value = serde_json::from_str(&fresh).unwrap();
        assert_eq!(value["mcpServers"]["longhand"], serde_json::json!({"command": "longhand", "args": ["mcp"]}));
        assert_eq!(updated_mcp_json(Some(&fresh)).unwrap(), None);

        let other = r#"{"mcpServers": {"search": {"command": "search-mcp"}}, "extra": 1}"#;
        let added: serde_json::Value = serde_json::from_str(&updated_mcp_json(Some(other)).unwrap().unwrap()).unwrap();
        assert_eq!(added["mcpServers"]["search"]["command"], "search-mcp");
        assert_eq!(added["mcpServers"]["longhand"]["command"], "longhand");
        assert_eq!(added["extra"], 1);

        let mine = r#"{"mcpServers": {"longhand": {"command": "/opt/longhand/bin/longhand", "args": ["mcp"]}}}"#;
        assert_eq!(updated_mcp_json(Some(mine)).unwrap(), None, "the writer's own entry stays");
        assert!(updated_mcp_json(Some("{ not json")).is_err());
        assert!(updated_mcp_json(Some(r#"{"mcpServers": []}"#)).is_err());
    }

    #[test]
    fn writes_only_what_changed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(update_agent_files(root).is_empty());
        for name in [AGENTS_FILE, CLAUDE_FILE, MCP_FILE] {
            assert!(root.join(name).is_file(), "{name}");
        }
        fs::write(root.join(CLAUDE_FILE), "@AGENTS.md\n\nMy own notes.\n").unwrap();
        let before: Vec<_> = [AGENTS_FILE, CLAUDE_FILE, MCP_FILE]
            .iter()
            .map(|n| fs::metadata(root.join(n)).unwrap().modified().unwrap())
            .collect();
        assert!(update_agent_files(root).is_empty());
        let after: Vec<_> = [AGENTS_FILE, CLAUDE_FILE, MCP_FILE]
            .iter()
            .map(|n| fs::metadata(root.join(n)).unwrap().modified().unwrap())
            .collect();
        assert_eq!(before, after);
        assert_eq!(fs::read_to_string(root.join(CLAUDE_FILE)).unwrap(), "@AGENTS.md\n\nMy own notes.\n");
    }

    #[test]
    fn new_projects_have_them_committed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("novel");
        let project = crate::Project::create(&root, "Novel").unwrap();
        assert!(project.problems.is_empty(), "{:?}", project.problems);
        let mut vcs = crate::vcs::Vcs::open_or_init(&root).unwrap();
        let author = crate::vcs::Author { name: "W".into(), email: String::new() };
        let out = vcs.commit_all(None, &author, &Default::default()).unwrap();
        assert_eq!(out.commit, None, "the first commit has them: {:?}", out.summary);
        crate::Project::open(&root).unwrap();
        let out = vcs.commit_all(None, &author, &Default::default()).unwrap();
        assert_eq!(out.commit, None, "opening again changes nothing");
        assert!(fs::read_to_string(root.join(AGENTS_FILE)).unwrap().contains("Never edit the manuscript"));
    }
}
