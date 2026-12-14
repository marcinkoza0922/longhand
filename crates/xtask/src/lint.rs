//! `cargo xtask lint`: check the repository against the size and structure
//! rules in `AGENTS.md` ("Size and structure").
//!
//! The files checked are those git knows: tracked, plus untracked ones that
//! aren't ignored (`git ls-files --cached --others --exclude-standard`), so
//! a new doc is checked before it is committed. `target/` is ignored by git,
//! and `vendor/` is never looked at. The checks ([`checks`]):
//!
//! - every `.rs` file under `crates/` is at most 500 lines and starts with
//!   a `//!` doc;
//! - every doc (`docs/**/*.md`, `.claude/skills/**/*.md`, `AGENTS.md`) is at
//!   most 3,000 words, with a warning above 2,000; manual chapters
//!   (`crates/longhand/manual/`) above 2,000 are reported as info. Words are
//!   counted as `wc -w` counts them, outside fenced code blocks
//!   ([`markdown::word_count`]);
//! - every directory under `docs/` has a `README.md` linking each file and
//!   subdirectory in it;
//! - every relative link in the docs, the manual and the root `README.md`
//!   resolves to a file or directory, and its `#anchor` to a heading of the
//!   target (GitHub's anchors, [`markdown::slug`]);
//! - every `docs/….md` or `docs/….md#anchor` mentioned in `.rs` and `.toml`
//!   files and in those Markdown files resolves the same way, unless
//!   ` (new)` follows it. The lint's own sources are left out: their tests
//!   are made of mentions that don't resolve.
//!
//! Exceptions are in the allowlist ([`allow`]). Output is one line per
//! problem, `path:line: severity: message`, then a summary; the command
//! fails if there are errors (or warnings, with `--warnings-as-errors`).

mod allow;
mod checks;
mod markdown;

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Result, workspace_root};

pub use allow::Allowlist;

const USAGE: &str = "usage: cargo xtask lint [--warnings-as-errors]";

pub fn run(args: &[String]) -> Result<()> {
    let mut warnings_as_errors = false;
    for arg in args {
        match arg.as_str() {
            "--warnings-as-errors" => warnings_as_errors = true,
            _ => return Err(format!("unknown argument {arg:?}\n{USAGE}").into()),
        }
    }
    let report = check(&workspace_root())?;
    for problem in &report.problems {
        println!("{problem}");
    }
    println!("{}", report.summary());
    let failing = report.count(Severity::Error) + if warnings_as_errors { report.count(Severity::Warning) } else { 0 };
    if failing > 0 { Err("lint failed".into()) } else { Ok(()) }
}

/// Check the repository at `root`.
pub fn check(root: &Path) -> Result<Report> {
    let allow_text = std::fs::read_to_string(root.join(allow::PATH)).unwrap_or_default();
    let allow = Allowlist::parse(&allow_text)?;
    let repo = Repo::open(root)?;
    let mut problems = checks::all(&repo, &allow);
    problems.sort_by(|a, b| (a.severity, &a.path, a.line).cmp(&(b.severity, &b.path, b.line)));
    Ok(Report { problems, temporary: allow.temporary.len() })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, PartialEq)]
pub struct Problem {
    pub severity: Severity,
    /// Relative to the workspace root, with `/`.
    pub path: String,
    /// 1-based.
    pub line: usize,
    pub message: String,
}

impl Problem {
    fn new(severity: Severity, path: &str, line: usize, message: impl Into<String>) -> Self {
        Self { severity, path: path.to_owned(), line, message: message.into() }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        write!(f, "{}:{}: {severity}: {}", self.path, self.line, self.message)
    }
}

pub struct Report {
    pub problems: Vec<Problem>,
    /// How many `.rs` files are still on the allowlist's temporary list.
    pub temporary: usize,
}

impl Report {
    pub fn count(&self, severity: Severity) -> usize {
        self.problems.iter().filter(|p| p.severity == severity).count()
    }

    fn summary(&self) -> String {
        let mut line = format!(
            "lint: {} errors, {} warnings, {} infos",
            self.count(Severity::Error),
            self.count(Severity::Warning),
            self.count(Severity::Info)
        );
        if self.temporary > 0 {
            line += &format!("; {} .rs files still on the temporary list in {}", self.temporary, allow::PATH);
        }
        line
    }
}

/// The repository as the lint sees it: the files git knows (that exist),
/// read on demand and cached.
pub struct Repo {
    root: PathBuf,
    files: BTreeSet<String>,
    texts: std::cell::RefCell<HashMap<String, Option<std::rc::Rc<str>>>>,
}

impl Repo {
    fn open(root: &Path) -> Result<Self> {
        let output = Command::new("git")
            .args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"])
            .current_dir(root)
            .output()?;
        if !output.status.success() {
            return Err(format!("git ls-files failed: {}", String::from_utf8_lossy(&output.stderr)).into());
        }
        let files = String::from_utf8(output.stdout)?
            .split('\0')
            .filter(|p| !p.is_empty() && !p.starts_with("vendor/") && !p.starts_with("target/"))
            .filter(|p| root.join(p).is_file())
            .map(str::to_owned)
            .collect();
        Ok(Self::new(root, files))
    }

    fn new(root: &Path, files: BTreeSet<String>) -> Self {
        Self { root: root.to_owned(), files, texts: Default::default() }
    }

    /// The files, relative to the root.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(String::as_str)
    }

    pub fn is_file(&self, path: &str) -> bool {
        self.files.contains(path)
    }

    /// Whether `path` is a directory holding some file (`""` is the root).
    pub fn is_dir(&self, path: &str) -> bool {
        let prefix = format!("{}/", path.trim_end_matches('/'));
        path.is_empty() || self.files.range(prefix.clone()..).next().is_some_and(|f| f.starts_with(&prefix))
    }

    /// A file's text, or `None` if it can't be read as UTF-8.
    pub fn text(&self, path: &str) -> Option<std::rc::Rc<str>> {
        let mut texts = self.texts.borrow_mut();
        texts
            .entry(path.to_owned())
            .or_insert_with(|| std::fs::read_to_string(self.root.join(path)).ok().map(Into::into))
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The repository itself keeps the rules: `cargo nextest` fails when it doesn't.
    #[test]
    fn the_repository_passes() {
        let report = check(&workspace_root()).unwrap();
        let errors: Vec<String> =
            report.problems.iter().filter(|p| p.severity == Severity::Error).map(|p| p.to_string()).collect();
        assert!(errors.is_empty(), "cargo xtask lint finds errors:\n{}", errors.join("\n"));
    }

    #[test]
    fn problems_print_as_path_line_message() {
        let problem = Problem::new(Severity::Warning, "docs/a.md", 1, "2,100 words");
        assert_eq!(problem.to_string(), "docs/a.md:1: warning: 2,100 words");
    }
}
