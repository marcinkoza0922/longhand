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

/// Where a push goes, including a configured push URL. Keep credentials
/// and query strings out of local backup records.
pub fn push_destination(root: &Path) -> Option<String> {
    let output = git(root, &["remote", "get-url", "--push", REMOTE]).ok()?;
    if !output.status.success() {
        return None;
    }
    let url = String::from_utf8_lossy(&output.stdout);
    let url = url.trim().split(['?', '#']).next()?;
    if let Some((scheme, address)) = url.split_once("://") {
        let address = address.rsplit_once('@').map_or(address, |(_, host)| host);
        Some(format!("{scheme}://{address}"))
    } else {
        Some(url.to_owned())
    }
}

/// Read the upstream updated by a successful push. HEAD may have
/// advanced again while the network operation was in flight.
pub fn pushed_commit(root: &Path) -> Option<String> {
    let output = git(root, &["rev-parse", "--verify", "@{upstream}"]).ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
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
    /// The remote has commits the project doesn't.
    Rejected(String),
    /// Anything else (authentication, network…), with git's message.
    Failed(String),
}

impl std::fmt::Display for PushError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoGit => write!(f, "Remotes need git, which isn't installed"),
            Self::NoRemote => write!(f, "No remote is set up"),
            Self::Rejected(_) => write!(f, "The remote has new work. Choose Check for changes."),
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
/// runs with no terminal (stdin closed, `GIT_TERMINAL_PROMPT=0`), and ssh
/// in batch mode (see [`ssh_command`]), so a missing credential, a key's
/// passphrase or an unknown host fails instead of waiting for input.
pub fn push(root: &Path) -> std::result::Result<(), PushError> {
    if !git_available() {
        return Err(PushError::NoGit);
    }
    if remote_url(root).ok().flatten().is_none() {
        return Err(PushError::NoRemote);
    }
    let output = network_command(root, &["push", "--porcelain", "--set-upstream", REMOTE, "HEAD"])
        .output()
        .map_err(|e| PushError::Failed(format!("couldn't run git: {e}")))?;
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

fn network_command(root: &Path, args: &[&str]) -> Command {
    let mut command = git_command(root, args);
    if let Some(ssh) = ssh_command(root) {
        command.env("GIT_SSH_COMMAND", ssh);
    }
    command
}

/// Plumbing for Check for changes, with the same non-interactive
/// credentials as Push. No checkout, hooks or working-tree filters.
pub(super) fn run(root: &Path, args: &[&str]) -> Result<String> {
    let output = if matches!(args.first(), Some(&"fetch" | &"ls-remote")) {
        network_command(root, args).output().map_err(vcs)?
    } else {
        git(root, args)?
    };
    if !output.status.success() {
        return Err(vcs(git_message(&output)));
    }
    String::from_utf8(output.stdout).map_err(vcs)
}

/// The ssh command for a push: ssh in batch mode, which never asks on the
/// terminal (ssh reads `/dev/tty`, not stdin, so closing stdin isn't
/// enough), with a time limit on connecting. `None` when the writer has
/// chosen an ssh command of their own (`GIT_SSH_COMMAND`, `GIT_SSH` or
/// `core.sshCommand`), which is left as it is.
fn ssh_command(root: &Path) -> Option<&'static str> {
    let set = |var: &str| std::env::var_os(var).is_some_and(|v| !v.is_empty());
    if set("GIT_SSH_COMMAND") || set("GIT_SSH") {
        return None;
    }
    let configured = git(root, &["config", "--get", "core.sshCommand"])
        .is_ok_and(|out| out.status.success() && !out.stdout.trim_ascii().is_empty());
    (!configured).then_some("ssh -o BatchMode=yes -o ConnectTimeout=30")
}

fn git_command(root: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    command.args(args).current_dir(root).env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null());
    command
}

fn git(root: &Path, args: &[&str]) -> Result<Output> {
    git_command(root, args)
        .output()
        .map_err(|e| Error::Vcs(format!("couldn't run git: {e}")))
}

/// git's error message: stderr, else stdout, trimmed.
fn git_message(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    if stderr.is_empty() { String::from_utf8_lossy(&output.stdout).trim().to_owned() } else { stderr }
}
