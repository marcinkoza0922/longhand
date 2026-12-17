//! Git object plumbing through `gix`: reading the files of a tree, writing
//! a tree and a commit on top of HEAD, and spelling paths as git does.

use std::collections::BTreeMap;
use std::path::Path;

use gix::ObjectId;
use gix::objs::tree::EntryKind;

use super::{Author, vcs};
use crate::Result;

/// All files in HEAD's tree, by path; none if there is no commit yet.
pub(super) fn head_files(repo: &gix::Repository, head_commit: Option<ObjectId>) -> Result<BTreeMap<String, (EntryKind, ObjectId)>> {
    match head_commit {
        Some(_) => tree_files(repo, repo.head_tree_id().map_err(vcs)?.detach()),
        None => Ok(BTreeMap::new()),
    }
}

/// Write a tree of `files` and commit it on top of `parent`, moving HEAD,
/// and reset the index to the new tree.
pub(super) fn write_commit(
    repo: &gix::Repository,
    files: &BTreeMap<String, (EntryKind, ObjectId)>,
    message: &str,
    author: &Author,
    committer: &Author,
    parent: Option<ObjectId>,
) -> Result<ObjectId> {
    let tree = write_tree(repo, files)?;

    let now = gix::date::Time::now_local_or_utc();
    let signature = |who: &Author| gix::actor::Signature {
        name: who.name.as_str().into(),
        email: who.email.as_str().into(),
        time: now,
    };
    let (author, committer) = (signature(author), signature(committer));
    let (mut author_time, mut committer_time) = Default::default();
    let commit = repo
        .commit_as(committer.to_ref(&mut committer_time), author.to_ref(&mut author_time), "HEAD", message, tree, parent)
        .map_err(vcs)?
        .detach();

    // Keep the index in step with HEAD, so `git status` in the folder
    // shows a clean tree instead of every file as staged for deletion.
    reset_index(repo, tree)?;
    Ok(commit)
}

pub(super) fn write_tree(repo: &gix::Repository, files: &BTreeMap<String, (EntryKind, ObjectId)>) -> Result<ObjectId> {
    let mut editor = repo.empty_tree().edit().map_err(vcs)?;
    for (path, (kind, id)) in files {
        editor.upsert(path.as_str(), *kind, *id).map_err(vcs)?;
    }
    Ok(editor.write().map_err(vcs)?.detach())
}

pub(super) fn reset_index(repo: &gix::Repository, tree: ObjectId) -> Result<()> {
    let mut index = repo.index_from_tree(&tree).map_err(vcs)?;
    index.write(Default::default(), Default::default()).map_err(vcs)
}

/// A relative path as git spells it (`/`-separated, no `.` parts); `None`
/// for an absolute path or one that leaves the root.
pub(super) fn relative_slash_path(path: &Path) -> Option<String> {
    use std::path::Component;
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_str()?),
            Component::CurDir => {}
            Component::Prefix(_) | Component::RootDir | Component::ParentDir => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// All files in `tree`, by path.
pub(super) fn tree_files(repo: &gix::Repository, tree: ObjectId) -> Result<BTreeMap<String, (EntryKind, ObjectId)>> {
    let tree = repo.find_tree(tree).map_err(vcs)?;
    let mut recorder = gix::traverse::tree::Recorder::default();
    tree.traverse().breadthfirst(&mut recorder).map_err(vcs)?;
    recorder
        .records
        .into_iter()
        .filter(|e| !e.mode.is_tree())
        .map(|e| Ok((std::str::from_utf8(&e.filepath).map_err(vcs)?.to_owned(), (e.mode.kind(), e.oid))))
        .collect()
}
