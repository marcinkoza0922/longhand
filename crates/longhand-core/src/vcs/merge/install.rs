//! Install a validated tree. The branch is the commit point. Before it
//! advances, an interruption rolls back. Afterwards only the index and
//! journal cleanup can remain. Recovery never replaces a third version.

use std::fs::{self, File};
use std::io::Write as _;
use std::path::Path;

use gix::refs::transaction::{PreviousValue, RefEdit};
use serde::{Deserialize, Serialize};

use super::{Entry, EntryKind, Error, Files, ObjectId, Preview, Repository, Result, Update, Uuid, Vcs};
use super::{branch, capture, files, history, manifest, remote, run, stale, tracking, vcs};
use crate::fsutil::write_atomic;
use crate::vcs::snapshot::{self, Snapshot};
use crate::vcs::{CommitOutcome, is_executable, tree};

const JOURNAL: &str = ".git/longhand-update.json";

pub struct Prepared {
    pub(super) preview: Preview,
    pub(super) result: Files,
}

#[derive(Serialize, Deserialize)]
struct Journal {
    branch: String,
    before: String,
    after: String,
}

fn lock(root: &Path, exclusive: bool) -> Result<File> {
    let path = root.join(".git/longhand-update.lock");
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|e| Error::io(&path, e))?;
    let result = if exclusive { file.try_lock() } else { file.try_lock_shared() };
    result.map_err(|e| vcs(format!("Project update in progress. Try again shortly. {e}")))?;
    Ok(file)
}

/// Hold through refresh and the entire MCP call, including its writes.
pub fn agent_access(root: &Path) -> Result<Option<File>> {
    // A missing repository must not disable agent tools. They already
    // retain pending work across a failed commit. No update can run here.
    if !root.join(".git").is_dir() {
        return Ok(None);
    }
    let guard = lock(root, false)?;
    if root.join(JOURNAL).exists() {
        return Err(vcs("Reopen the project to recover an interrupted update."));
    }
    Ok(Some(guard))
}

impl Prepared {
    /// The caller has saved both panes and holds the workspace's VCS lock.
    pub fn apply(self, work: &mut Vcs) -> Result<CommitOutcome> {
        let p = self.preview;
        let root = work.root();
        if root != p.root {
            return Err(stale());
        }
        let _guard = lock(root, true)?;
        let repo = gix::open(root).map_err(vcs)?;
        if root.join(JOURNAL).exists()
            || branch(root)? != p.branch
            || repo.head_id().map_err(vcs)?.detach() != p.head
            || tracking(root, &p.branch)? != p.tip
            || remote::remote_url(root)?.as_ref() != Some(&p.origin)
        {
            return Err(stale());
        }
        if ["index.lock", "MERGE_HEAD", "CHERRY_PICK_HEAD", "rebase-apply", "rebase-merge"]
            .iter()
            .any(|name| repo.git_dir().join(name).exists())
            || run(root, &["diff-index", "--cached", "--quiet", "HEAD", "--"]).is_err()
        {
            return Err(vcs("Finish the pending Git operation or staged changes first."));
        }

        let committed = files(&repo, p.head)?;
        let saved = capture(root, &repo, &committed)?;
        if saved.files != p.saved.files {
            return Err(stale());
        }
        let incoming = files(&repo, p.tip)?;
        for path in incoming.keys().filter(|path| !committed.contains_key(*path)) {
            if saved.files.contains_key(path) {
                return Err(vcs(format!("Untracked work at {path}. Move or checkpoint it first.")));
            }
        }
        super::validate::protect_references(root, &repo, &saved.files, &self.result)?;
        preflight(root, &repo, &saved.files, &self.result)?;
        let author = work.author(&manifest(&repo, &saved.files)?.author);
        let before = if saved.dirty {
            tree::write_commit(&repo, &saved.files, "Saved local work before update", &author, &author, Some(p.head))?
        } else {
            p.head
        };
        let who = gix::actor::Signature {
            name: author.name.as_str().into(),
            email: author.email.as_str().into(),
            time: gix::date::Time::now_local_or_utc(),
        };
        let (after, summary) = match p.update {
            Update::FastForward => {
                if self.result != incoming {
                    return Err(stale());
                }
                (p.tip, "Updated from origin")
            }
            Update::Merge => {
                let message = "Merged changes from origin";
                let commit = gix::objs::Commit {
                    tree: tree::write_tree(&repo, &self.result)?,
                    parents: [before, p.tip].into_iter().collect(),
                    author: who.clone(),
                    committer: who.clone(),
                    message: message.into(),
                    encoding: None,
                    extra_headers: Default::default(),
                };
                (repo.write_object(&commit).map_err(vcs)?.detach(), message)
            }
            Update::Current | Update::LocalOnly => return Err(stale()),
        };
        let draft = Snapshot {
            name: "Before update from origin".into(),
            id: Uuid::new_v4(),
            time: jiff::Timestamp::now().as_second(),
            commit: before.to_string(),
            held_back: saved.held.iter().map(|f| f.path.clone()).collect(),
            ignored: saved.ignored,
            submission: None,
        };
        snapshot::record_recovery(root, &draft)?;
        let journal = Journal { branch: p.branch, before: before.to_string(), after: after.to_string() };
        journal.save(root)?;
        let result = journal.install(root, &repo, &saved.files, &self.result, &who);
        if let Err(e) = result {
            journal.repair(root, &repo).map_err(|error| {
                vcs(format!("{e}. Recovery needs attention. {error}. Reopen the project to retry."))
            })?;
            if repo.head_id().map_err(vcs)?.detach() != after {
                return Err(e);
            }
        }
        work.hashes.clear();
        Ok(CommitOutcome { commit: Some(after.to_string()), summary: Some(summary.to_owned()), held_back: saved.held })
    }
}

impl Journal {
    fn save(&self, root: &Path) -> Result<()> {
        write_atomic(&root.join(JOURNAL), &serde_json::to_vec(self).map_err(vcs)?)
    }

    fn install(
        &self,
        root: &Path,
        repo: &Repository,
        before: &Files,
        after: &Files,
        who: &gix::actor::Signature,
    ) -> Result<()> {
        for (path, old, new) in edits(before, after) {
            replace(root, repo, path, old, new)?;
            #[cfg(test)]
            crate::test_support::io(&root.join(path), crate::test_support::Op::Installed, |_| Ok(()))
                .map_err(|e| Error::io(root.join(path), e))?;
        }
        let old = history::resolve(repo, &self.before)?;
        let new = history::resolve(repo, &self.after)?;
        let name = repo.head_name().map_err(vcs)?.ok_or_else(stale)?;
        if name.as_bstr() != format!("refs/heads/{}", self.branch).as_bytes() {
            return Err(stale());
        }
        let expected = PreviousValue::MustExistAndMatch(gix::refs::Target::Object(old));
        let edit = RefEdit::update(name, new, expected, "Longhand: update from origin");
        repo.edit_references_as([edit], Some(who.to_ref(&mut Default::default()))).map_err(vcs)?;
        #[cfg(test)]
        crate::test_support::io(&root.join(JOURNAL), crate::test_support::Op::Advanced, |_| Ok(()))
            .map_err(|e| Error::io(root.join(JOURNAL), e))?;
        finish(root, repo, new)
    }

    fn repair(&self, root: &Path, repo: &Repository) -> Result<()> {
        let head = repo.head_id().map_err(vcs)?.detach();
        let name = repo.head_name().map_err(vcs)?.ok_or_else(stale)?;
        if name.as_bstr() != format!("refs/heads/{}", self.branch).as_bytes() {
            return Err(stale());
        }
        let old = history::resolve(repo, &self.before)?;
        let new = history::resolve(repo, &self.after)?;
        // The branch update decides whether to roll back or finish the
        // installation, even on offline restart (`docs/spec/history.md#history-027`).
        if head == old {
            for (path, updated, original) in edits(&files(repo, new)?, &files(repo, old)?) {
                if !matches_file(root, repo, path, original)? {
                    replace(root, repo, path, updated, original)?;
                }
            }
        } else if head != new {
            return Err(stale());
        }
        finish(root, repo, head)
    }
}

/// Run before loading any project file. No Git executable or network
/// required, including on the first offline launch after interruption.
pub fn recover(root: &Path) -> Result<()> {
    let path = root.join(JOURNAL);
    if !path.exists() {
        return Ok(());
    }
    let _guard = lock(root, true)?;
    let repo = gix::open(root).map_err(vcs)?;
    let journal: Journal =
        serde_json::from_str(&crate::fsutil::read_to_string(&path)?).map_err(|e| Error::parse(&path, e))?;
    journal.repair(root, &repo)
}

fn finish(root: &Path, repo: &Repository, commit: ObjectId) -> Result<()> {
    let tree = repo.find_commit(commit).map_err(vcs)?.tree_id().map_err(vcs)?.detach();
    tree::reset_index(repo, tree)?;
    let path = root.join(JOURNAL);
    fs::remove_file(&path).map_err(|e| Error::io(path, e))
}

fn edits<'a>(before: &'a Files, after: &'a Files) -> impl Iterator<Item = (&'a str, Option<Entry>, Option<Entry>)> {
    before.keys().chain(after.keys()).collect::<super::BTreeSet<_>>().into_iter().filter_map(|path| {
        let (old, new) = (before.get(path).copied(), after.get(path).copied());
        (old != new).then_some((path.as_str(), old, new))
    })
}

/// Inspect every component, including ignored paths and dangling links.
fn matches_file(root: &Path, repo: &Repository, path: &str, expected: Option<Entry>) -> Result<bool> {
    let mut target = root.to_owned();
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        if !crate::fsutil::ordinary_name(part) {
            return Err(vcs(format!("Unsafe path {path:?}")));
        }
        target.push(part);
        let meta = match fs::symlink_metadata(&target) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(expected.is_none()),
            Err(e) => return Err(Error::io(target, e)),
        };
        if parts.peek().is_some() {
            if !meta.is_dir() {
                return Err(Error::ChangedOnDisk(target));
            }
            continue;
        }
        let Some((kind, id)) = expected else { return Ok(false) };
        if !meta.is_file() || is_executable(&meta) != (kind == EntryKind::BlobExecutable) {
            return Ok(false);
        }
        let bytes = fs::read(&target).map_err(|e| Error::io(&target, e))?;
        return Ok(bytes == repo.find_blob(id).map_err(vcs)?.data);
    }
    Ok(false)
}

fn preflight(root: &Path, repo: &Repository, before: &Files, after: &Files) -> Result<()> {
    for (path, old, _) in edits(before, after) {
        if !matches_file(root, repo, path, old)? {
            return Err(Error::ChangedOnDisk(root.join(path)));
        }
    }
    Ok(())
}

fn replace(root: &Path, repo: &Repository, path: &str, old: Option<Entry>, new: Option<Entry>) -> Result<()> {
    let target = root.join(path);
    if !matches_file(root, repo, path, old)? {
        return Err(Error::ChangedOnDisk(target));
    }
    let Some((kind, id)) = new else {
        return fs::remove_file(&target).map_err(|e| Error::io(target, e));
    };
    let blob = repo.find_blob(id).map_err(vcs)?;
    let parent = target.parent().ok_or_else(stale)?;
    fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    let mut tmp = tempfile::Builder::new()
        .prefix(".longhand-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .map_err(|e| Error::io(parent, e))?;
    tmp.write_all(&blob.data).map_err(|e| Error::io(&target, e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        // Git records only the executable bit. Preserve the writer's
        // access restrictions on replacements and keep additions private.
        let access = if old.is_some() {
            fs::symlink_metadata(&target).map_err(|e| Error::io(&target, e))?.permissions().mode() & 0o666
        } else {
            0o600
        };
        let mode = if kind == EntryKind::BlobExecutable { access | 0o100 } else { access };
        tmp.as_file().set_permissions(fs::Permissions::from_mode(mode)).map_err(|e| Error::io(&target, e))?;
    }
    tmp.as_file().sync_all().map_err(|e| Error::io(&target, e))?;
    if old.is_none() {
        tmp.persist_noclobber(&target)
    } else {
        if !matches_file(root, repo, path, old)? {
            return Err(Error::ChangedOnDisk(target));
        }
        tmp.persist(&target)
    }
    .map_err(|e| Error::io(&target, e.error))?;
    Ok(())
}
