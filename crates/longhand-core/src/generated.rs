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

use crate::fsutil::{checked_path, read_optional, read_to_string, write_checked};
use crate::{Error, Problem, Project};

mod setup;
pub use setup::{AgentSetup, Client};

pub const AGENTS_FILE: &str = "AGENTS.md";
pub const CLAUDE_FILE: &str = "CLAUDE.md";
pub const MCP_FILE: &str = ".mcp.json";
pub const MANUSCRIPT_GUIDELINES_DIR: &str = "editorial/manuscripts";

pub const BEGIN_MARKER: &str = "<!-- longhand:begin -->";
pub const END_MARKER: &str = "<!-- longhand:end -->";

/// Longhand's part of `AGENTS.md`, markers included.
pub const AGENTS_SECTION: &str = include_str!("defaults/agents.md");

const CLAUDE_TEXT: &str = "@AGENTS.md\n";
pub const MCP_SERVER_NAME: &str = "longhand";

/// Bring the generated files in `root` up to date. Problems never stop
/// the project opening.
pub fn update_agent_files(root: &Path) -> Vec<Problem> {
    let mut problems = update_client_files(root);
    if let Err(error) = refresh_agents(root) {
        problems.push(Problem { path: root.join(AGENTS_FILE), message: error.to_string() });
    }
    problems
}

pub(crate) fn update_client_files(root: &Path) -> Vec<Problem> {
    let mut problems = Vec::new();
    for name in [CLAUDE_FILE, MCP_FILE] {
        let path = root.join(name);
        let existing = match read_optional(root, name) {
            Ok(text) => text,
            Err(e) => {
                problems.push(Problem { path, message: e.to_string() });
                continue;
            }
        };
        let update = if name == CLAUDE_FILE { updated_claude_md } else { updated_mcp_json };
        match update(existing.as_deref()) {
            Ok(Some(text)) => {
                if let Err(e) = write_checked(&path, existing.as_deref(), &text) {
                    problems.push(Problem { path, message: e.to_string() });
                }
            }
            Ok(None) => {}
            Err(message) => problems.push(Problem { path, message }),
        }
    }
    problems
}

pub(crate) fn refresh_agents(root: &Path) -> crate::Result<bool> {
    refresh_agents_with_guidelines(root, "")
}

pub(crate) fn refresh_agents_with_guidelines(
    root: &Path,
    manuscript_guidelines: &str,
) -> crate::Result<bool> {
    let before = read_optional(root, AGENTS_FILE)?;
    let block = guidance_block(manuscript_guidelines);
    let Some(text) = update_section(before.as_deref(), &block).map_err(Error::Invalid)? else { return Ok(false) };
    write_checked(&root.join(AGENTS_FILE), before.as_deref(), &text)?;
    Ok(true)
}

fn guidance_block(guidelines: &str) -> String {
    AGENTS_SECTION.replace("## Layout", &format!("{guidelines}## Layout"))
}

#[derive(Debug, PartialEq, Eq)]
struct Change {
    name: String,
    before: Option<String>,
    after: Option<String>,
}

impl Change {
    fn apply(&self, root: &Path) -> crate::Result<()> {
        let path = root.join(&self.name);
        if read_optional(root, &self.name)? != self.before {
            return Err(Error::ChangedOnDisk(path));
        }
        match &self.after {
            Some(text) => write_checked(&path, self.before.as_deref(), text),
            None => fs::remove_file(&path).map_err(|e| Error::io(path, e)),
        }
    }
}

impl Project {
    /// Sync `editorial/manuscripts/<book-id>.md` (for multi-book projects) and
    /// refresh `AGENTS.md` with the current manuscript guidelines.
    pub fn refresh_guidance(&mut self) -> crate::Result<bool> {
        let path = self.root().join(AGENTS_FILE);
        let directory = self.root().join(MANUSCRIPT_GUIDELINES_DIR);
        self.problems.retain(|p| p.path != path && p.path != directory);
        let guidelines = match sync_manuscript_guidelines(self) {
            Ok(text) => text,
            Err(error) => {
                self.problems.push(Problem {
                    path: directory,
                    message: error.to_string(),
                });
                return Err(error);
            }
        };
        let result = refresh_agents_with_guidelines(self.root(), &guidelines);
        if let Err(error) = &result {
            self.problems.push(Problem { path, message: error.to_string() });
        }
        result
    }
}

/// Render the same instructions for generated files and connected agents.
pub fn guidelines(project: &Project, book: Option<&crate::Slug>) -> String {
    let mut body = crate::manifest::render_guidelines(&project.effective_style(book), &project.effective_agent(book));
    if let Some(stage) = project.explicit_stage(book) {
        if !body.is_empty() {
            body.push('\n');
        }
        body.push_str(&format!("Stage: {}. {}\n", stage.label(), stage.guidance()));
    }
    body
}

const GUIDELINE_MARKER: &str = "<!-- Longhand generates this file from Manuscript settings. -->";

fn plan_pruning(root: &Path, keep: &std::collections::BTreeSet<String>, changes: &mut Vec<Change>) -> crate::Result<()> {
    let dir = match checked_path(root, MANUSCRIPT_GUIDELINES_DIR) {
        Ok(dir) => dir,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(Error::io(&dir, e)),
    };
    for entry in entries {
        let entry = entry.map_err(|e| Error::io(&dir, e))?;
        let name = entry.file_name();
        if !name.to_str().is_some_and(|n| n.ends_with(".md") && !keep.contains(n)) { continue; }
        if !entry.file_type().map_err(|e| Error::io(entry.path(), e))?.is_file() {
            continue;
        }
        let path = entry.path();
        let bytes = fs::read(&path).map_err(|e| Error::io(&path, e))?;
        if bytes.starts_with(GUIDELINE_MARKER.as_bytes()) {
            let name = format!("{MANUSCRIPT_GUIDELINES_DIR}/{}", name.to_string_lossy());
            let before = String::from_utf8(bytes).map_err(|e| Error::parse(&path, e))?;
            changes.push(Change { name, before: Some(before), after: None });
        }
    }
    // Reading the directory again at apply time can yield a different order.
    changes.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(())
}

fn sync_manuscript_guidelines(project: &Project) -> crate::Result<String> {
    let mut changes = Vec::new();
    let body = plan_guidelines(project, &mut changes)?;
    for change in changes {
        change.apply(project.root())?;
    }
    Ok(body)
}

/// Build the `## Manuscript guidelines` section for `AGENTS.md`.
///
/// For single-manuscript projects, the resolved style summary, auto-derived
/// narration/tense rules, enabled prebaked guidelines, and custom instructions
/// are inlined directly in `AGENTS.md`.
///
/// For multi-manuscript projects (2+ books), each manuscript's resolved
/// guidelines are written to `editorial/manuscripts/<book-id>.md` (pruning
/// stale files), and `AGENTS.md` gets a compact one-line-per-book index.
fn plan_guidelines(project: &Project, changes: &mut Vec<Change>) -> crate::Result<String> {
    let root = project.root();
    let books: Vec<_> = project.manuscripts().collect();
    if books.len() < 2 {
        plan_pruning(root, &Default::default(), changes)?;
        let single_id = books.first().map(|b| &b.id);
        let body = guidelines(project, single_id);
        if body.is_empty() {
            return Ok(String::new());
        }
        return Ok(format!("## Manuscript guidelines\n\n{body}\n"));
    }

    let mut keep = std::collections::BTreeSet::new();
    let mut index = String::new();
    for book in &books {
        let style = project.effective_style(Some(&book.id));
        let body = guidelines(project, Some(&book.id));
        if body.is_empty() {
            continue;
        }
        let filename = format!("{}.md", book.id);
        keep.insert(filename.clone());
        let relative = format!("{MANUSCRIPT_GUIDELINES_DIR}/{filename}");
        let content = format!(
            "{GUIDELINE_MARKER}\n\n# {}\n\n{body}",
            book.title
        );
        let before = read_optional(root, &relative)?;
        if before.as_deref().is_some_and(|text| !text.starts_with(GUIDELINE_MARKER)) {
            return Err(Error::Invalid(format!("Keep your file at {relative}. Move it to another name to generate manuscript guidance.")));
        }
        if before.as_deref() != Some(content.as_str()) {
            changes.push(Change { name: relative.clone(), before, after: Some(content) });
        }
        let summary = style.summary();
        let detail = if summary.is_empty() {
            String::new()
        } else {
            format!(" ({summary})")
        };
        index.push_str(&format!("- `{}` — {}{detail}: `{relative}`\n", book.id, book.title));
    }

    plan_pruning(root, &keep, changes)?;

    if index.is_empty() {
        Ok(String::new())
    } else {
        Ok(format!(
            "## Manuscript guidelines\n\nRead the file for the manuscript you are working on:\n\n{index}\n"
        ))
    }
}

/// Read the raw text of `AGENTS.md`, if present.
pub fn read_agents_md(root: &Path) -> crate::Result<Option<String>> {
    let path = match checked_path(root, AGENTS_FILE) {
        Ok(p) => p,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    read_to_string(&path).map(Some)
}

/// The byte-exact regions of an existing file. The line ending after
/// the end marker is the writer's, even if it is absent or CRLF.
pub fn regions(text: &str) -> Result<(&str, &str, &str), String> {
    let invalid = || format!(
        "{AGENTS_FILE} needs exactly one {BEGIN_MARKER} followed by one {END_MARKER}. \
         Check for missing, duplicate or reversed markers. The file was left alone."
    );
    if text.matches(BEGIN_MARKER).count() != 1 || text.matches(END_MARKER).count() != 1 {
        return Err(invalid());
    }
    let (head, rest) = text.split_once(BEGIN_MARKER).ok_or_else(invalid)?;
    let (_, tail) = rest.split_once(END_MARKER).ok_or_else(invalid)?;
    let block = text.strip_prefix(head).and_then(|s| s.strip_suffix(tail)).ok_or_else(invalid)?;
    Ok((head, block, tail))
}

pub fn updated_agents_md(existing: Option<&str>) -> Result<Option<String>, String> {
    update_section(existing, AGENTS_SECTION)
}

fn update_section(existing: Option<&str>, block: &str) -> Result<Option<String>, String> {
    let Some(text) = existing else { return Ok(Some(block.to_owned())) };
    let updated = if !text.contains(BEGIN_MARKER) && !text.contains(END_MARKER) {
        let separator = if text.is_empty() || text.ends_with("\n\n") { "" }
            else if text.ends_with('\n') { "\n" } else { "\n\n" };
        format!("{text}{separator}{block}")
    } else {
        let (head, _, tail) = regions(text)?;
        format!("{head}{}{tail}", block.trim_end())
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
    setup::servers::merge(Client::Claude, existing).map_err(|error| format!("{MCP_FILE} was left alone. {error}"))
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
        let project = Project::create(&root, "Novel").unwrap();
        assert!(project.problems.is_empty(), "{:?}", project.problems);
        let mut vcs = crate::vcs::Vcs::open_or_init(&root).unwrap();
        let author = crate::vcs::Author { name: "W".into(), email: String::new() };
        let out = vcs.commit_all(None, &author, &Default::default()).unwrap();
        assert_eq!(out.commit, None, "the first commit has them: {:?}", out.summary);
        Project::open(&root).unwrap();
        let out = vcs.commit_all(None, &author, &Default::default()).unwrap();
        assert_eq!(out.commit, None, "opening again changes nothing");
        assert!(fs::read_to_string(root.join(AGENTS_FILE)).unwrap().contains("Never edit the manuscript"));
    }
}
