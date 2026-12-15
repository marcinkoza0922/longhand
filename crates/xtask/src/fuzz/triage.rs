//! What the fuzzer's failures have in common: each input that failed is run
//! again, they are grouped by where they fail, and the smallest of each
//! group is shrunk by libFuzzer (as long as it still fails the same way).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{Dirs, shown, tail};
use crate::Result;

/// libFuzzer's limits on one input, the same in every run: seconds, and
/// megabytes. Leaks aren't looked for (statics are never freed).
pub fn limits(target: &str) -> [&'static str; 3] {
    // Harper builds a table the first time it finds no close spelling,
    // which takes AddressSanitizer more than 10 seconds.
    let timeout = if target == "language" { "-timeout=60" } else { "-timeout=10" };
    [timeout, "-rss_limit_mb=3000", "-detect_leaks=0"]
}

/// Seconds spent shrinking one input.
const SHRINKING: u32 = 15;

/// One way to fail.
pub struct Failure {
    /// Where, and how: `crates/…/parse.rs:12:3`, `stack-overflow`…
    place: String,
    message: String,
    /// How many inputs fail there.
    count: usize,
    /// The smallest.
    input: PathBuf,
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { place, message, count, input } = self;
        write!(f, "{place} ({count} inputs)\n    {}\n    {}", message.replace('\n', "\n    "), shown(input))
    }
}

/// The ways `target` fails, from the inputs in its artifacts folder. Inputs
/// that no longer fail (the bug is fixed) are deleted.
pub fn failures(dirs: &Dirs, target: &str) -> Result<Vec<Failure>> {
    let mut groups: BTreeMap<String, Vec<(u64, PathBuf, String)>> = BTreeMap::new();
    for entry in fs::read_dir(dirs.artifacts(target))? {
        let entry = entry?;
        let path = entry.path();
        match failure(dirs, target, &path)? {
            Some((place, message)) => groups.entry(place).or_default().push((entry.metadata()?.len(), path, message)),
            None => fs::remove_file(path)?,
        }
    }
    let mut found = Vec::new();
    for (place, mut inputs) in groups {
        inputs.sort();
        let count = inputs.len();
        let Some((_, input, message)) = inputs.into_iter().next() else { continue };
        let (input, message) = match shrink(dirs, target, &input, &place)? {
            Some(smaller) => smaller,
            None => (input, message),
        };
        found.push(Failure { place, message, count, input });
    }
    Ok(found)
}

/// Run `target` on one input: where it fails and the message, if it does.
fn failure(dirs: &Dirs, target: &str, input: &Path) -> Result<Option<(String, String)>> {
    let output = Command::new(dirs.binary(target)).args(limits(target)).arg(input).stdin(Stdio::null()).stdout(Stdio::null()).output()?;
    if output.status.success() {
        return Ok(None);
    }
    let log = String::from_utf8_lossy(&output.stderr);
    Ok(Some(describe(&log)))
}

/// The place and the message in a failing run's output.
fn describe(log: &str) -> (String, String) {
    if let Some((_, panic)) = log.split_once(" panicked at ") {
        let (place, rest) = panic.split_once('\n').unwrap_or((panic, ""));
        let message = rest.split("\nnote: ").next().unwrap_or(rest);
        let message = message.split("\n==").next().unwrap_or(message);
        let lines: Vec<&str> = message.lines().take(8).collect();
        let short: String = lines.join("\n").chars().take(800).collect();
        // A compiler cache may have written the crate's folder as this.
        let place = place.trim_end_matches(':').trim_start_matches("/proc/self/cwd/");
        return (place.to_owned(), short);
    }
    // `==1==ERROR: AddressSanitizer: stack-overflow on address…`,
    // `==1== ERROR: libFuzzer: timeout after 10 seconds`
    let error = log.lines().find_map(|l| l.split_once("Sanitizer: ").or_else(|| l.split_once("libFuzzer: ")));
    match error {
        Some((_, error)) => {
            let place = error.split([' ', '(']).next().unwrap_or(error).to_owned();
            let ours = log.lines().filter(|l| l.contains(" in ") && l.contains("longhand")).take(6);
            (place, ours.map(str::trim).collect::<Vec<_>>().join("\n"))
        }
        None => ("failed".to_owned(), tail(log, 8)),
    }
}

/// A smaller input that fails at the same place, if one is found in time.
fn shrink(dirs: &Dirs, target: &str, input: &Path, place: &str) -> Result<Option<(PathBuf, String)>> {
    let name: String = place.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let smaller = dirs.artifacts(target).join(format!("small-{name}"));
    let status = Command::new(dirs.binary(target))
        .args(limits(target))
        .args(["-minimize_crash=1", &format!("-max_total_time={SHRINKING}")])
        .arg(format!("-exact_artifact_path={}", smaller.display()))
        .arg(input)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    // Whatever it says, what counts is the file it leaves.
    status?;
    if !smaller.is_file() {
        return Ok(None);
    }
    match failure(dirs, target, &smaller)? {
        Some((at, message)) if at == place => Ok(Some((smaller, message))),
        // Shrunk into another bug, or into none.
        _ => {
            if smaller != input {
                fs::remove_file(&smaller)?;
            }
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panics_are_known_by_their_place() {
        let log = "INFO: Seed: 1\n\nthread '<unnamed>' (7) panicked at crates/a/src/b.rs:3:9:\nassertion failed\n  left: 1\nnote: run with\n==7== ERROR: libFuzzer: deadly signal\n";
        assert_eq!(describe(log), ("crates/a/src/b.rs:3:9".into(), "assertion failed\n  left: 1".into()));
    }

    #[test]
    fn other_failures_are_known_by_their_kind() {
        let log = "==7==ERROR: AddressSanitizer: stack-overflow on address 0x1\n    #3 0x1 in longhand_core::x a.rs:1\n";
        assert_eq!(describe(log), ("stack-overflow".into(), "#3 0x1 in longhand_core::x a.rs:1".into()));
        assert_eq!(describe("==7== ERROR: libFuzzer: timeout after 10 seconds").0, "timeout");
    }
}
