//! `longhand mcp`: an MCP server over stdio that gives agents access
//! to a project, with the rules of `docs/design/agents/README.md`. No
//! GUI dependencies; the `longhand` binary hands over to [`main`] before
//! starting the GUI.
//!
//! The protocol is written by hand: newline-delimited JSON-RPC 2.0 on
//! `serde_json`, with tools and prompts. [`Server`] handles one message at a time and
//! owns the project; [`serve`] runs it over a reader and a writer, with the
//! idle commit timer in the same loop.

// Tests may slice strings, cast with `as` and match with `_`: a panic or a
// wrong value there is a failed test. Non-test code is still checked, in the
// build without `cfg(test)`. (clippy.toml exempts tests from the rest.)
#![cfg_attr(
    test,
    allow(
        clippy::string_slice,
        clippy::as_conversions,
        clippy::wildcard_enum_match_arm,
        reason = "a panic or a wrong value in a test is a failed test"
    )
)]

// Stdout is the protocol channel: a stray `println!` would corrupt it.
#![warn(clippy::print_stdout)]

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use longhand_core::Project;
use longhand_core::manifest::MANIFEST_FILE;

mod findings;
mod locations;
mod prompts;
mod read;
mod rpc;
mod search;
mod server;
mod story;
#[cfg(test)]
mod tests;
mod tools;
mod world;
mod write;

pub use server::{Options, Server};

/// Run the server for the project at `project` (or the current directory,
/// or the nearest folder above it holding a `longhand.toml`), reading
/// requests from stdin and writing responses to stdout until stdin closes.
/// Logs go to stderr.
pub fn main(project: Option<PathBuf>) -> anyhow::Result<()> {
    let root = match project {
        Some(path) => path,
        None => {
            let cwd = std::env::current_dir().context("can't read the current directory")?;
            find_project(&cwd).with_context(|| {
                format!("no Longhand project (longhand.toml) in {} or above it; pass --project PATH", cwd.display())
            })?
        }
    };
    let project = Project::open(&root).with_context(|| format!("can't open the project at {}", root.display()))?;
    for problem in &project.problems {
        log(&format!("{}: {}", problem.path.display(), problem.message));
    }
    log(&format!("serving {} ({})", project.title(), project.root().display()));
    let mut server = Server::new(project, Options::default())?;
    serve(std::io::BufReader::new(std::io::stdin()), std::io::stdout(), &mut server)?;
    Ok(())
}

/// The nearest folder at or above `start` that holds a `longhand.toml`.
pub fn find_project(start: &Path) -> Option<PathBuf> {
    start.ancestors().find(|dir| dir.join(MANIFEST_FILE).is_file()).map(Path::to_path_buf)
}

/// Serve messages from `input`, one JSON-RPC message per line, writing a
/// line to `output` for each response, until `input` ends. Agent writes
/// made outside a task are committed after the idle delay
/// ([`Options::idle_commit`]); whatever is left is committed when `input`
/// ends.
pub fn serve(input: impl BufRead + Send + 'static, mut output: impl Write, server: &mut Server) -> std::io::Result<()> {
    // Lines arrive on a channel so the loop can wake for the idle timer
    // while no message is coming; only this thread touches the server.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in input.lines() {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let tick = (server.options().idle_commit / 4).clamp(Duration::from_millis(5), Duration::from_secs(1));
    let result = loop {
        match rx.recv_timeout(tick) {
            Ok(Ok(line)) => {
                if let Some(response) = server.handle_line(&line)
                    && let Err(e) = writeln!(output, "{response}").and_then(|()| output.flush())
                {
                    break Err(e);
                }
            }
            Ok(Err(e)) => break Err(e),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break Ok(()),
        }
        server.tick(Instant::now());
    };
    server.finish();
    result
}

/// A line on stderr; stdout carries only protocol messages.
pub(crate) fn log(message: &str) {
    eprintln!("longhand mcp: {message}");
}
