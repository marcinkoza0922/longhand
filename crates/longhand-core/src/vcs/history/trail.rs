//! Follow one document backwards. Only an addition can be a rename. A
//! creation ends this branch of the walk, even if its name was used before.

use std::collections::HashMap;
use std::path::Path;

use gix::objs::tree::EntryKind;
use gix::{ObjectId, Repository};

use super::{Queued, Walk, files_of, under_current_id, vcs};
use crate::Result;

/// The file at a History row, and the name to use in its first parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub path: String,
    pub moved_from: Option<String>,
    pub ambiguous: bool,
}

const MOVE: &str = "Longhand-Move: ";

/// A folder move covers its descendants. JSON keeps newlines and other
/// punctuation in names separate from the rest of the commit message.
pub fn move_message(summary: &str, from: &str, to: &str) -> String {
    let pair = serde_json::json!([from, to]);
    let summary = summary.replace(['\n', '\r'], " ");
    format!("{summary}\n\n{MOVE}{pair}")
}

pub(in crate::vcs) fn moves_message(summary: &str, moves: &[(String, String)]) -> String {
    let mut message = summary.replace(['\n', '\r'], " ");
    message.push('\n');
    for pair in moves {
        message.push_str(&format!("\n{MOVE}{}", serde_json::json!(pair)));
    }
    message
}

pub(in crate::vcs) fn recorded(message: &str, path: &str) -> Option<String> {
    message.lines().skip(2).map_while(|line| line.strip_prefix(MOVE)).find_map(|line| {
        let [from, to]: [String; 2] = serde_json::from_str(line).ok()?;
        let rest = path.strip_prefix(&to)?;
        (rest.is_empty() || rest.starts_with('/')).then(|| format!("{from}{rest}"))
    })
}

fn entry(commit: &gix::Commit<'_>, path: &str) -> Result<Option<ObjectId>> {
    let tree = commit.tree().map_err(vcs)?;
    let entry = tree.lookup_entry_by_path(path).map_err(vcs)?;
    Ok(entry.filter(|e| e.mode().is_blob()).map(|e| e.object_id()))
}

/// Paths travel down *their own* branch. A merge can have a different
/// earlier name in each parent. Show its diff against the first as usual.
pub(super) fn visit(
    repo: &Repository,
    tip: ObjectId,
    path: &str,
    deleted: bool,
    mut visit: impl FnMut(&gix::Commit<'_>, Version, Option<ObjectId>) -> Result<bool>,
) -> Result<()> {
    let mut walk = Walk::new(repo, tip)?;
    let head = entry(&repo.find_commit(tip).map_err(vcs)?, path)?;
    if head.is_none() && !deleted {
        // An uncommitted addition may be reusing a long-deleted name.
        return Ok(());
    }
    let mut pending = HashMap::from([(tip, (path.to_owned(), head))]);
    while let Some(Queued { id, .. }) = walk.queue.pop() {
        let Some((path, here)) = pending.remove(&id) else { continue };
        let commit = repo.find_commit(id).map_err(vcs)?;
        let mut version = Version { path: path.clone(), moved_from: None, ambiguous: false };
        let mut changed = here.is_some();
        for (index, parent) in commit.parent_ids().enumerate() {
            let parent = parent.detach();
            let before = entry(&repo.find_commit(parent).map_err(vcs)?, &path)?;
            if index == 0 {
                changed = here != before;
            }
            let (old, blob) = if let (Some(blob), None) = (here, before) {
                match previous(repo, &commit, parent, &path, blob, index == 0)? {
                    Origin::Moved(old, blob) => {
                        if index == 0 {
                            version.moved_from = Some(old.clone());
                        }
                        (old, Some(blob))
                    }
                    Origin::Ambiguous => {
                        version.ambiguous = true;
                        continue;
                    }
                    Origin::Added => continue,
                }
            } else {
                (path.clone(), before)
            };
            if !walk.seen.contains(&parent) {
                walk.push(parent)?;
                pending.insert(parent, (old, blob));
            }
        }
        if changed && !visit(&commit, version, here)? {
            break;
        }
    }
    Ok(())
}

enum Origin {
    Moved(String, ObjectId),
    Ambiguous,
    Added,
}

/// Notes and research move between folders. Typed documents change IDs
/// within their own directory. Never match a blob across document kinds.
fn related(path: &str, other: &str) -> bool {
    if sheet(path) {
        return sheet(other);
    }
    if crate::items::ItemPath::parse(path).is_some() {
        return crate::items::ItemPath::parse(other).is_some();
    }
    let (path, other) = (Path::new(path), Path::new(other));
    path.parent() == other.parent() && path.extension() == other.extension()
}

fn sheet(path: &str) -> bool {
    path.starts_with("codex/") && path.ends_with(".md")
}

fn conversion(from: &str, to: &str) -> bool {
    (sheet(from) && to.starts_with("notes/")) || (sheet(to) && from.starts_with("notes/"))
}

fn previous(
    repo: &Repository, commit: &gix::Commit<'_>, parent: ObjectId, path: &str, blob: ObjectId, first: bool,
) -> Result<Origin> {
    let before = files_of(repo, parent)?;
    let after = files_of(repo, commit.id)?;
    let removed = |old: &str| related(path, old) && !after.contains_key(old);
    if first && let Some(old) = recorded(&commit.message_raw().map_err(vcs)?.to_string(), path)
        && !after.contains_key(&old) && (related(path, &old) || conversion(&old, path))
        && let Some((kind, id)) = before.get(&old)
        && matches!(kind, EntryKind::Blob | EntryKind::BlobExecutable)
    {
        return Ok(Origin::Moved(old, *id));
    }
    // A match must be unique in both directions. Two identical additions
    // cannot both inherit a single deletion.
    let mut previous = None;
    for (old, (kind, id)) in &before {
        if matches!(kind, EntryKind::Blob | EntryKind::BlobExecutable) && removed(old) && equivalent(repo, old, *id, path, blob)? {
            if previous.is_some() {
                return Ok(Origin::Ambiguous);
            }
            previous = Some((old, *id));
        }
    }
    let Some((old, id)) = previous else { return Ok(Origin::Added) };
    for (new, (kind, new_id)) in &after {
        if new != path && matches!(kind, EntryKind::Blob | EntryKind::BlobExecutable) && !before.contains_key(new) && related(path, new)
            && equivalent(repo, old, id, new, *new_id)?
        {
            return Ok(Origin::Ambiguous);
        }
    }
    Ok(Origin::Moved(old.clone(), id))
}

fn equivalent(repo: &Repository, old: &str, a: ObjectId, new: &str, b: ObjectId) -> Result<bool> {
    if a == b {
        return Ok(true);
    }
    if new.starts_with("research/") || new.starts_with("notes/") {
        return Ok(false);
    }
    let left = repo.find_blob(a).map_err(vcs)?;
    let right = repo.find_blob(b).map_err(vcs)?;
    Ok(under_current_id(&left.data, old, new).is_some_and(|text| text.as_bytes() == right.data))
}
