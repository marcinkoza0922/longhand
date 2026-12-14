//! Remotes (`docs/design/version-control/milestone-9.md#remotes`): the
//! project's `origin`, and pushing to it.
//!
//! Setting the remote and pushing run the system `git` binary, so push uses
//! the writer's own SSH config, agent and credential helpers; Longhand has no
//! authentication code of its own. Reading the remote's URL goes through
//! `gix`. All of these are free functions over the project root, so a push
//! can run on a background thread without holding the lock commits take.

use std::path::Path;
use std::process::{Command, Output, Stdio};

use super::vcs;
use crate::{Error, Result};

/// The remote Longhand pushes to.
pub const REMOTE: &str = "origin";

/// Whether `git` can be run.
pub fn git_available() -> bool {
    Command::new("git")
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// The URL of the project's `origin`, if it has one.
pub fn remote_url(root: &Path) -> Result<Option<String>> {
    let repo = gix::open(root).map_err(vcs)?;
    let url = repo.config_snapshot().string(format!("remote.{REMOTE}.url").as_str()).map(|url| url.to_string());
    Ok(url.filter(|url| !url.trim().is_empty()))
}

/// Set the project's `origin` to `url`, or remove it with `None` (or an
/// empty URL). Runs `git remote`.
pub fn set_remote_url(root: &Path, url: Option<&str>) -> Result<()> {
    let url = url.map(str::trim).filter(|url| !url.is_empty());
    let current = remote_url(root)?;
    let args: Vec<&str> = match (current.as_deref(), url) {
        (None, None) => return Ok(()),
        (Some(old), Some(new)) if old == new => return Ok(()),
        (None, Some(new)) => vec!["remote", "add", REMOTE, new],
        (Some(_), Some(new)) => vec!["remote", "set-url", REMOTE, new],
        (Some(_), None) => vec!["remote", "remove", REMOTE],
    };
    let output = git(root, &args)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(Error::Vcs(git_message(&output)))
    }
}

/// Why a push failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushError {
    /// `git` isn't installed.
    NoGit,
    /// The project has no `origin`.
    NoRemote,
    /// The remote has commits the project doesn't; Longhand doesn't fetch
    /// or merge them.
    Rejected(String),
    /// Anything else (authentication, network…), with git's message.
    Failed(String),
}

impl std::fmt::Display for PushError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoGit => write!(f, "Remotes need git, which isn't installed"),
            Self::NoRemote => write!(f, "No remote is set up"),
            Self::Rejected(_) => write!(f, "The remote has changes this project doesn't have; use git to pull them"),
            Self::Failed(message) => write!(f, "{}", message.lines().last().unwrap_or("git push failed")),
        }
    }
}

impl PushError {
    /// git's whole message, if there is one.
    pub fn details(&self) -> Option<&str> {
        match self {
            Self::Rejected(message) | Self::Failed(message) => Some(message),
            Self::NoGit | Self::NoRemote => None,
        }
    }
}

/// Push the current branch to `origin`, setting it as the upstream. git
/// runs with no terminal (stdin closed, `GIT_TERMINAL_PROMPT=0`), so a
/// missing credential fails instead of waiting for input.
pub fn push(root: &Path) -> std::result::Result<(), PushError> {
    if !git_available() {
        return Err(PushError::NoGit);
    }
    if remote_url(root).ok().flatten().is_none() {
        return Err(PushError::NoRemote);
    }
    let output = git(root, &["push", "--porcelain", "--set-upstream", REMOTE, "HEAD"])
        .map_err(|e| PushError::Failed(e.to_string()))?;
    if output.status.success() {
        return Ok(());
    }
    let message = git_message(&output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    // `--porcelain` marks a rejected ref with `!` and says why in brackets.
    let rejected = stdout
        .lines()
        .any(|line| line.starts_with('!') && (line.contains("non-fast-forward") || line.contains("fetch first")));
    Err(if rejected { PushError::Rejected(message) } else { PushError::Failed(message) })
}

fn git(root: &Path, args: &[&str]) -> Result<Output> {
    Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Error::Vcs(format!("couldn't run git: {e}")))
}

/// git's error message: stderr, else stdout, trimmed.
fn git_message(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if stderr.is_empty() { String::from_utf8_lossy(&output.stdout).trim().to_owned() } else { stderr }
}
