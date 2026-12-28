//! Select a contiguous suffix of numbered Markdown headings and preserve it across resumes.

use crate::{Action, State, git};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize)]
pub struct Roadmap {
    pub number: usize,
    pub headings: Vec<String>,
    pub reviewing_spec: bool,
    pub revisions: usize,
    pub phase_base: String,
}

impl Roadmap {
    pub fn load(root: &Path, design: &str, base: &str, first: usize) -> Result<Self> {
        let target = format!("{base}:{design}");
        let file = if git::git(root, &["cat-file", "-t", &target])? == "tree" {
            format!("{target}/README.md")
        } else {
            target
        };
        let contents = git::git(root, &["show", &file])?;
        let headings = Self::parse(&contents, first)?;
        Ok(Self {
            number: first,
            headings,
            reviewing_spec: false,
            revisions: 0,
            phase_base: base.into(),
        })
    }

    fn parse(contents: &str, first: usize) -> Result<Vec<String>> {
        let mut headings = Vec::new();
        for line in contents.lines() {
            let Some((number, title)) = line.strip_prefix("## ").and_then(|s| s.split_once(". "))
            else {
                continue;
            };
            let Ok(n) = number.parse::<usize>() else {
                continue;
            };
            if n < first {
                continue;
            }
            ensure!(
                first.checked_add(headings.len()) == Some(n) && !title.trim().is_empty(),
                "Expected consecutive numbered roadmap headings starting at {first}, found {line}"
            );
            headings.push(line.to_owned());
        }
        ensure!(
            !headings.is_empty(),
            "Missing roadmap heading '## {first}. Title'"
        );
        Ok(headings)
    }
}

impl State {
    pub fn scope(&self) -> Result<String> {
        let Some(roadmap) = &self.roadmap else {
            return Ok(String::new());
        };
        let heading = roadmap.headings.first().context("Missing roadmap phase")?;
        let instruction = if roadmap.reviewing_spec {
            "Review the proposed specification before any implementation. Check coverage against this heading, feasibility, compatibility, recovery, tests, documentation and repository guidance. Return actionable findings for deficiencies."
        } else if self.action == Action::Plan {
            "Write a detailed implementation specification in the plan, resolving the roadmap's required design questions. Inspect code and investigate feasibility where needed. Include writer workflow, scope, unchanged behavior, compatibility, failure handling, keyboard use, performance, tests and manual changes where applicable. If revising, address every finding. Commit nothing. Independent spec review follows."
        } else {
            "Follow the reviewed specification for this heading only."
        };
        Ok(format!(
            "Roadmap heading: {heading}\nThe operator requested automatic progression from the selected phase through the remaining roadmap. Earlier headings are context only. Later headings get separate specs and reviews. Respect explicit prerequisites and exclusions. Flag missing decisions or evidence as blocked. {instruction}\n"
        ))
    }

    pub fn next_heading(&mut self) {
        let Some(roadmap) = &mut self.roadmap else {
            return;
        };
        if self.action != Action::Complete || roadmap.headings.len() <= 1 {
            return;
        }
        roadmap.headings.remove(0);
        roadmap.number += 1;
        roadmap.phase_base.clone_from(&self.head);
        roadmap.revisions = 0;
        self.plan = format!("loop-plans/{}-{}.json", self.id, roadmap.number);
        self.phase = 1;
        self.task = 1;
        self.round = 0;
        self.repairs = 0;
        self.final_check = false;
        self.checking_correction = false;
        self.correction_base = None;
        self.findings.clear();
        self.diagnostics.clear();
        self.action = Action::Plan;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_skipped_phases() {
        assert!(Roadmap::parse("## 1. Start\n## 3. Later", 2).is_err());
        assert!(Roadmap::parse("## 2. Start\n## 4. Later", 2).is_err());
        assert!(Roadmap::parse("## 2. Start", 3).is_err());
    }
}
