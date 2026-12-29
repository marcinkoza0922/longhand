//! Exercise the real controller and Git with scripted subprocesses, entirely offline.
#![cfg(test)]

use std::{fs, path::PathBuf, process::Command};
use tempfile::TempDir;

struct Repo {
    root: TempDir,
    repo: PathBuf,
    fake: PathBuf,
}

fn checked(command: &mut Command) -> String {
    let out = command.output().unwrap();
    assert!(
        out.status.success(),
        "{command:?}\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

impl Repo {
    fn new(flags: &[&str]) -> Self {
        let root = tempfile::tempdir().unwrap();
        let repo = root.path().join("repo");
        let fake = root.path().join("fake");
        checked(
            Command::new("rustc")
                .args(["--edition=2024", "tests/support/fake.rs", "-o"])
                .arg(&fake),
        );
        fs::create_dir(&repo).unwrap();
        let git = |args: &[&str]| checked(Command::new("git").current_dir(&repo).args(args));
        git(&["init", "-b", "main"]);
        git(&["config", "user.name", "Test"]);
        git(&["config", "user.email", "test@example.org"]);
        git(&["config", "commit.gpgsign", "false"]);
        git(&["config", "core.hooksPath", "/dev/null"]);
        fs::create_dir(repo.join("design")).unwrap();
        fs::write(
            repo.join("design/README.md"),
            "# Roadmap\n## 1. Done\n## 2. Import\n## 3. Export\n",
        )
        .unwrap();
        git(&["add", "."]);
        git(&["commit", "-m", "Design"]);
        for flag in flags {
            fs::write(root.path().join(flag), "").unwrap();
        }
        Self { root, repo, fake }
    }

    fn run(&self, args: &[&str]) -> String {
        checked(
            Command::new(env!("CARGO_BIN_EXE_loop-exec"))
                .current_dir(&self.repo)
                .env("FAKE_ROOT", self.root.path())
                .env("LOOP_EXEC_CODEX", &self.fake)
                .env("LOOP_EXEC_CARGO", &self.fake)
                .env("LOOP_EXEC_ASTRA", "planner")
                .env("LOOP_EXEC_SOL", "worker")
                .env(
                    "LOOP_EXEC_IDLE_SECS",
                    if self.root.path().join("short-timeout").exists() {
                        "1"
                    } else {
                        "900"
                    },
                )
                .args(args),
        )
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.root.path().join(file)).unwrap()
    }

    fn finished(&self) {
        let state: serde_json::Value = serde_json::from_str(&self.run(&["status"])).unwrap();
        assert_eq!(state["action"], "complete", "{state}");
        assert!(
            checked(
                Command::new("git")
                    .current_dir(&self.repo)
                    .args(["status", "--porcelain"])
            )
            .is_empty()
        );
        assert!(!self.repo.join("import").exists());
    }
}

#[test]
fn retry_escalate_repair_and_review_in_an_isolated_checkout() {
    let repo = Repo::new(&["defer", "interrupt", "malformed", "fail-check", "finding"]);
    repo.run(&["plan", "design"]);
    assert_eq!(
        repo.read("calls").trim(),
        "plan planner high workspace-write"
    );
    repo.run(&["resume"]);
    repo.finished();
    let calls = repo.read("calls");
    assert_eq!(
        calls
            .matches("implement worker medium workspace-write")
            .count(),
        2,
        "{calls}"
    );
    for call in [
        "tasks planner medium",
        "implement planner high",
        "repair ",
        "review planner medium read-only",
        "correct worker medium",
        "recheck planner medium read-only",
        "nextest run --profile agent",
        "xtask lint",
        "lint-rs",
    ] {
        assert!(calls.contains(call), "missing {call} in {calls}");
    }
    let tree = PathBuf::from(repo.read("tree"));
    assert_eq!(
        fs::read_to_string(tree.join("partial")).unwrap(),
        "progress"
    );
    let log = checked(
        Command::new("git")
            .current_dir(tree)
            .args(["log", "--format=%B"]),
    );
    assert_eq!(log.matches("Loop-Task:").count(), 5, "{log}");
}

#[test]
fn roadmap_starts_at_two_and_reviews_each_spec_before_coding() {
    let repo = Repo::new(&[]);
    repo.run(&["run", "design/", "--from-phase", "2"]);
    repo.finished();
    let calls = repo.read("calls");
    let agents: Vec<_> = calls
        .lines()
        .filter(|s| s.contains("planner") || s.contains("worker") || s.starts_with("##"))
        .collect();
    let mut expected = Vec::new();
    for heading in ["## 2. Import", "## 3. Export"] {
        for call in [
            "plan planner high workspace-write",
            "review planner medium read-only",
            "implement worker medium workspace-write",
            "review planner medium read-only",
        ] {
            expected.extend([heading, call]);
        }
    }
    assert_eq!(agents, expected);
}

#[test]
fn decision_resumes_the_same_task_without_replanning() {
    let repo = Repo::new(&["decision"]);
    repo.run(&["run", "design/README.md"]);
    let state: serde_json::Value = serde_json::from_str(&repo.run(&["status"])).unwrap();
    assert_eq!(state["paused"], "Which encoding?");
    assert_eq!(state["action"], "implement");
    repo.run(&["resume", "Use UTF-8"]);
    repo.finished();
    assert_eq!(repo.read("calls").matches("plan planner").count(), 1);
}

#[test]
fn blocked_spec_findings_survive_status_and_resume() {
    let repo = Repo::new(&["block-review", "revise"]);
    let output = repo.run(&["run", "design", "--from-phase", "3"]);
    let mut state: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(state["paused"], "Choose encoding");
    assert_eq!(state["action"], "review");
    assert_eq!(state["roadmap"]["revisions"], 0);
    assert_eq!(state["findings"][0]["id"], "S1");
    assert_eq!(state["findings"][0]["detail"], "Which encoding?");
    let path = repo.repo.join(".git/loop-exec/state.json");
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved, state);

    // Simulate a pause saved by the previous controller.
    state["findings"] = serde_json::json!([]);
    fs::write(path, state.to_string()).unwrap();
    let status: serde_json::Value = serde_json::from_str(&repo.run(&["status"])).unwrap();
    assert_eq!(status, saved);
    repo.run(&["resume", "Use UTF-8"]);
    repo.finished();
}

#[test]
fn revises_spec_before_first_implementation() {
    let repo = Repo::new(&["revise"]);
    repo.run(&["run", "design", "--from-phase", "3"]);
    repo.finished();
    let calls = repo.read("calls");
    let before_code = calls.split_once("implement worker").unwrap().0;
    assert_eq!(before_code.matches("plan planner high").count(), 2);
    assert_eq!(before_code.matches("review planner medium").count(), 2);
}

#[test]
fn silent_agent_retries_with_partial_work_and_diagnostics() {
    let repo = Repo::new(&["stall", "short-timeout"]);
    repo.run(&["run", "design"]);
    repo.finished();
    assert_eq!(repo.read("calls").matches("implement ").count(), 2);
    assert!(
        repo.read("retry")
            .contains("Agent stalled after 1s without output")
    );
}

#[test]
fn output_keeps_a_long_attempt_alive() {
    let repo = Repo::new(&["heartbeat", "short-timeout"]);
    repo.run(&["run", "design"]);
    repo.finished();
    assert_eq!(repo.read("calls").matches("implement ").count(), 1);
}
