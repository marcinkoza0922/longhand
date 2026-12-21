//! Writer-owned editorial guidance, in the project but outside the book.
//! Files are optional, loaded on demand and compared against the version
//! the writer saw before each save. MCP only uses the reads.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::fsutil::{checked_path, read_to_string, write_atomic, write_checked};
use crate::{Error, Problem, Project, Result, Slug, frontmatter, generated};

mod review;
pub use review::{Attribution, Brief, Evidence};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Guide {
    Style,
    Standing,
    Agents,
}

impl Guide {
    pub fn path(self) -> &'static str {
        match self {
            Self::Style => "editorial/style.md",
            Self::Standing => "editorial/instructions.md",
            Self::Agents => generated::AGENTS_FILE,
        }
    }

    pub fn read(self, root: &Path) -> Result<Option<String>> {
        read_optional(root, self.path())
    }

    /// Only the regions outside both markers are editable. Reject even
    /// an otherwise valid paste that adds a second marker.
    pub fn save(self, root: &Path, before: Option<&str>, text: &str) -> Result<()> {
        let path = root.join(self.path());
        if self.read(root)?.as_deref() != before {
            return Err(Error::ChangedOnDisk(path));
        }
        if self == Self::Agents {
            let (_, block, _) = generated::regions(text).map_err(Error::Invalid)?;
            let (_, original, _) = generated::regions(before.unwrap_or_default()).map_err(Error::Invalid)?;
            if block != original {
                return Err(Error::Invalid("Edit only the text outside Longhand’s markers.".into()));
            }
        }
        if before != Some(text) {
            write_checked(&path, before, text)?;
        }
        Ok(())
    }
}

/// Share only the style sheet. A copy must never overwrite a project file.
pub fn copy_style_sheet(root: &Path, destination: &Path, text: &str) -> Result<()> {
    let parent = destination.parent().ok_or_else(|| Error::Invalid("Choose a file for the copy.".into()))?;
    let folder = fs::canonicalize(parent).map_err(|e| Error::io(parent, e))?;
    if let Ok(relative) = folder.strip_prefix(fs::canonicalize(root).map_err(|e| Error::io(root, e))?)
        && !relative.starts_with("exports") {
        return Err(Error::Invalid("Save the copy in exports or outside the project.".into()));
    }
    write_atomic(destination, text.as_bytes())
}

pub(crate) fn read_optional(root: &Path, relative: &str) -> Result<Option<String>> {
    match checked_path(root, relative) {
        Ok(path) => read_to_string(&path).map(Some),
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub const CHECKS: &str = "editorial/checks";

/// One check, with the instructions left in the original Markdown file.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Check {
    pub id: Slug,
    pub name: String,
    pub enabled: bool,
    #[serde(flatten)]
    extra: serde_json::Map<String, serde_json::Value>,
    #[serde(skip)]
    pub text: String,
}

impl Check {
    pub fn parse(text: &str) -> Result<Self> {
        let parts = frontmatter::split(text);
        let header = parts.yaml.ok_or_else(|| Error::Invalid("Missing check header.".into()))?;
        let mut check: Self = serde_saphyr::from_str(header).map_err(|e| Error::Invalid(e.to_string()))?;
        if check.name.trim().is_empty() || check.name.contains(['\r', '\n', '<', '>']) || parts.body.trim().is_empty() {
            return Err(Error::Invalid("Give the check a plain, single-line name and instructions.".into()));
        }
        check.text = text.to_owned();
        Ok(check)
    }

    fn read(root: &Path, filename: &str) -> Result<Self> {
        let path = checked_path(root, &format!("{CHECKS}/{filename}"))?;
        let check = Self::parse(&read_to_string(&path)?)?;
        if format!("{}.md", check.id) != filename {
            return Err(Error::Invalid("The check ID must match the file name.".into()));
        }
        Ok(check)
    }

    pub fn instructions(&self) -> &str {
        frontmatter::split(&self.text).body
    }
}

/// Read only regular Markdown files. A broken check contributes no entry.
pub(crate) fn checks(root: &Path, problems: &mut Vec<Problem>) -> BTreeMap<Slug, Check> {
    let mut checks = BTreeMap::new();
    let dir = root.join(CHECKS);
    let files = checked_path(root, CHECKS)
        .and_then(|p| fs::read_dir(&p).map_err(|e| Error::io(p, e)));
    let files = match files {
        Ok(files) => files,
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => return checks,
        Err(error) => {
            problems.push(Problem { path: dir, message: error.to_string() });
            return checks;
        }
    };
    for item in files {
        let entry = match item {
            Ok(entry) => entry,
            Err(error) => {
                problems.push(Problem { path: dir.clone(), message: error.to_string() });
                continue;
            }
        };
        let file = entry.file_name();
        let Some(name) = file.to_str().filter(|n| !n.starts_with('.') && n.ends_with(".md")) else { continue };
        match Check::read(root, name) {
            Ok(check) => { checks.insert(check.id.clone(), check); }
            Err(error) => problems.push(Problem { path: entry.path(), message: error.to_string() }),
        }
    }
    checks
}

pub(crate) fn index(checks: &BTreeMap<Slug, Check>) -> String {
    let mut out = String::new();
    for (id, check) in checks.iter().filter(|(_, c)| c.enabled) {
        if out.is_empty() {
            out.push_str("Available checks by ID and name. Use `editorial_review(checks, scope)` with the requested IDs and scope.\n\n");
        }
        out.push_str(&format!("- `{id}` — {}\n", check.name));
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

impl Project {
    pub fn editorial_checks(&self) -> &BTreeMap<Slug, Check> {
        &self.checks
    }

    /// Explicit refresh from the app (also at project open).
    pub fn refresh_guidance(&mut self) -> Result<bool> {
        self.load_checks();
        self.rebuild_guidance()
    }

    pub(crate) fn follow_checks(&mut self) -> bool {
        let before = index(&self.checks);
        if !self.load_checks() {
            return false;
        }
        if before != index(&self.checks) {
            // Errors are kept in problems and available to retry from Editorial.
            self.rebuild_guidance().ok();
        }
        true
    }

    fn load_checks(&mut self) -> bool {
        let dir = self.root().join(CHECKS);
        self.problems.retain(|p| !p.path.starts_with(&dir));
        let mut problems = Vec::new();
        let loaded = checks(self.root(), &mut problems);
        self.problems.extend(problems);
        let changed = loaded != self.checks;
        self.checks = loaded;
        changed
    }

    fn rebuild_guidance(&mut self) -> Result<bool> {
        let path = self.root().join(generated::AGENTS_FILE);
        self.problems.retain(|p| p.path != path);
        let result = generated::refresh_agents(self.root(), &index(&self.checks));
        if let Err(error) = &result {
            self.problems.push(Problem { path, message: error.to_string() });
        }
        result
    }
}

#[cfg(test)]
mod tests;
