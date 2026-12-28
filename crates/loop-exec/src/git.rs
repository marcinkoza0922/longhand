//! Local worktree management and recovery of a validated commit.

use crate::{Pending, State};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{Component, Path},
    process::Command,
};

pub fn git(dir: &Path, args: &[&str]) -> Result<String> {
    for variable in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
        "GIT_OBJECT_DIRECTORY",
        "GIT_NAMESPACE",
    ] {
        ensure!(
            std::env::var_os(variable).is_none(),
            "Unset {variable} before running loop-exec"
        );
    }
    let out = Command::new("git")
        .current_dir(dir)
        .args(["--literal-pathspecs", "-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()?;
    ensure!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8(out.stdout)?
        .trim_end_matches('\n')
        .to_owned())
}

pub fn root() -> Result<(std::path::PathBuf, std::path::PathBuf)> {
    let root = std::env::current_dir()?;
    ensure!(
        Path::new(&git(&root, &["rev-parse", "--show-toplevel"])?) == root,
        "Run from the repository root"
    );
    let dir = Path::new(&git(&root, &["rev-parse", "--absolute-git-dir"])?).join("loop-exec");
    fs::create_dir_all(&dir)?;
    Ok((root, dir))
}

pub fn create(root: &Path, state: &State) -> Result<()> {
    let design = Path::new(&state.design);
    ensure!(
        design
            .components()
            .all(|p| matches!(p, Component::Normal(_)))
            && !state.design.is_empty(),
        "Use a repository-relative design path"
    );
    let kind = git(
        root,
        &[
            "cat-file",
            "-t",
            &format!("{}:{}", state.base, state.design),
        ],
    )?;
    ensure!(
        matches!(kind.as_str(), "tree" | "blob"),
        "Expected tracked design file or directory"
    );
    ensure!(!state.worktree.try_exists()?, "Worktree already exists");
    git(
        root,
        &[
            "worktree",
            "add",
            "-b",
            &state.branch,
            state.worktree.to_str().context("Non-UTF8 worktree")?,
            &state.base,
        ],
    )?;
    ensure!(
        state
            .worktree
            .join(design)
            .canonicalize()?
            .starts_with(&state.worktree),
        "Design outside worktree"
    );
    ensure!(
        !state.worktree.join(&state.plan).try_exists()?,
        "Plan already exists"
    );
    let plans = state.worktree.join("loop-plans");
    ensure!(
        !plans.try_exists()? || plans.symlink_metadata()?.is_dir(),
        "Expected a regular loop-plans directory"
    );
    state.clean()
}

impl State {
    pub fn git(&self, args: &[&str]) -> Result<String> {
        git(&self.worktree, args)
    }

    pub fn clean(&self) -> Result<()> {
        ensure!(
            self.git(&[
                "status",
                "--porcelain",
                "--untracked-files=all",
                "--ignore-submodules=none"
            ])?
            .is_empty(),
            "Unexpected worktree edits"
        );
        Ok(())
    }

    pub fn reconcile(&mut self) -> Result<()> {
        ensure!(
            self.git(&["symbolic-ref", "HEAD"])? == format!("refs/heads/{}", self.branch),
            "Unexpected branch"
        );
        let mut head = self.git(&["rev-parse", "HEAD"])?;
        if let Some(pending) = &self.pending {
            if head == self.head {
                ensure!(
                    self.git(&["write-tree"])? == pending.tree,
                    "Unexpected staged changes"
                );
                head = self.git(&[
                    "commit-tree",
                    &pending.tree,
                    "-p",
                    &self.head,
                    "-m",
                    &format!("Loop execution {}", pending.task),
                    "-m",
                    &format!("Loop-Task: {}", pending.task),
                ])?;
                self.git(&[
                    "update-ref",
                    "-m",
                    &format!("Loop execution {}", pending.task),
                    &format!("refs/heads/{}", self.branch),
                    &head,
                    &self.head,
                ])?;
            }
            let expected = format!(
                "{} {}\nLoop execution {}\n\nLoop-Task: {}",
                self.head, pending.tree, pending.task, pending.task
            );
            ensure!(
                self.git(&["log", "-1", "--format=%P %T%n%B", &head])? == expected,
                "Unexpected commit"
            );
            ensure!(self.git(&["rev-parse", "HEAD"])? == head, "Unexpected HEAD");
            self.head = head;
            self.advance()?;
            self.pending = None;
            self.save()?;
        } else {
            ensure!(head == self.head, "Unexpected HEAD");
        }
        Ok(())
    }

    pub fn commit(&mut self) -> Result<()> {
        self.git(&["add", "-A", "--", "."])?;
        let tree = self.git(&["write-tree"])?;
        ensure!(
            tree != self.git(&["rev-parse", "HEAD^{tree}"])?,
            "No changes to commit"
        );
        let changed = self.git(&["diff", "--cached", "--name-only", "-z", "--no-renames"])?;
        let planning = matches!(self.action, crate::Action::Plan | crate::Action::Tasks);
        ensure!(
            if planning {
                changed == format!("{}\0", self.plan)
            } else {
                !changed.split('\0').any(|name| name == self.plan)
            },
            "Unexpected changes to plan or other files"
        );
        let raw = self.git(&["diff", "--cached", "--raw", "--no-renames", "-z"])?;
        ensure!(
            !raw.split('\0').step_by(2).any(|entry| entry
                .trim_start_matches(':')
                .split_whitespace()
                .take(2)
                .any(|mode| mode == "160000")),
            "Unexpected submodule changes"
        );
        self.pending = Some(Pending {
            tree,
            task: self.identifier(),
        });
        self.save()?;
        self.reconcile()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Action;
    use tempfile::TempDir;

    fn fixture() -> (TempDir, State) {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("project");
        fs::create_dir(&root).unwrap();
        git(&root, &["init"]).unwrap();
        git(&root, &["config", "user.name", "Test"]).unwrap();
        git(&root, &["config", "user.email", "test@example.invalid"]).unwrap();
        fs::write(root.join("design.md"), "Design").unwrap();
        git(&root, &["add", "design.md"]).unwrap();
        git(&root, &["commit", "-m", "Initial", "--no-gpg-sign"]).unwrap();
        let mut state = State::new(&root, &root.join(".git"), "design.md".into(), None).unwrap();
        let plan = state.worktree.join(&state.plan);
        fs::create_dir_all(plan.parent().unwrap()).unwrap();
        fs::write(plan,r#"{"requirements":["R1 Test"],"acceptance":["Works"],"phases":[{"title":"First","tasks":[]}]}"#).unwrap();
        state.commit().unwrap();
        (parent, state)
    }

    #[test]
    fn recovers_commit_before_state_transition() {
        let (_parent, mut state) = fixture();
        let committed = state.head.clone();
        state.head = state.base.clone();
        state.action = Action::Plan;
        state.pending = Some(Pending {
            tree: state.git(&["write-tree"]).unwrap(),
            task: "plan".into(),
        });
        state.reconcile().unwrap();
        assert_eq!(state.head, committed);
        assert_eq!(state.action, Action::Tasks);
        assert!(state.pending.is_none());
        state.reconcile().unwrap();
        assert_eq!(state.git(&["rev-list", "--count", "HEAD"]).unwrap(), "2");
    }

    #[test]
    fn rejects_same_task_with_a_different_tree() {
        let (_parent, mut state) = fixture();
        state.head = state.base.clone();
        state.action = Action::Plan;
        state.pending = Some(Pending {
            tree: state.git(&["rev-parse", "HEAD~1^{tree}"]).unwrap(),
            task: "plan".into(),
        });
        assert!(state.reconcile().is_err());
        assert_eq!(state.head, state.base);
        assert!(state.pending.is_some());
    }
}
