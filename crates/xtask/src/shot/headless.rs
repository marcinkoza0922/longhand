//! Shots without a window: the app's own `headless::shoot`, an ignored test
//! that draws into an image (`crates/longhand/src/headless.rs`).

use std::path::Path;
use std::process::{Command, Stdio};
use std::{env, fs};

use super::{External, ShotArgs};
use crate::{Result, workspace_root};

/// The test that takes the shot, run through Cargo, which builds it.
pub(super) fn command(project: Option<&Path>, binary: Option<&Path>) -> Command {
    let mut command = if let Some(binary) = binary {
        Command::new(binary)
    } else {
        let mut cargo = Command::new(env::var_os("CARGO").unwrap_or("cargo".into()));
        cargo.args(["test", "--quiet", "--package", "longhand", "--bin", "longhand", "--"]);
        cargo
    };
    command
        .args(["--exact", "--ignored", "--nocapture", "headless::shoot"])
        .current_dir(workspace_root());
    if let Some(project) = project {
        command.env("LONGHAND_SHOT_PROJECT", project);
    }
    command
}

/// Use one build across all clean launches, even if files change mid-run.
pub(super) fn binary() -> Result<std::path::PathBuf> {
    let output = Command::new(env::var_os("CARGO").unwrap_or("cargo".into()))
        .args(["test", "--no-run", "--message-format=json", "--package", "longhand", "--bin", "longhand"])
        .current_dir(workspace_root())
        .stderr(Stdio::inherit())
        .output()?;
    if !output.status.success() {
        return Err("building longhand failed".into());
    }
    for line in String::from_utf8(output.stdout)?.lines() {
        let message: serde_json::Value = serde_json::from_str(line)?;
        if message.pointer("/target/name").and_then(serde_json::Value::as_str) == Some("longhand")
            && let Some(path) = message.get("executable").and_then(serde_json::Value::as_str)
        {
            return Ok(path.into());
        }
    }
    Err("Cargo reported no Longhand test executable".into())
}

/// Build it before the first shot, so that none waits for the compiler.
pub(super) fn build() -> Result<()> {
    let mut command = Command::new(env::var_os("CARGO").unwrap_or("cargo".into()));
    command.args(["test", "--quiet", "--no-run", "--package", "longhand", "--bin", "longhand"]);
    if command.current_dir(workspace_root()).status()?.success() { Ok(()) } else { Err("building longhand failed".into()) }
}

pub(super) fn shoot(mut command: Command, args: &ShotArgs, external: &External, png: &Path, log: &Path) -> Result<()> {
    // Share a file offset, so stdout cannot overwrite a panic on stderr.
    let output = fs::File::create(log)?;
    command
        .env("LONGHAND_SHOT", png)
        .env("LONGHAND_SHOT_WAIT", args.wait.as_secs_f64().to_string())
        .env("LONGHAND_SHOT_SCALE", args.scale.to_string())
        .env("LONGHAND_SHOT_WIDTH", args.size.0.to_string())
        .env("LONGHAND_SHOT_HEIGHT", args.size.1.to_string())
        .stdout(output.try_clone()?)
        .stderr(output);
    if !external.is_empty() {
        command.env("LONGHAND_SHOT_WATCH", "1");
    }
    let mut child = command.spawn()?;
    external.write()?;
    if child.wait()?.success() && png.is_file() {
        return Ok(());
    }
    let log_text = fs::read_to_string(log).unwrap_or_default();
    Err(format!("no screenshot; {}:\n{log_text}", log.display()).into())
}
