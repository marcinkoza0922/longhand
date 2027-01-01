//! `cargo xtask fuzz`: run the targets of `crates/longhand-fuzz` under
//! libFuzzer and report what broke (`docs/fuzzing.md`).
//!
//! The binaries are built by `cargo fuzz` (nightly, AddressSanitizer) and
//! run directly, several targets at once, each in libFuzzer's fork mode: it
//! goes on after a crash, so one bug doesn't hide the next. Afterwards the
//! inputs that failed are grouped by what failed, and the smallest of each
//! group is shrunk ([`triage`]).

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::thread;

use longhand_fuzz::{TARGETS, Target};

use crate::{Result, workspace_root};

mod triage;

const USAGE: &str = "usage: cargo xtask fuzz [--list] [--seconds N] [--jobs N] [--max-len N] [TARGET...]";

#[derive(Debug, PartialEq)]
pub struct FuzzArgs {
    targets: Vec<&'static str>,
    list: bool,
    /// How long each target runs; 0 only looks at the failures there are.
    seconds: u32,
    /// Targets running at once.
    jobs: usize,
    /// The longest input tried, in bytes.
    max_len: u32,
}

impl FuzzArgs {
    pub fn parse(args: &[String]) -> Result<Self> {
        // Each target is a process with AddressSanitizer: memory runs out
        // before cores do.
        let jobs = thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 6));
        let mut parsed = Self { targets: Vec::new(), list: false, seconds: 60, jobs, max_len: 2048 };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} needs a number\n{USAGE}"));
            match arg.as_str() {
                "--list" => parsed.list = true,
                "--seconds" => parsed.seconds = value()?.parse()?,
                "--jobs" => parsed.jobs = value()?.parse::<usize>()?.max(1),
                "--max-len" => parsed.max_len = value()?.parse()?,
                name => match longhand_fuzz::target(name) {
                    Some(target) => {
                        if !parsed.targets.contains(&target.name) {
                            parsed.targets.push(target.name);
                        }
                    }
                    None => return Err(format!("unknown target {name:?} (see --list)\n{USAGE}").into()),
                },
            }
        }
        if parsed.targets.is_empty() {
            parsed.targets = TARGETS.iter().map(|t| t.name).collect();
        }
        Ok(parsed)
    }
}

pub fn run(args: FuzzArgs) -> Result<()> {
    if args.list {
        for target in TARGETS {
            println!("{:18} {}", target.name, target.about);
        }
        return Ok(());
    }
    let dirs = Dirs { fuzz: workspace_root().join("fuzz") };
    build(&dirs, &args.targets)?;
    for target in TARGETS.iter().filter(|t| args.targets.contains(&t.name)) {
        prepare(&dirs, target)?;
    }

    let queue = Mutex::new(args.targets.iter().copied().collect::<VecDeque<_>>());
    let reports = Mutex::new(Vec::new());
    thread::scope(|scope| {
        for _ in 0..args.jobs.min(args.targets.len()) {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().expect("no worker panics with the lock").pop_front();
                    let Some(name) = next else { break };
                    let report = run_target(&dirs, name, &args).unwrap_or_else(|e| vec![e.to_string()]);
                    reports.lock().expect("no worker panics with the lock").push((name, report));
                }
            });
        }
    });

    let mut reports = reports.into_inner().expect("no worker panicked");
    reports.sort_by_key(|(name, _)| *name);
    let mut found = 0;
    for (name, report) in reports {
        found += report.len();
        for failure in report {
            println!("\n{name}: {failure}");
        }
    }
    if found > 0 { Err(format!("{found} kinds of failure").into()) } else { Ok(()) }
}

fn run_target(dirs: &Dirs, name: &str, args: &FuzzArgs) -> Result<Vec<String>> {
    let before = triage::inventory(dirs, name)?;
    let stats = fuzz(dirs, name, args);
    // A failed run can still have written useful crash inputs. Even a
    // successful exit can hide timeouts in earlier child processes.
    let preserve = match &stats {
        Ok(line) => {
            println!("{name}: {line}");
            incidents(line)
        }
        Err(_) => true,
    };
    let replay = triage::failures(dirs, name, preserve.then_some(&before));
    Ok(report(stats, replay))
}

fn incidents(line: &str) -> bool {
    line.split_once("oom/timeout/crash:").is_some_and(|(_, counts)| {
        counts.split_whitespace().next() != Some("0/0/0")
    })
}

fn report(stats: Result<String>, replay: Result<Vec<triage::Failure>>) -> Vec<String> {
    let mut issues = Vec::new();
    match stats {
        Err(e) => issues.push(e.to_string()),
        Ok(line) if incidents(&line) && replay.as_ref().is_ok_and(Vec::is_empty) => {
            issues.push(format!("libFuzzer reported failures but none reproduced:\n{line}"));
        }
        Ok(_) => {}
    }
    match replay {
        Ok(failures) => issues.extend(failures.iter().map(ToString::to_string)),
        Err(e) => issues.push(format!("replaying artifacts failed: {e}")),
    }
    issues
}

/// Where things are in `fuzz/`.
struct Dirs {
    fuzz: PathBuf,
}

impl Dirs {
    /// Inputs that reached something new, kept between runs.
    fn corpus(&self, target: &str) -> PathBuf {
        self.fuzz.join("corpus").join(target)
    }

    /// Inputs that failed.
    fn artifacts(&self, target: &str) -> PathBuf {
        self.fuzz.join("artifacts").join(target)
    }

    fn dictionary(&self, target: &str) -> PathBuf {
        self.fuzz.join("words").join(format!("{target}.dict"))
    }

    fn binary(&self, target: &str) -> PathBuf {
        self.fuzz.join("target").join(TRIPLE).join("release").join(target)
    }

    fn command(&self, target: &str) -> Command {
        let mut command = Command::new(self.binary(target));
        // libFuzzer's -detect_leaks=0 doesn't disable ASan's process-exit
        // leak check, which needs ptrace even when running in a sandbox.
        let mut options = std::env::var_os("ASAN_OPTIONS").unwrap_or_default();
        if !options.is_empty() {
            options.push(":");
        }
        options.push("detect_leaks=0");
        command.env("ASAN_OPTIONS", options).args(triage::limits(target)).stdin(Stdio::null()).stdout(Stdio::null());
        command
    }
}

const TRIPLE: &str = "x86_64-unknown-linux-gnu";

fn build(dirs: &Dirs, targets: &[&str]) -> Result<()> {
    let mut command = Command::new("rustup");
    // `cargo fuzz` builds one target or all; one builds much faster.
    command.args(["run", "nightly", "cargo", "fuzz", "build", "--target", TRIPLE, "--target-dir"]);
    command.arg(dirs.fuzz.join("target")).arg("--fuzz-dir").arg(&dirs.fuzz);
    if let [one] = targets {
        command.arg(one);
    }
    // Set by the `cargo` running this, for its own toolchain.
    let status = command.env_remove("RUSTUP_TOOLCHAIN").env_remove("CARGO").status()?;
    if status.success() {
        Ok(())
    } else {
        Err("the fuzz targets didn't build; they need `rustup toolchain install nightly` and `cargo install cargo-fuzz`".into())
    }
}

/// Write the target's seeds and dictionary.
fn prepare(dirs: &Dirs, target: &Target) -> Result<()> {
    let corpus = dirs.corpus(target.name);
    fs::create_dir_all(&corpus)?;
    for (i, seed) in (target.seeds)().iter().enumerate() {
        fs::write(corpus.join(format!("seed-{i}")), seed)?;
    }
    fs::create_dir_all(dirs.artifacts(target.name))?;
    let dictionary = dirs.dictionary(target.name);
    fs::create_dir_all(dictionary.parent().unwrap_or(&dirs.fuzz))?;
    fs::write(dictionary, target.words.iter().map(|w| dictionary_line(w)).collect::<String>())?;
    Ok(())
}

/// A word in libFuzzer's dictionary format: quoted, with everything but
/// plain ASCII as `\xNN`.
fn dictionary_line(word: &str) -> String {
    let mut line = String::from("\"");
    for byte in word.bytes() {
        if byte.is_ascii_alphanumeric() || (byte.is_ascii_graphic() && !matches!(byte, b'"' | b'\\')) {
            line.push(char::from(byte));
        } else {
            write!(line, "\\x{byte:02X}").expect("writing to a string");
        }
    }
    line.push_str("\"\n");
    line
}

/// Run one target for its time; returns libFuzzer's last status line.
fn fuzz(dirs: &Dirs, name: &str, args: &FuzzArgs) -> Result<String> {
    if args.seconds == 0 {
        return Ok("not run".to_owned());
    }
    let mut command = dirs.command(name);
    command.arg(dirs.corpus(name));
    let regressions = workspace_root().join("crates/longhand-fuzz/regressions").join(name);
    if regressions.is_dir() {
        command.arg(regressions);
    }
    command.arg(format!("-artifact_prefix={}/", dirs.artifacts(name).display()));
    command.arg(format!("-dict={}", dirs.dictionary(name).display()));
    command.arg(format!("-max_total_time={}", args.seconds)).arg(format!("-max_len={}", args.max_len));
    command.args(["-fork=1", "-ignore_crashes=1", "-ignore_timeouts=1", "-ignore_ooms=1"]);
    let output = command.output()?;
    run_status(output.status, &String::from_utf8_lossy(&output.stderr))
}

fn run_status(exit: ExitStatus, log: &str) -> Result<String> {
    if !exit.success() {
        return Err(format!("libFuzzer failed ({exit}):\n{}", tail(log, 20)).into());
    }
    let status = log.lines().rfind(|l| l.starts_with('#') && l.contains("cov:"));
    status.map(str::to_owned).ok_or_else(|| format!("libFuzzer didn't run:\n{}", tail(log, 20)).into())
}

/// The last `n` lines of `text`.
fn tail(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines.get(lines.len().saturating_sub(n)..).unwrap_or_default().join("\n")
}

/// `path` as typed from the workspace's root.
fn shown(path: &Path) -> String {
    path.strip_prefix(workspace_root()).unwrap_or(path).display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<FuzzArgs> {
        FuzzArgs::parse(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn arguments() {
        assert_eq!(parse(&[]).unwrap().targets.len(), TARGETS.len());
        let args = parse(&["prose", "--seconds", "5", "--jobs", "0", "mcp", "prose"]).unwrap();
        assert_eq!((args.targets.as_slice(), args.seconds, args.jobs), (["prose", "mcp"].as_slice(), 5, 1));
        assert!(parse(&["nonsense"]).unwrap_err().to_string().contains("unknown target"));
        assert!(parse(&["--seconds"]).unwrap_err().to_string().contains("needs a number"));
    }

    #[test]
    fn require_a_status_line_and_report_unreproduced_crashes() {
        let ok = "#17460: cov: 2739 oom/timeout/crash: 0/0/0 time: 11s";
        let crash = "#18100: cov: 2790 oom/timeout/crash: 0/0/1 time: 13s";
        assert!(run_status(ExitStatus::default(), "INFO: exiting: 0").is_err());
        let stats = run_status(ExitStatus::default(), ok);
        assert!(report(stats, Ok(vec![])).is_empty());
        let stats = run_status(ExitStatus::default(), &format!("{ok}\n{crash}\nINFO: exiting: 0"));
        assert_eq!(report(stats, Ok(vec![])).len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_late_exit_failure_and_a_replay_error_are_both_reported() {
        use std::os::unix::process::ExitStatusExt as _;
        let stats = run_status(ExitStatus::from_raw(1 << 8), "#12: cov: 123\nfatal error");
        let issues = report(stats, Err("missing input".into()));
        assert!(issues[0].contains("fatal error"));
        assert!(issues[1].contains("missing input"));
    }

    #[test]
    fn dictionary_words_are_escaped() {
        assert_eq!(dictionary_line("a\"\\\n é"), "\"a\\x22\\x5C\\x0A\\x20\\xC3\\xA9\"\n");
    }
}
