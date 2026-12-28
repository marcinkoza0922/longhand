//! Structured Codex handoffs, transcripts and bounded failure evidence.

use crate::{Action, State, plan::Plan};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::BTreeSet,
    env,
    fs::{self, File},
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
    process::{Command, Stdio},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    id: String,
    detail: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Complete,
    Blocked,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub status: Status,
    pub summary: String,
    pub findings: Vec<Finding>,
}

impl Report {
    fn read(path: &Path, review: bool) -> Result<Self> {
        let report: Self = serde_json::from_slice(&fs::read(path)?)?;
        report.validate(review)?;
        Ok(report)
    }

    fn validate(&self, review: bool) -> Result<()> {
        ensure!(!self.summary.trim().is_empty(), "Missing report summary");
        ensure!(review || self.findings.is_empty(), "Unexpected findings");
        let mut ids = BTreeSet::new();
        for finding in &self.findings {
            ensure!(
                !finding.id.trim().is_empty()
                    && !finding.detail.trim().is_empty()
                    && ids.insert(&finding.id),
                "Missing or duplicate finding"
            );
        }
        Ok(())
    }
}

fn schema() -> serde_json::Value {
    json!({"type":"object","additionalProperties":false,"required":["status","summary","findings"],"properties":{
        "status":{"type":"string","enum":["complete","blocked"]},
        "summary":{"type":"string"},
        "findings":{"type":"array","items":{"type":"object","additionalProperties":false,"required":["id","detail"],"properties":{"id":{"type":"string"},"detail":{"type":"string"}}}}
    }})
}

pub fn excerpt(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(8192)))?;
    let mut bytes = Vec::new();
    file.take(8192).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn launch(
    command: &mut Command,
    log: &Path,
    idle: Option<std::time::Duration>,
) -> Result<bool> {
    let file = File::create(log)?;
    file.try_lock()?;
    #[cfg(unix)]
    if idle.is_some() {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command
        .stdout(file.try_clone()?)
        .stderr(file.try_clone()?)
        .spawn()?;
    let status = match idle {
        Some(limit) => crate::watchdog::wait(&mut child, &file, limit)?,
        None => child.wait()?,
    };
    writeln!(&file, "\n{status}")?;
    Ok(status.success())
}

impl State {
    pub fn load(path: &Path) -> Result<Self> {
        let mut state: Self = serde_json::from_slice(&fs::read(path)?)?;
        // Older controllers saved only the summary of a blocked review.
        // Missing or invalid transcripts must never prevent a resume.
        if matches!(state.action, Action::Review | Action::Recheck)
            && state.findings.is_empty()
            && let Some(summary) = &state.paused
            && summary == &state.diagnostics
            && let Ok(report) = Report::read(
                &state
                    .directory
                    .join(format!("attempt-{}.json", state.attempts)),
                true,
            )
            && matches!(report.status, Status::Blocked)
            && report.summary == *summary
        {
            state.findings = report.findings;
        }
        Ok(state)
    }

    fn prompt(&self) -> Result<String> {
        let action = serde_json::to_value(self.action)?;
        let action = action.as_str().context("Invalid action")?;
        let base = self.roadmap.as_ref().map_or(&self.base, |r| &r.phase_base);
        let instructions = match self.action {
            Action::Review if self.roadmap.as_ref().is_some_and(|r| r.reviewing_spec) => {
                "Review the plan file only against the roadmap and current code. Implementation has not started yet."
            }
            Action::Plan => {
                "Read the design and repository guidance. Write only the spec and ordered phases in the plan file. Reuse source material by reference. For small work include tasks now. Format: {\"requirements\":[\"R1 ...\",\"R2 ...\"],\"acceptance\":[\"...\"],\"phases\":[{\"title\":\"...\",\"tasks\":[{\"title\":\"...\",\"requirements\":[1],\"tests\":\"...\",\"manual\":\"...\"}]}]}. Use empty tasks arrays for deferred phases."
            }
            Action::Tasks => {
                "Read the current code. Fill only the specified empty phase tasks array with coherent, independently testable tasks. Include requirement numbers, tests and manual updates. Avoid mechanical steps."
            }
            Action::Implement => {
                "Implement exactly this task and run focused tests. Include the relevant manual updates."
            }
            Action::Repair => {
                "Fix the verification failures. Run focused tests and report results."
            }
            Action::Review => {
                "Independently compare the cumulative diff from base to HEAD with the original design and spec. Check coverage, regressions, tests, documentation and maintainability. Return actionable findings with stable IDs."
            }
            Action::Correct => "Fix the related findings together and run focused tests.",
            Action::Recheck => {
                "Review the correction diff from correction base to HEAD for resolution and regressions. Keep unresolved finding IDs, report new issues with distinct IDs."
            }
            Action::Check | Action::Complete => anyhow::bail!("No agent for this action"),
        };
        let mut prompt = format!(
            "Action: {action}\nDesign: {}\nPlan: {}\nPhase: {}\nBase: {}\nCorrection base: {:?}\n{instructions}\nRead AGENTS.md and relevant design and plan material. Preserve partial work. Do not commit, push, merge, delegate or change Git metadata. Report complete only after finishing, blocked for missing decisions. Include a nonempty summary and findings (empty except reviews).\n",
            self.design, self.plan, self.phase, base, self.correction_base
        );
        prompt.push_str(&self.scope()?);
        for decision in &self.guidance {
            prompt.push_str(&format!("Operator guidance: {decision}\n"));
        }
        if self.action == Action::Implement {
            let plan = self.committed_plan()?;
            let task = plan
                .phase(self.phase)?
                .tasks
                .get(self.task - 1)
                .context("Missing task")?;
            prompt.push_str(&format!("Task: {}\n", serde_json::to_string(task)?));
        }
        prompt.push_str(&format!(
            "Findings: {}\nPrevious diagnostics:\n{}",
            serde_json::to_string(&self.findings)?,
            self.diagnostics
        ));
        Ok(prompt)
    }

    pub fn agent(&self, idle: Option<std::time::Duration>) -> Result<Report> {
        let read_only = matches!(self.action, Action::Review | Action::Recheck);
        let sol = matches!(
            self.action,
            Action::Implement | Action::Repair | Action::Correct
        ) && self.failures < 2
            && self.repair_streak < 3;
        let model = if sol {
            env::var("LOOP_EXEC_SOL").unwrap_or_else(|_| "gpt-6.2-sol".into())
        } else {
            env::var("LOOP_EXEC_ASTRA").unwrap_or_else(|_| "gpt-6.3-astra".into())
        };
        let effort = if self.action == Action::Plan || self.failures >= 2 || self.repair_streak >= 3
        {
            "high"
        } else {
            "medium"
        };
        let prefix = self.directory.join(format!("attempt-{}", self.attempts));
        let output = prefix.with_extension("json");
        let schema_path = prefix.with_extension("schema.json");
        let log = prefix.with_extension("log");
        let prompt = prefix.with_extension("prompt");
        fs::write(&schema_path, serde_json::to_vec(&schema())?)?;
        fs::write(&prompt, self.prompt()?)?;
        let mut command =
            Command::new(env::var_os("LOOP_EXEC_CODEX").unwrap_or_else(|| "codex".into()));
        command
            .current_dir(&self.worktree)
            .args([
                "exec",
                "--model",
                &model,
                "--effort",
                effort,
                "--no-subagents",
                "--cd",
            ])
            .arg(&self.worktree)
            .args([
                "--sandbox",
                if read_only {
                    "read-only"
                } else {
                    "workspace-write"
                },
                "--output-schema",
            ])
            .arg(schema_path)
            .arg("--output-last-message")
            .arg(&output)
            .arg("-")
            .stdin(Stdio::from(File::open(prompt)?));
        ensure!(
            launch(&mut command, &log, idle)?,
            "Agent exited unsuccessfully"
        );
        Report::read(&output, read_only)
    }

    pub fn committed_plan(&self) -> Result<Plan> {
        Plan::parse(
            self.git(&["show", &format!("{}:{}", self.head, self.plan)])?
                .as_bytes(),
        )
    }
}
