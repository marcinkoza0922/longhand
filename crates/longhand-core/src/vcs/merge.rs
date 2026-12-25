//! Check the current branch against origin without touching the index,
//! HEAD or working files. Saved edits participate in the preview even
//! before Longhand's idle commit. Only the confirmed result is installed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use gix::objs::tree::EntryKind;
use gix::{ObjectId, Repository};
use uuid::Uuid;

use super::history::{self, CommitInfo};
use super::remote::{self, REMOTE, run};
use super::{HeldBack, Vcs, hold_back, vcs};
use crate::manifest::{MANIFEST_FILE, Manifest};
use crate::{Error, Result};

mod combine;
mod install;
mod review;
#[cfg(test)]
mod tests;
mod validate;

pub use install::{Prepared, agent_access, recover};
pub use review::{Document, Side, Versions};

type Entry = (EntryKind, ObjectId);
type Files = BTreeMap<String, Entry>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Update {
    Current,
    LocalOnly,
    FastForward,
    Merge,
}

#[derive(Clone)]
pub struct Preview {
    root: PathBuf,
    branch: String,
    origin: String,
    head: ObjectId,
    tip: ObjectId,
    project: Uuid,
    saved: Saved,
    documents: Vec<Document>,
    local: Vec<CommitInfo>,
    incoming: Vec<CommitInfo>,
    update: Update,
}

#[derive(Clone)]
struct Saved {
    files: Files,
    dirty: bool,
    held: Vec<HeldBack>,
    ignored: Vec<String>,
}

fn stale() -> Error {
    vcs("The project or remote changed since the preview. Check for changes again.")
}

fn branch(root: &Path) -> Result<String> {
    let name =
        run(root, &["symbolic-ref", "--quiet", "HEAD"]).map_err(|_| vcs("Check for changes needs a local branch."))?;
    name.trim().strip_prefix("refs/heads/").map(str::to_owned).ok_or_else(stale)
}

fn tracking(root: &Path, branch: &str) -> Result<ObjectId> {
    let name = format!("refs/remotes/{REMOTE}/{branch}");
    let id = run(root, &["rev-parse", "--verify", &name])?;
    ObjectId::from_hex(id.trim().as_bytes()).map_err(vcs)
}

fn unique(repo: &Repository, root: &Path, tip: ObjectId, other: ObjectId) -> Result<Vec<CommitInfo>> {
    let ids = run(root, &["rev-list", &format!("{other}..{tip}")])?;
    ids.lines()
        .map(|line| {
            let commit = repo.find_commit(history::resolve(repo, line)?).map_err(vcs)?;
            history::info(&commit)
        })
        .collect()
}

fn files(repo: &Repository, id: ObjectId) -> Result<Files> {
    let files = history::files_of(repo, id)?;
    for (path, (kind, _)) in &files {
        if !matches!(kind, EntryKind::Blob | EntryKind::BlobExecutable)
            || path.contains('\\')
            || !path.split('/').all(crate::fsutil::ordinary_name)
        {
            return Err(vcs(format!("Unsafe project file {path:?}")));
        }
    }
    Ok(files)
}

fn manifest(repo: &Repository, tree: &Files) -> Result<Manifest> {
    let (_, id) = tree.get(MANIFEST_FILE).ok_or_else(|| vcs("Missing longhand.toml"))?;
    let blob = repo.find_blob(*id).map_err(vcs)?;
    toml::from_str(std::str::from_utf8(&blob.data).map_err(vcs)?).map_err(|e| Error::parse(MANIFEST_FILE, e))
}

/// Start with an empty hash cache even when the size and timestamp of
/// a file haven't changed. Don't admit ignored or held-back destinations.
fn capture(root: &Path, repo: &Repository, head: &Files) -> Result<Saved> {
    let mut work = Vcs { root: root.to_owned(), hashes: Default::default() };
    let limits: Manifest = toml::from_str(&crate::fsutil::read_to_string(&root.join(MANIFEST_FILE))?)
        .map_err(|e| Error::parse(MANIFEST_FILE, e))?;
    let mut ignored = Vec::new();
    let mut scanned = work.scan_reporting(repo, head, Some(&mut ignored))?;
    let held = hold_back(&mut scanned, head, &limits.versioning);
    let mut files = Files::new();
    for file in scanned {
        let id = work.blob_id(repo, &file)?;
        files.insert(file.path, (file.kind, id));
    }
    if let Some(path) = ignored.iter().find(|path| head.contains_key(*path)) {
        return Err(vcs(format!("Tracked file {path} is now ignored or a link. Check it first.")));
    }
    ignored.sort();
    Ok(Saved { dirty: files != *head, files, held, ignored })
}

/// Fetch exactly the branch Push sends, even when origin's default
/// branch differs. Never fall back to a stale tracking ref on failure.
pub fn check(root: &Path) -> Result<Preview> {
    if !remote::git_available() {
        return Err(vcs(remote::PushError::NoGit));
    }
    let origin = remote::remote_url(root)?.ok_or_else(|| vcs(remote::PushError::NoRemote))?;
    let branch = branch(root)?;
    let spec = format!("+refs/heads/{branch}:refs/remotes/{REMOTE}/{branch}");
    run(root, &["fetch", "--no-tags", "--no-recurse-submodules", "--no-write-fetch-head", REMOTE, &spec])?;
    let _access = agent_access(root)?;
    let repo = gix::open(root).map_err(vcs)?;
    let head = repo.head_id().map_err(vcs)?.detach();
    let tip = tracking(root, &branch)?;
    let bases = run(root, &["merge-base", "--all", &head.to_string(), &tip.to_string()])
        .map_err(|_| vcs("Unrelated histories. Check the remote in Version control settings."))?;
    if bases.lines().count() != 1 {
        return Err(vcs("Multiple common ancestors. Merge this history with Git."));
    }
    let base = history::resolve(&repo, &bases)?;
    let before = files(&repo, base)?;
    let committed = files(&repo, head)?;
    let incoming = files(&repo, tip)?;
    let saved = capture(root, &repo, &committed)?;
    let project = manifest(&repo, &saved.files)?.id;
    for tree in [&before, &committed, &incoming] {
        if manifest(&repo, tree)?.id != project {
            return Err(vcs("These are different Longhand projects. Check the remote."));
        }
    }
    let update = if tip == base {
        if head == tip && !saved.dirty { Update::Current } else { Update::LocalOnly }
    } else if head == base && !saved.dirty {
        Update::FastForward
    } else {
        Update::Merge
    };
    let local = unique(&repo, root, head, tip)?;
    let commits = unique(&repo, root, tip, head)?;
    let documents = review::compare(&repo, &before, &saved.files, &incoming, &local, &commits)?;
    Ok(Preview {
        root: root.to_owned(),
        branch,
        origin,
        head,
        tip,
        project,
        saved,
        update,
        documents,
        local,
        incoming: commits,
    })
}

impl Preview {
    pub fn update(&self) -> Update {
        self.update
    }

    pub fn local(&self) -> &[CommitInfo] {
        &self.local
    }

    pub fn incoming(&self) -> &[CommitInfo] {
        &self.incoming
    }

    pub fn uncommitted(&self) -> bool {
        self.saved.dirty
    }

    pub fn documents(&self) -> &[Document] {
        &self.documents
    }

    pub fn choose(&mut self, index: usize, side: Side) {
        if let Some(doc) = self.documents.get_mut(index).filter(|d| d.conflict()) {
            doc.choice = Some(side);
        }
    }

    pub fn unresolved(&self) -> usize {
        self.documents.iter().filter(|d| d.conflict() && d.choice.is_none()).count()
    }

    /// Runs in the background on confirmation. No system Git checkout
    /// and no conflict text, even in the isolated validation directory.
    pub fn prepare(self) -> Result<Prepared> {
        if self.incoming.is_empty() {
            return Err(vcs("No incoming changes."));
        }
        if self.unresolved() != 0 {
            return Err(vcs("Choose a version for every conflict first."));
        }
        let repo = gix::open(&self.root).map_err(vcs)?;
        let mut result = self.saved.files.clone();
        for doc in &self.documents {
            if let Some(entry) = doc.result() {
                result.insert(doc.path.clone(), entry);
            } else {
                result.remove(&doc.path);
            }
        }
        validate::project(&repo, &result, self.project)?;
        let reference = format!("refs/heads/{}", self.branch);
        let remote = run(&self.root, &["ls-remote", "--exit-code", REMOTE, &reference])?;
        if remote.split_whitespace().next() != Some(self.tip.to_string().as_str()) {
            return Err(stale());
        }
        Ok(Prepared { preview: self, result })
    }
}
