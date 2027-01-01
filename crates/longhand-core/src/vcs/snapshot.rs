//! Named whole-project drafts. The catalogue is committed *after* the
//! draft and is read directly, independently of History's walk limit.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Author, CommitOutcome, Vcs, history, vcs};
use crate::fsutil::write_atomic;
use crate::manifest::{MANIFEST_FILE, Versioning};
use crate::structure::STRUCTURE_FILE;
use crate::{Error, Result};

mod compare;
mod copy;
pub mod submission;
pub use compare::{Comparison, DocumentChange, compare, uncommitted};
pub(super) use compare::{stationary, place};
pub use copy::{open_copy, open_revision};

#[cfg(test)]
mod tests;

pub const CATALOGUE: &str = "snapshots.jsonl";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub id: Uuid,
    pub name: String,
    pub time: i64,
    pub commit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission: Option<submission::Summary>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub held_back: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<String>,
}

/// Newest first, including snapshots whose commits didn't travel with
/// the folder (for example, in a history-free archive).
pub fn list(root: &Path) -> Result<Vec<(Snapshot, bool)>> {
    let (_, mut drafts) = catalogue(root)?;
    if root.join(".git").is_dir() {
        drafts.extend(read_catalogue(&root.join(RECOVERY))?.1);
    }
    drafts.extend(submission::list(root)?);
    drafts.sort_by_key(|draft| draft.time);
    if drafts.is_empty() {
        return Ok(Vec::new());
    }
    let repo = gix::open(root).ok();
    Ok(drafts
        .into_iter()
        .rev()
        .map(|draft| {
            let available = repo.as_ref().is_some_and(|repo| {
                history::resolve(repo, &draft.commit)
                    .is_ok_and(|id| repo.find_commit(id).is_ok_and(|commit| commit.tree().is_ok()))
            });
            (draft, available)
        })
        .collect())
}

fn catalogue(root: &Path) -> Result<(Option<String>, Vec<Snapshot>)> {
    read_catalogue(&root.join(CATALOGUE))
}

// A fast-forward must end at the fetched tip. Committing a new catalogue
// line on each computer after every update would keep them out of sync.
const RECOVERY: &str = ".git/longhand-recovery.jsonl";

pub(super) fn record_recovery(root: &Path, draft: &Snapshot) -> Result<()> {
    let path = root.join(RECOVERY);
    let mut text = read_catalogue(&path)?.0.unwrap_or_default();
    text.push_str(&serde_json::to_string(draft).map_err(|e| Error::serialize("snapshot", e))?);
    text.push('\n');
    write_atomic(&path, text.as_bytes())
}

fn read_catalogue(path: &Path) -> Result<(Option<String>, Vec<Snapshot>)> {
    let text = match fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_file() => return Err(Error::Invalid(format!("{CATALOGUE} must be a regular file"))),
        Ok(_) => crate::fsutil::read_to_string(path)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((None, Vec::new())),
        Err(e) => return Err(Error::io(path, e)),
    };
    let mut drafts = Vec::new();
    let mut ids = BTreeSet::new();
    for (ix, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let draft: Snapshot =
            serde_json::from_str(line).map_err(|e| Error::parse(path, format!("line {}: {e}", ix + 1)))?;
        if !ids.insert(draft.id) {
            return Err(Error::parse(path, format!("duplicate snapshot ID {}", draft.id)));
        }
        drafts.push(draft);
    }
    Ok((Some(text), drafts))
}

impl Vcs {
    /// Freeze the revision before starting a slow export. Only publish its
    /// name with `record_snapshot` once the export actually succeeded.
    pub fn prepare_snapshot(
        &mut self,
        name: &str,
        author: &Author,
        limits: &Versioning,
    ) -> Result<(Snapshot, CommitOutcome)> {
        let name = name.trim();
        if name.is_empty() || name.lines().count() != 1 {
            return Err(Error::Invalid("Give the snapshot a name on one line.".into()));
        }
        let (_, drafts) = catalogue(&self.root)?;
        let mut ignored = Vec::new();
        let (head, outcome) = self.commit_worktree(None, author, limits, Some(&mut ignored))?;
        let repo = gix::open(&self.root).map_err(vcs)?;
        let mut files = history::files_of(&repo, head)?;
        for path in [MANIFEST_FILE, STRUCTURE_FILE] {
            if !files.contains_key(path) {
                return Err(Error::Invalid(format!("The snapshot needs {path}. Check ignored and held-back files.")));
            }
        }
        // Naming a draft changes only the catalogue. Repeated names for
        // that same tree should refer to the same complete revision.
        files.remove(CATALOGUE);
        let mut commit = head;
        if outcome.commit.is_none()
            && let Some(last) = drafts.last()
            && let Ok(id) = history::resolve(&repo, &last.commit)
            && let Ok(mut previous) = history::files_of(&repo, id)
        {
            previous.remove(CATALOGUE);
            if files == previous {
                commit = id;
            }
        }
        ignored.sort();
        let snapshot = Snapshot {
            id: Uuid::new_v4(),
            name: name.to_owned(),
            time: jiff::Timestamp::now().as_second(),
            commit: commit.to_string(),
            submission: None,
            held_back: outcome.held_back.iter().map(|f| f.path.clone()).collect(),
            ignored,
        };
        Ok((snapshot, outcome))
    }

    /// Only commit the catalogue. Edits since preparation belong to a
    /// later draft, and other snapshots may have been added meanwhile.
    pub fn record_snapshot(&mut self, draft: &Snapshot, author: &Author, limits: &Versioning) -> Result<CommitOutcome> {
        let repo = gix::open(&self.root).map_err(vcs)?;
        history::resolve(&repo, &draft.commit)?;
        let (before, drafts) = catalogue(&self.root)?;
        if drafts.iter().any(|d| d.id == draft.id) {
            return Err(Error::Invalid("That snapshot is already recorded.".into()));
        }
        let mut text = before.clone().unwrap_or_default();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&serde_json::to_string(draft).map_err(|e| Error::serialize("snapshot", e))?);
        text.push('\n');
        let message = format!("Saved snapshot “{}”", draft.name);
        self.publish(CATALOGUE, before, text, &message, author, limits)
    }

    fn publish(
        &mut self, file: &str, before: Option<String>, text: String, message: &str, author: &Author, limits: &Versioning,
    ) -> Result<CommitOutcome> {
        let repo = gix::open(&self.root).map_err(vcs)?;
        let path = self.root.join(file);
        write_atomic(&path, text.as_bytes())?;
        let result = self.commit_paths(&[file], message, author, None, limits).and_then(|out| {
            out.commit.as_ref().ok_or_else(|| {
                Error::Invalid(format!(
                    "{file} was ignored or held back. Check the project's version control settings."
                ))
            })?;
            Ok(out)
        });
        // A failure writing the index can happen *after* HEAD advanced.
        // Never roll back a committed line or another writer's changes.
        if result.is_err()
            && fs::read_to_string(&path).as_ref().ok() == Some(&text)
            && let Ok(head) = repo.head_id()
            && let Ok(contents) = history::blob_at(&repo, head.detach(), file)
            && contents.as_deref() != Some(text.as_bytes())
        {
            if let Some(before) = before {
                write_atomic(&path, before.as_bytes())?;
            } else {
                fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
            }
        }
        result
    }
}

/// Enumerate excluded directories only for recovery reports, never
/// following links or descending into a nested repository's metadata.
pub(super) fn list_ignored(root: &Path, rel: String, out: &mut Vec<String>) -> Result<()> {
    let mut stack = vec![root.join(rel)];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|e| Error::io(&dir, e))?;
        for entry in entries {
            let entry = entry.map_err(|e| Error::io(&dir, e))?;
            let path = entry.path();
            if entry.file_type().map_err(|e| Error::io(&path, e))?.is_dir()
                && !entry.file_name().eq_ignore_ascii_case(".git")
            {
                stack.push(path);
            } else {
                out.push(path.strip_prefix(root).unwrap_or(&path).display().to_string());
            }
        }
    }
    Ok(())
}
