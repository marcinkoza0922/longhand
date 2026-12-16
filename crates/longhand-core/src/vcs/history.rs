//! Reading the project's history for the History tab
//! (`docs/design/version-control/milestone-9.md#history`): the commits, of
//! the whole project or of one file, a file as it was in a commit, and what
//! a commit changed.
//!
//! These are free functions over the project root rather than methods of
//! [`super::Vcs`], so the app can read history on a background thread
//! without holding the lock its commits take.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet};
use std::path::Path;

use gix::ObjectId;
use gix::objs::tree::EntryKind;

use super::tree::tree_files;
use super::{Author, vcs};
use crate::Result;

/// One commit, as a row of the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitInfo {
    /// The full hex id.
    pub id: String,
    /// The message's first line.
    pub summary: String,
    /// The whole message, trimmed.
    pub message: String,
    pub author: Author,
    /// When it was committed: seconds since the Unix epoch, and the offset
    /// from UTC it was made in, in seconds.
    pub time: i64,
    pub offset: i32,
    /// The agent's slug, if an agent made it ([`Author::agent`]).
    pub agent: Option<String>,
}

/// Commits, newest first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Log {
    pub commits: Vec<CommitInfo>,
    /// There are older commits than the limit let through.
    pub truncated: bool,
}

/// How a commit changed a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Modified,
    Deleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    /// Relative to the project root, with `/` separators.
    pub path: String,
    pub kind: ChangeKind,
}

/// The commits reachable from HEAD, newest first (by commit time, as
/// `git log` orders them), at most `limit`. With `path`, only those that
/// changed that file compared with their first parent (a root commit
/// changed every file it has). No commits yet: an empty log.
pub fn log(root: &Path, path: Option<&str>, limit: usize) -> Result<Log> {
    let repo = gix::open(root).map_err(vcs)?;
    let Ok(head) = repo.head_id() else { return Ok(Log::default()) };
    let mut walk = Walk::new(&repo, head.detach())?;
    let mut entries: HashMap<ObjectId, Option<ObjectId>> = HashMap::new();
    let mut out = Log::default();
    while let Some(id) = walk.next()? {
        let commit = repo.find_commit(id).map_err(vcs)?;
        if let Some(path) = path {
            let mine = entry_in(&repo, id, path, &mut entries)?;
            let parent = match commit.parent_ids().next() {
                Some(parent) => entry_in(&repo, parent.detach(), path, &mut entries)?,
                None => None,
            };
            if mine == parent {
                continue;
            }
        }
        if out.commits.len() == limit {
            out.truncated = true;
            break;
        }
        out.commits.push(info(&commit)?);
    }
    Ok(out)
}

/// Recover the exact prose a fact referred to. The hash is of the
/// editor text, so skip metadata and decode each distinct blob only once.
/// As in History, a scene's previous IDs aren't followed.
pub fn source_prose(root: &Path, scene: &crate::Slug, hash: &str) -> Result<Option<String>> {
    let repo = gix::open(root).map_err(vcs)?;
    let Ok(head) = repo.head_id() else { return Ok(None) };
    let path = format!("{}/{scene}.html", crate::scene::SCENES_DIR);
    let mut walk = Walk::new(&repo, head.detach())?;
    let mut blobs = HashSet::new();
    while let Some(id) = walk.next()? {
        let tree = repo.find_commit(id).map_err(vcs)?.tree().map_err(vcs)?;
        let Some(entry) = tree.lookup_entry_by_path(&path).map_err(vcs)? else { continue };
        if !entry.mode().is_blob() || !blobs.insert(entry.object_id()) {
            continue;
        }
        let blob = entry.object().map_err(vcs)?;
        if let Ok(text) = std::str::from_utf8(&blob.data)
            && let Some((_, prose)) = crate::scene::SceneFile::parts(text)
            && crate::story::stale::prose_hash(&prose) == hash
        {
            return Ok(Some(prose));
        }
    }
    Ok(None)
}

/// HEAD's commit as a full hex id; `None` before the first commit or if
/// the repository can't be read. Cheap: History checks it to follow
/// commits made outside the app.
pub fn head_id(root: &Path) -> Option<String> {
    let repo = gix::open(root).ok()?;
    repo.head_id().ok().map(|id| id.to_string())
}

/// The commit `id` (a full hex id), as a history row.
pub fn commit_info(root: &Path, id: &str) -> Result<CommitInfo> {
    let repo = gix::open(root).map_err(vcs)?;
    let commit = repo.find_commit(resolve(&repo, id)?).map_err(vcs)?;
    info(&commit)
}

/// A file's contents as of a commit; `None` if it didn't exist there.
pub fn file_at(root: &Path, commit: &str, path: &str) -> Result<Option<Vec<u8>>> {
    let repo = gix::open(root).map_err(vcs)?;
    let id = resolve(&repo, commit)?;
    blob_at(&repo, id, path)
}

/// Write a file as it was in `commit` over the work tree's copy. Returns
/// `false`, writing nothing, if it didn't exist there.
pub fn restore_file(root: &Path, commit: &str, path: &str) -> Result<bool> {
    let Some(bytes) = file_at(root, commit, path)? else { return Ok(false) };
    let target = root.join(path);
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| crate::Error::io(dir, e))?;
    }
    crate::fsutil::write_atomic(&target, &bytes)?;
    Ok(true)
}

/// A file's contents as of the first parent of `commit`: before the commit
/// changed it. `None` if it didn't exist then, or `commit` has no parent.
pub fn file_before(root: &Path, commit: &str, path: &str) -> Result<Option<Vec<u8>>> {
    let repo = gix::open(root).map_err(vcs)?;
    let id = resolve(&repo, commit)?;
    match first_parent(&repo, id)? {
        Some(parent) => blob_at(&repo, parent, path),
        None => Ok(None),
    }
}

/// The files `commit` added, changed and deleted compared with its first
/// parent, by path.
pub fn changes(root: &Path, commit: &str) -> Result<Vec<FileChange>> {
    let repo = gix::open(root).map_err(vcs)?;
    let id = resolve(&repo, commit)?;
    let after = files_of(&repo, id)?;
    let before = match first_parent(&repo, id)? {
        Some(parent) => files_of(&repo, parent)?,
        None => BTreeMap::new(),
    };
    let mut out = Vec::new();
    for (path, entry) in &after {
        match before.get(path) {
            None => out.push(FileChange { path: path.clone(), kind: ChangeKind::Added }),
            Some(old) if old != entry => out.push(FileChange { path: path.clone(), kind: ChangeKind::Modified }),
            Some(_) => {}
        }
    }
    for path in before.keys().filter(|p| !after.contains_key(*p)) {
        out.push(FileChange { path: path.clone(), kind: ChangeKind::Deleted });
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

/// A commit's full hex id, checked to name an object in the repository.
pub(super) fn resolve(repo: &gix::Repository, id: &str) -> Result<ObjectId> {
    let id = ObjectId::from_hex(id.trim().as_bytes()).map_err(vcs)?;
    repo.find_commit(id).map_err(vcs)?;
    Ok(id)
}

pub(super) fn first_parent(repo: &gix::Repository, id: ObjectId) -> Result<Option<ObjectId>> {
    let commit = repo.find_commit(id).map_err(vcs)?;
    Ok(commit.parent_ids().next().map(|p| p.detach()))
}

pub(super) fn blob_at(repo: &gix::Repository, commit: ObjectId, path: &str) -> Result<Option<Vec<u8>>> {
    let commit = repo.find_commit(commit).map_err(vcs)?;
    let tree = commit.tree().map_err(vcs)?;
    let Some(entry) = tree.lookup_entry_by_path(path).map_err(vcs)? else { return Ok(None) };
    if entry.mode().is_tree() {
        return Ok(None);
    }
    let blob = repo.find_blob(entry.object_id()).map_err(vcs)?;
    Ok(Some(blob.data.clone()))
}

pub(super) fn files_of(repo: &gix::Repository, commit: ObjectId) -> Result<BTreeMap<String, (EntryKind, ObjectId)>> {
    let tree = repo.find_commit(commit).map_err(vcs)?.tree_id().map_err(vcs)?.detach();
    tree_files(repo, tree)
}

/// The blob id at `path` in `commit`'s tree, remembered by commit.
fn entry_in(
    repo: &gix::Repository,
    commit: ObjectId,
    path: &str,
    seen: &mut HashMap<ObjectId, Option<ObjectId>>,
) -> Result<Option<ObjectId>> {
    if let Some(entry) = seen.get(&commit) {
        return Ok(*entry);
    }
    let tree = repo.find_commit(commit).map_err(vcs)?.tree().map_err(vcs)?;
    let entry = tree.lookup_entry_by_path(path).map_err(vcs)?.filter(|e| !e.mode().is_tree()).map(|e| e.object_id());
    seen.insert(commit, entry);
    Ok(entry)
}

fn info(commit: &gix::Commit<'_>) -> Result<CommitInfo> {
    let raw = commit.message_raw().map_err(vcs)?.to_string();
    let message = raw.trim().to_owned();
    let summary = message.lines().next().unwrap_or_default().trim().to_owned();
    let signature = commit.author().map_err(vcs)?;
    let author = Author { name: signature.name.to_string(), email: signature.email.to_string() };
    let time = commit.time().map_err(vcs)?;
    let agent = author.agent_slug().map(str::to_owned);
    Ok(CommitInfo { id: commit.id.to_string(), summary, message, author, time: time.seconds, offset: time.offset, agent })
}

/// Commits reachable from a tip, newest first: a queue ordered by commit
/// time, each commit visited once.
struct Walk<'r> {
    repo: &'r gix::Repository,
    queue: BinaryHeap<Queued>,
    seen: HashSet<ObjectId>,
}

#[derive(PartialEq, Eq)]
struct Queued {
    time: i64,
    id: ObjectId,
}

impl Ord for Queued {
    fn cmp(&self, other: &Self) -> Ordering {
        self.time.cmp(&other.time).then_with(|| self.id.cmp(&other.id))
    }
}

impl PartialOrd for Queued {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<'r> Walk<'r> {
    fn new(repo: &'r gix::Repository, tip: ObjectId) -> Result<Self> {
        let mut walk = Self { repo, queue: BinaryHeap::new(), seen: HashSet::new() };
        walk.push(tip)?;
        Ok(walk)
    }

    fn push(&mut self, id: ObjectId) -> Result<()> {
        if self.seen.insert(id) {
            let time = self.repo.find_commit(id).map_err(vcs)?.time().map_err(vcs)?.seconds;
            self.queue.push(Queued { time, id });
        }
        Ok(())
    }

    fn next(&mut self) -> Result<Option<ObjectId>> {
        let Some(Queued { id, .. }) = self.queue.pop() else { return Ok(None) };
        let parents: Vec<ObjectId> =
            self.repo.find_commit(id).map_err(vcs)?.parent_ids().map(|p| p.detach()).collect();
        for parent in parents {
            self.push(parent)?;
        }
        Ok(Some(id))
    }
}
