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
use std::process::{Command, Stdio};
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
                    Some(target) => parsed.targets.push(target.name),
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
                    let report = fuzz(&dirs, name, &args).and_then(|stats| {
                        println!("{name}: {stats}");
                        triage::failures(&dirs, name)
                    });
                    // As text: the error isn't `Send`.
                    let report = report.map_err(|e| e.to_string());
                    reports.lock().expect("no worker panics with the lock").push((name, report));
                }
            });
        }
    });

    let mut reports = reports.into_inner().expect("no worker panicked");
    reports.sort_by_key(|(name, _)| *name);
    let mut found = 0;
    for (name, report) in reports {
        match report {
            Ok(failures) => {
                for failure in &failures {
                    println!("\n{name}: {failure}");
                }
                found += failures.len();
            }
            Err(e) => {
                println!("\n{name}: {e}");
                found += 1;
            }
        }
    }
    if found > 0 { Err(format!("{found} kinds of failure").into()) } else { Ok(()) }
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
    let mut command = Command::new(dirs.binary(name));
    command.arg(dirs.corpus(name));
    let regressions = workspace_root().join("crates/longhand-fuzz/regressions").join(name);
    if regressions.is_dir() {
        command.arg(regressions);
    }
    command.arg(format!("-artifact_prefix={}/", dirs.artifacts(name).display()));
    command.arg(format!("-dict={}", dirs.dictionary(name).display()));
    command.arg(format!("-max_total_time={}", args.seconds)).arg(format!("-max_len={}", args.max_len));
    command.args(["-fork=1", "-ignore_crashes=1", "-ignore_timeouts=1", "-ignore_ooms=1"]).args(triage::limits(name));
    let output = command.stdin(Stdio::null()).stdout(Stdio::null()).output()?;
    let log = String::from_utf8_lossy(&output.stderr);
    let status = log.lines().rfind(|l| l.starts_with('#') && l.contains("cov:"));
    status.map(str::to_owned).ok_or_else(|| format!("libFuzzer didn't run:\n{}", tail(&log, 20)).into())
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
        let args = parse(&["prose", "--seconds", "5", "--jobs", "0", "mcp"]).unwrap();
        assert_eq!((args.targets.as_slice(), args.seconds, args.jobs), (["prose", "mcp"].as_slice(), 5, 1));
        assert!(parse(&["nonsense"]).unwrap_err().to_string().contains("unknown target"));
        assert!(parse(&["--seconds"]).unwrap_err().to_string().contains("needs a number"));
    }

    #[test]
    fn dictionary_words_are_escaped() {
        assert_eq!(dictionary_line("a\"\\\n é"), "\"a\\x22\\x5C\\x0A\\x20\\xC3\\xA9\"\n");
    }
}
