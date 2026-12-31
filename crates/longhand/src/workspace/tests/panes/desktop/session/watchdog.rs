//! Run each replay in a fresh process so a hung event loop cannot trap the watchdog.

use std::fs::{self, File};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use super::Step;

fn worker_name() -> String {
    let (_, module) = module_path!().split_once("::").unwrap();
    let (session, _) = module.rsplit_once("::").unwrap();
    format!("{session}::worker")
}

fn launch(dir: &Path, trace: Option<&Path>, timeout: Duration) -> Option<String> {
    let log = File::create(dir.join("worker.log")).unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command.args(["--ignored", "--exact", "--nocapture", &worker_name()])
        .env("LONGHAND_SESSION_OUTPUT", dir)
        .stdout(log.try_clone().unwrap())
        .stderr(log);
    if let Some(path) = trace {
        command.env("LONGHAND_SESSION_TRACE", path);
    }
    let mut child = command.spawn().unwrap();
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            if status.success() {
                return if dir.join("complete").is_file() {
                    None
                } else {
                    Some("worker exited without a completion record".into())
                };
            }
            let log = fs::read_to_string(dir.join("worker.log")).unwrap();
            let failure = log.lines().find_map(|line| line.split_once("panicked at ").map(|(_, location)| location));
            return Some(failure.map_or_else(|| status.to_string(), str::to_owned));
        }
        if start.elapsed() >= timeout {
            child.kill().unwrap();
            child.wait().unwrap();
            return Some("watchdog timeout".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn write(path: &Path, steps: &[Step]) {
    let mut file = File::create(path).unwrap();
    for step in steps {
        writeln!(file, "{}", serde_json::to_string(step).unwrap()).unwrap();
    }
}

fn reduce(dir: &Path, failure: &str, timeout: Duration) {
    let trace = dir.join("steps.jsonl");
    let mut steps: Vec<Step> = fs::read_to_string(&trace).unwrap().lines()
        .map(|line| serde_json::from_str(line).unwrap()).collect();
    let reduced = dir.join("reduced.jsonl");
    let mut chunk = steps.len() / 2;
    while chunk > 0 {
        let mut start = 0;
        while start < steps.len() {
            let mut candidate = steps.clone();
            candidate.drain(start..(start + chunk).min(steps.len()));
            let trial = tempfile::tempdir().unwrap();
            let path = trial.path().join("input.jsonl");
            write(&path, &candidate);
            if launch(trial.path(), Some(&path), timeout).as_deref() == Some(failure) {
                steps = candidate;
                write(&reduced, &steps);
            } else {
                start += chunk;
            }
        }
        chunk /= 2;
    }
}

#[test]
#[ignore = "10,000 steps or replay with LONGHAND_SESSION_TRACE"]
fn long_session() {
    let dir = tempfile::tempdir().unwrap().keep();
    eprintln!("Session artifacts in {}", dir.display());
    let trace = std::env::var_os("LONGHAND_SESSION_TRACE").map(PathBuf::from);
    let timeout = Duration::from_secs(std::env::var("LONGHAND_SESSION_TIMEOUT").map_or(1800, |s| s.parse().unwrap()));
    if let Some(failure) = launch(&dir, trace.as_deref(), timeout) {
        if std::env::var_os("LONGHAND_SESSION_REDUCE").is_some() && failure != "watchdog timeout" {
            reduce(&dir, &failure, timeout);
        }
        panic!("{failure}, see {}", dir.display());
    }
    eprintln!("{}", fs::read_to_string(dir.join("checkpoints.jsonl")).unwrap());
    fs::remove_dir_all(dir).unwrap();
}
