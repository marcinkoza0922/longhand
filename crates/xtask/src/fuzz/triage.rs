//! What the fuzzer's failures have in common: each input that failed is run
//! again, they are grouped by where they fail, and the smallest of each
//! group is shrunk by libFuzzer (as long as it still fails the same way).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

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
        let unit = if *count == 1 { "input" } else { "inputs" };
        write!(f, "{place} ({count} {unit})\n    {}\n    {}", message.replace('\n', "\n    "), shown(input))
    }
}

pub type Inventory = BTreeMap<PathBuf, std::time::SystemTime>;

/// libFuzzer names inputs by content. A repeated crash can rewrite an old
/// file, so compare modification times as well as names.
pub fn inventory(dirs: &Dirs, target: &str) -> Result<Inventory> {
    let mut files = Inventory::new();
    for entry in fs::read_dir(dirs.artifacts(target))? {
        let entry = entry?;
        if !entry.file_type()?.is_file() || !entry.file_name().to_str().is_some_and(artifact) {
            continue;
        }
        files.insert(entry.path(), entry.metadata()?.modified()?);
    }
    Ok(files)
}

/// Replay every input. When the run reported incidents, keep fresh
/// evidence even if a timeout or intermittent crash doesn't reproduce.
pub fn failures(dirs: &Dirs, target: &str, before: Option<&Inventory>) -> Result<Vec<Failure>> {
    replay(dirs, target, before, |path| failure(dirs, target, path))
}

fn replay(
    dirs: &Dirs,
    target: &str,
    before: Option<&Inventory>,
    run: impl Fn(&Path) -> Result<Option<(String, String)>>,
) -> Result<Vec<Failure>> {
    let mut groups: BTreeMap<String, Vec<(u64, PathBuf, String)>> = BTreeMap::new();
    let mut found = Vec::new();
    for (path, modified) in inventory(dirs, target)? {
        match run(&path)? {
            Some((place, message)) => groups.entry(place).or_default().push((path.metadata()?.len(), path, message)),
            None if before.is_some_and(|files| files.get(&path) != Some(&modified)) => {
                found.push(Failure {
                    place: "Failure did not reproduce".into(),
                    message: "Kept the input for investigation.".into(),
                    count: 1,
                    input: path,
                });
            }
            None => fs::remove_file(path)?,
        }
    }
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

/// Only replay (and potentially delete) files named by libFuzzer or this runner.
fn artifact(name: &str) -> bool {
    let Some((prefix, suffix)) = name.split_once('-') else { return false };
    let hex = |len| suffix.len() == len && suffix.bytes().all(|b| b.is_ascii_hexdigit());
    match prefix {
        "crash" | "oom" | "timeout" | "leak" => hex(40),
        "small" => {
            // Older runs named minimized inputs after the panic location.
            hex(64) || matches!(suffix, "stack-overflow" | "timeout" | "oom" | "failed")
                || suffix.rsplit_once("-rs-").is_some_and(|(_, location)| {
                    location.split_once('-').is_some_and(|(l, c)| l.parse::<usize>().is_ok() && c.parse::<usize>().is_ok())
                })
        }
        _ => false,
    }
}

/// Run `target` on one input: where it fails and the message, if it does.
fn failure(dirs: &Dirs, target: &str, input: &Path) -> Result<Option<(String, String)>> {
    let output = dirs.command(target).arg(input).output()?;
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
    // The smallest input may itself be a previous minimization. Never let
    // libFuzzer replace it before we have replayed and checked the candidate.
    let temp = tempfile::tempdir_in(dirs.artifacts(target))?;
    let smaller = temp.path().join("candidate");
    dirs.command(target)
        .args(["-minimize_crash=1", &format!("-max_total_time={SHRINKING}")])
        .arg(format!("-exact_artifact_path={}", smaller.display()))
        .arg(input)
        .stderr(Stdio::null())
        .status()?;
    // Whatever it says, what counts is the file it leaves.
    if !smaller.is_file() || smaller.metadata()?.len() >= input.metadata()?.len() {
        return Ok(None);
    }
    keep_candidate(input, &smaller, place, failure(dirs, target, &smaller)?)
}

fn keep_candidate(
    input: &Path,
    smaller: &Path,
    place: &str,
    replay: Option<(String, String)>,
) -> Result<Option<(PathBuf, String)>> {
    let Some((at, message)) = replay.filter(|(at, _)| at == place) else { return Ok(None) };
    let digest = blake3::hash(&fs::read(smaller)?);
    let output = input.with_file_name(format!("small-{digest}"));
    // Publish only a complete file, without replacing any earlier artifact.
    match fs::hard_link(smaller, &output) {
        Ok(()) => Ok(Some((output, message))),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(None),
        Err(e) => Err(format!("could not save smaller input for {at}: {e}").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignore_unrelated_files_and_directories() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs { fuzz: temp.path().into() };
        let folder = dirs.artifacts("test");
        let crash = format!("crash-{}", "a".repeat(40));
        assert!(artifact(&crash));
        assert!(artifact("small-src-targets-export-rs-31-5"));
        fs::create_dir_all(folder.join(crash)).unwrap();
        for name in ["crash-notes", "small-example", "README"] {
            fs::write(folder.join(name), "keep").unwrap();
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(folder.join("README"), folder.join(format!("oom-{}", "b".repeat(40)))).unwrap();
        // There is no binary. Trying to replay any of these would fail.
        assert!(failures(&dirs, "test", None).unwrap().is_empty());
        assert_eq!(fs::read_to_string(folder.join("README")).unwrap(), "keep");
    }

    #[test]
    fn preserve_new_and_rewritten_inputs_that_pass_on_replay_until_cleanup() {
        let temp = tempfile::tempdir().unwrap();
        let dirs = Dirs { fuzz: temp.path().into() };
        let folder = dirs.artifacts("test");
        fs::create_dir_all(&folder).unwrap();
        let old = folder.join(format!("crash-{}", "a".repeat(40)));
        let repeated = folder.join(format!("oom-{}", "b".repeat(40)));
        let fresh = folder.join(format!("timeout-{}", "c".repeat(40)));
        fs::write(&old, "fixed").unwrap();
        fs::File::create(&repeated).unwrap().set_modified(std::time::UNIX_EPOCH).unwrap();
        let before = inventory(&dirs, "test").unwrap();
        fs::write(&repeated, "out of memory").unwrap();
        fs::write(&fresh, "slow").unwrap();

        let found = replay(&dirs, "test", Some(&before), |_| Ok(None)).unwrap();
        assert_eq!(found.len(), 2);
        for path in [&repeated, &fresh] {
            assert!(path.is_file());
            assert!(found.iter().any(|f| f.to_string().contains(&shown(path))));
        }
        assert!(!old.exists());
        assert!(replay(&dirs, "test", None, |_| Ok(None)).unwrap().is_empty());
        assert!(inventory(&dirs, "test").unwrap().is_empty());
    }

    #[test]
    fn minimization_keeps_originals_and_only_publishes_the_same_failure() {
        let temp = tempfile::tempdir().unwrap();
        let input = temp.path().join("small-src-targets-export-rs-31-5");
        let smaller = temp.path().join("candidate");
        fs::write(&input, "original").unwrap();
        fs::write(&smaller, "bug").unwrap();
        let keep = |at: &str| keep_candidate(&input, &smaller, "a", Some((at.into(), "msg".into()))).unwrap();
        assert!(keep("b").is_none());
        assert_eq!(fs::read_dir(temp.path()).unwrap().count(), 2);
        let (path, _) = keep("a").unwrap();
        assert!(artifact(path.file_name().unwrap().to_str().unwrap()));
        assert_eq!(fs::read_to_string(&path).unwrap(), "bug");
        assert!(keep("a").is_none());
        assert_eq!(fs::read_to_string(input).unwrap(), "original");
    }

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
