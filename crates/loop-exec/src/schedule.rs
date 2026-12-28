//! Sequential action selection, retries, phase checks and review rounds.

use crate::{
    Action, State,
    agent::{self, Status},
    plan::Plan,
};
use anyhow::{Context, Result, ensure};
use std::{env, fs::File, path::Path, process::Command};

impl State {
    pub fn max_failures(&self) -> usize {
        if matches!(
            self.action,
            Action::Implement | Action::Repair | Action::Correct
        ) {
            3
        } else {
            2
        }
    }

    pub fn identifier(&self) -> String {
        let task: String = match self.action {
            Action::Plan => "plan".into(),
            Action::Tasks => format!("phase-{}-plan", self.phase),
            Action::Implement => format!("phase-{}-task-{}", self.phase, self.task),
            Action::Repair => format!("phase-{}-repair-{}", self.phase, self.repairs),
            Action::Correct => format!("correction-{}", self.round),
            Action::Review | Action::Recheck | Action::Check | Action::Complete => String::new(),
        };
        match &self.roadmap {
            Some(r) => format!("roadmap-{}-{task}-v{}", r.number, r.revisions + 1),
            None => task,
        }
    }

    fn select_task(&mut self) -> Result<()> {
        let plan = self.committed_plan()?;
        let phase = plan.phase(self.phase)?;
        self.action = if phase.tasks.is_empty() {
            Action::Tasks
        } else if self.task > phase.tasks.len() {
            Action::Check
        } else {
            Action::Implement
        };
        Ok(())
    }

    pub fn advance(&mut self) -> Result<()> {
        self.dirty = false;
        self.failures = 0;
        self.diagnostics.clear();
        match self.action {
            Action::Plan if self.roadmap.is_some() => {
                if let Some(r) = &mut self.roadmap {
                    r.reviewing_spec = true;
                }
                self.action = Action::Review;
            }
            Action::Plan | Action::Tasks => self.select_task()?,
            Action::Implement => {
                self.task += 1;
                self.select_task()?;
            }
            Action::Correct => {
                self.checking_correction = true;
                self.action = Action::Check;
            }
            Action::Repair => self.action = Action::Check,
            Action::Review | Action::Recheck | Action::Check | Action::Complete => {
                anyhow::bail!("Unexpected commit")
            }
        }
        Ok(())
    }

    fn verified(&mut self) -> Result<()> {
        self.repair_streak = 0;
        self.failures = 0;
        self.diagnostics.clear();
        if self.final_check {
            self.action = Action::Complete;
            self.next_heading();
        } else if self.checking_correction {
            self.checking_correction = false;
            self.action = Action::Recheck;
        } else if self.phase == self.committed_plan()?.phases.len() {
            self.action = Action::Review;
        } else {
            self.phase += 1;
            self.task = 1;
            self.select_task()?;
        }
        Ok(())
    }

    fn check(&mut self) -> Result<()> {
        self.checks += 1;
        self.save()?;
        let path = self.directory.join(format!("check-{}.log", self.checks));
        let mut failures = Vec::new();
        for args in [
            &["nextest", "run", "--profile", "agent"][..],
            &["xtask", "lint"],
            &["lint-rs"],
        ] {
            let mut command =
                Command::new(env::var_os("LOOP_EXEC_CARGO").unwrap_or_else(|| "cargo".into()));
            command.current_dir(&self.worktree).args(args);
            let log =
                path.with_extension(format!("{}.log", args.first().context("Missing command")?));
            if !agent::launch(&mut command, &log, None)? {
                failures.push(format!(
                    "{args:?} ({})\n{}",
                    log.display(),
                    agent::excerpt(&log)?
                ));
            }
            self.reconcile()?;
            self.clean()?;
        }
        if failures.is_empty() {
            return self.verified();
        }
        self.repairs += 1;
        self.repair_streak += 1;
        if self.repair_streak > 3 {
            self.paused = Some("Verification still fails after three repairs".into());
        }
        if self.final_check {
            self.final_check = false;
        }
        self.diagnostics = failures.join("\n");
        self.action = Action::Repair;
        self.failures = 0;
        Ok(())
    }

    fn validate_edit(&self) -> Result<()> {
        let path = self.worktree.join(&self.plan);
        if self.action == Action::Plan {
            Plan::read(&path)?;
        } else if self.action == Action::Tasks {
            Plan::read(&path)?.validate_extension(&self.committed_plan()?, self.phase)?;
        }
        ensure!(
            !self
                .git(&["status", "--porcelain", "--untracked-files=all"])?
                .is_empty(),
            "Agent made no changes"
        );
        Ok(())
    }

    fn review(&mut self, report: agent::Report) -> Result<()> {
        self.failures = 0;
        self.diagnostics.clear();
        self.findings = report.findings;
        if let Some(r) = &mut self.roadmap
            && r.reviewing_spec
        {
            if self.findings.is_empty() {
                r.reviewing_spec = false;
                self.select_task()?;
            } else if r.revisions >= 2 {
                self.paused = Some("Unresolved spec findings after two revisions".into());
            } else {
                r.revisions += 1;
                r.reviewing_spec = false;
                self.action = Action::Plan;
            }
            return Ok(());
        }
        if self.findings.is_empty() {
            self.final_check = true;
            self.action = Action::Check;
        } else if self.round >= 2 {
            self.paused = Some("Unresolved findings after two correction rounds".into());
        } else {
            self.round += 1;
            self.correction_base = Some(self.head.clone());
            self.action = Action::Correct;
        }
        Ok(())
    }

    fn attempt(&mut self, idle: Option<std::time::Duration>) -> Result<()> {
        self.attempts += 1;
        self.dirty = !matches!(self.action, Action::Review | Action::Recheck);
        self.save()?;
        let result = self.agent(idle);
        self.reconcile()?;
        if !self.dirty {
            self.clean()?;
        }
        let outcome = result.and_then(|report| {
            if matches!(report.status, Status::Complete) && self.dirty {
                self.validate_edit()?;
            }
            Ok(report)
        });
        match outcome {
            Err(error) => {
                let log = self
                    .directory
                    .join(format!("attempt-{}.log", self.attempts));
                self.failures += 1;
                self.diagnostics =
                    format!("{error:#}\n{}", agent::excerpt(&log).unwrap_or_default());
                if self.failures >= self.max_failures() {
                    self.paused = Some("Agent retries exhausted".into());
                }
            }
            Ok(report) if matches!(report.status, Status::Blocked) => {
                // A blocked edit or recheck can still need the previous review.
                if !report.findings.is_empty() {
                    self.findings = report.findings;
                }
                self.paused = Some(report.summary.clone());
                self.diagnostics = report.summary;
            }
            Ok(report) if !self.dirty => self.review(report)?,
            Ok(_) => self.commit()?,
        }
        Ok(())
    }

    pub fn execute(&mut self, pause: &Path, plan_only: bool) -> Result<()> {
        let idle = crate::watchdog::timeout()?;
        let limit = env::var("LOOP_EXEC_LIMIT").map_or(Ok(usize::MAX), |value| value.parse())?;
        while self.paused.is_none() {
            if self.action == Action::Check && self.checks > 0 {
                for step in ["nextest", "xtask", "lint-rs"] {
                    let log = self
                        .directory
                        .join(format!("check-{}.{step}.log", self.checks));
                    if log.try_exists()? {
                        File::open(log)?
                            .try_lock()
                            .context("Verification still running")?;
                    }
                }
            }
            if self.attempts > 0 {
                let log = self
                    .directory
                    .join(format!("attempt-{}.log", self.attempts));
                if log.try_exists()? {
                    File::open(log)?.try_lock().context("Agent still running")?;
                }
            }
            self.reconcile()?;
            if !self.dirty {
                self.clean()?;
            }
            if self.action == Action::Complete {
                break;
            }
            if plan_only && self.action != Action::Plan {
                self.paused = Some("Initial planning complete".into());
            } else if pause.try_exists()? {
                self.paused = Some("Pause requested".into());
            } else if self.action == Action::Check {
                self.check()?;
            } else if self.attempts >= limit {
                self.paused = Some("Invocation limit reached".into());
            } else {
                self.attempt(idle)?;
            }
            self.save()?;
        }
        Ok(())
    }
}
