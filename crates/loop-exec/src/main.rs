//! Local, resumable execution of a tracked design in a disposable worktree.

mod agent;
mod git;
mod plan;
mod roadmap;
mod schedule;
mod watchdog;

use agent::Finding;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    path::PathBuf,
};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Action {
    Plan,
    Tasks,
    Implement,
    Check,
    Repair,
    Review,
    Correct,
    Recheck,
    Complete,
}

#[derive(Serialize, Deserialize)]
struct Pending {
    tree: String,
    task: String,
}

#[derive(Serialize, Deserialize)]
struct State {
    roadmap: Option<roadmap::Roadmap>,
    id: Uuid,
    branch: String,
    worktree: PathBuf,
    base: String,
    head: String,
    design: String,
    plan: String,
    phase: usize,
    task: usize,
    action: Action,
    attempts: usize,
    failures: usize,
    round: usize,
    repairs: usize,
    repair_streak: usize,
    checks: usize,
    findings: Vec<Finding>,
    paused: Option<String>,
    pending: Option<Pending>,
    diagnostics: String,
    guidance: Vec<String>,
    directory: PathBuf,
    dirty: bool,
    final_check: bool,
    checking_correction: bool,
    correction_base: Option<String>,
}

impl State {
    fn new(
        root: &std::path::Path,
        dir: &std::path::Path,
        design: String,
        first: Option<usize>,
    ) -> Result<Self> {
        let id = Uuid::new_v4();
        let base = git::git(root, &["rev-parse", "HEAD"])?;
        let worktree = root
            .parent()
            .context("Missing parent")?
            .join(format!("loop-exec-{id}"));
        let directory = dir.join(id.to_string());
        fs::create_dir(&directory)?;
        let state = Self {
            roadmap: first
                .map(|n| roadmap::Roadmap::load(root, &design, &base, n))
                .transpose()?,
            id,
            branch: format!("loop-exec/{id}"),
            worktree,
            head: base.clone(),
            base,
            design,
            plan: format!("loop-plans/{id}.json"),
            directory,
            phase: 1,
            task: 1,
            action: Action::Plan,
            attempts: 0,
            failures: 0,
            round: 0,
            repairs: 0,
            checks: 0,
            findings: vec![],
            paused: None,
            pending: None,
            diagnostics: String::new(),
            guidance: Vec::new(),
            dirty: false,
            final_check: false,
            checking_correction: false,
            correction_base: None,
            repair_streak: 0,
        };
        git::create(root, &state)?;
        Ok(state)
    }

    fn save(&self) -> Result<()> {
        let dir = self.directory.parent().context("Missing state directory")?;
        let tmp = dir.join("state.tmp");
        let file = File::create(&tmp)?;
        serde_json::to_writer_pretty(&file, self)?;
        file.sync_all()?;
        fs::rename(tmp, dir.join("state.json"))?;
        Ok(())
    }
}

fn main() -> Result<()> {
    let mut args: Vec<_> = env::args().skip(1).collect();
    let first = match args.as_slice() {
        [_, _, flag, n] if flag == "--from-phase" => Some(n.parse::<usize>()?),
        _ => None,
    };
    if first.is_some() {
        args.truncate(2);
    }
    let (root, dir) = git::root()?;
    let path = dir.join("state.json");
    let pause = dir.join("pause");
    match args.as_slice() {
        [cmd] if cmd == "status" => {
            println!("{}", serde_json::to_string_pretty(&State::load(&path)?)?);
            return Ok(());
        }
        [cmd] if cmd == "pause" => {
            File::create(pause)?;
            return Ok(());
        }
        _ => {}
    }
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("lock"))?;
    lock.try_lock().context("A writer is already active")?;
    let mut state = match args.as_slice() {
        [cmd, design] if cmd == "run" || cmd == "plan" => {
            if path.try_exists()? {
                let old: State = serde_json::from_slice(&fs::read(&path)?)?;
                ensure!(old.action == Action::Complete, "An active run exists");
            }
            State::new(&root, &dir, design.trim_end_matches('/').to_owned(), first)?
        }
        [cmd] | [cmd, _] if cmd == "resume" && first.is_none() => {
            let mut state = State::load(&path)?;
            if let Some(answer) = args.get(1) {
                state.guidance.push(answer.clone());
            }
            if state.failures >= state.max_failures() {
                state.failures = 0;
            }
            state.paused = None;
            state
        }
        _ => bail!(
            "Usage: cargo loop-exec run DESIGN [--from-phase N] | plan DESIGN [--from-phase N] | status | pause | resume [GUIDANCE]"
        ),
    };
    if pause.try_exists()? {
        fs::remove_file(&pause)?;
    }
    state.save()?;
    let result = state.execute(&pause, args.first().is_some_and(|cmd| cmd == "plan"));
    if let Err(error) = &result {
        state.paused = Some(format!("{error:#}"));
    }
    state.save()?;
    println!("{}", serde_json::to_string_pretty(&state)?);
    result
}
