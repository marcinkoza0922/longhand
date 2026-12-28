//! The committed specification and its ordered implementation tasks.

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    requirements: Vec<String>,
    acceptance: Vec<String>,
    pub phases: Vec<Phase>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    pub title: String,
    pub tasks: Vec<Task>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    title: String,
    requirements: Vec<usize>,
    tests: String,
    manual: String,
}

impl Plan {
    pub fn read(path: &Path) -> Result<Self> {
        ensure!(
            path.symlink_metadata()?.is_file(),
            "Expected regular plan file"
        );
        Self::parse(&fs::read(path)?)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let plan: Self = serde_json::from_slice(bytes)?;
        for (i, req) in plan.requirements.iter().enumerate() {
            ensure!(
                req.strip_prefix(&format!("R{} ", i + 1))
                    .is_some_and(|s| !s.trim().is_empty()),
                "Expected numbered requirement R{}",
                i + 1
            );
        }
        ensure!(
            !plan.requirements.is_empty()
                && !plan.phases.is_empty()
                && !plan.acceptance.is_empty()
                && plan.acceptance.iter().all(|s| !s.trim().is_empty()),
            "Missing requirements, acceptance criteria or phases"
        );
        for phase in &plan.phases {
            ensure!(!phase.title.trim().is_empty(), "Missing phase title");
            for task in &phase.tasks {
                ensure!(
                    [&task.title, &task.tests, &task.manual]
                        .iter()
                        .all(|s| !s.trim().is_empty()),
                    "Missing task title, tests or manual guidance"
                );
                ensure!(
                    !task.requirements.is_empty()
                        && task
                            .requirements
                            .iter()
                            .all(|n| (1..=plan.requirements.len()).contains(n)),
                    "Invalid requirement reference"
                );
            }
        }
        Ok(plan)
    }

    pub fn phase(&self, n: usize) -> Result<&Phase> {
        self.phases
            .get(
                n.checked_sub(1)
                    .ok_or_else(|| anyhow::anyhow!("Invalid phase"))?,
            )
            .ok_or_else(|| anyhow::anyhow!("Missing phase {n}"))
    }

    pub fn validate_extension(mut self, old: &Self, phase: usize) -> Result<()> {
        ensure!(
            old.phase(phase)?.tasks.is_empty() && !self.phase(phase)?.tasks.is_empty(),
            "Expected tasks for phase {phase}"
        );
        self.phases
            .get_mut(phase - 1)
            .expect("phase checked above")
            .tasks
            .clear();
        ensure!(&self == old, "Only the current phase tasks may change");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deferred_tasks_cannot_rewrite_requirements() {
        let old = Plan {
            requirements: vec!["R1 original".into()],
            acceptance: vec!["works".into()],
            phases: vec![Phase {
                title: "First".into(),
                tasks: vec![],
            }],
        };
        let new = Plan {
            requirements: vec!["R1 different".into()],
            acceptance: vec!["works".into()],
            phases: vec![Phase {
                title: "First".into(),
                tasks: vec![Task {
                    title: "Add".into(),
                    requirements: vec![1],
                    tests: "run".into(),
                    manual: "update".into(),
                }],
            }],
        };
        assert!(new.validate_extension(&old, 1).is_err());
    }
}
