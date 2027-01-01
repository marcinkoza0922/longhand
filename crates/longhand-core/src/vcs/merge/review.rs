//! One review row per document. Read the full versions only for the
//! selected row. Preserve file identities across unambiguous moves.

use std::io::Write as _;
use std::path::Path;

use super::combine::{Options, combine};
use super::{BTreeMap, BTreeSet, CommitInfo, Entry, Files, Preview, Repository, Result, history, vcs};
use crate::Error;
use crate::scene::{SCENES_DIR, DocumentFile};
use crate::structure::{STRUCTURE_FILE, Structure};
use crate::vcs::{is_binary, snapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Local,
    Incoming,
}

#[derive(Clone)]
pub struct Document {
    pub path: String,
    pub local: String,
    pub incoming: String,
    pub(super) choice: Option<Side>,
    left: Option<Entry>,
    right: Option<Entry>,
    options: Options,
}

impl Document {
    fn entry(&self, side: Side) -> Option<Entry> {
        match side {
            Side::Local => self.left,
            Side::Incoming => self.right,
        }
    }

    pub fn present(&self, side: Side) -> bool {
        self.entry(side).is_some()
    }

    pub fn conflict(&self) -> bool {
        self.options.local != self.options.incoming
    }

    pub fn choice(&self) -> Option<Side> {
        self.choice
    }

    pub(super) fn result(&self) -> Option<Entry> {
        match self.choice {
            Some(Side::Incoming) => self.options.incoming,
            Some(Side::Local) | None => self.options.local,
        }
    }
}

pub struct Versions {
    pub local: String,
    pub incoming: String,
    pub proposed: Option<String>,
}

impl Preview {
    /// Make a copy to inspect in another program, especially for binary
    /// research. Never overwrite a file or add one to the project.
    pub fn save_copy(&self, index: usize, side: Side, dest: &Path) -> Result<()> {
        let (_, id) = self.documents.get(index).and_then(|d| d.entry(side)).ok_or_else(|| vcs("No such version"))?;
        let parent = dest.parent().ok_or_else(|| vcs("Choose a folder for the copy."))?;
        let parent = parent.canonicalize().map_err(|e| Error::io(parent, e))?;
        if parent.starts_with(self.root.canonicalize().map_err(vcs)?) {
            return Err(vcs("Choose a folder outside the project."));
        }
        let dest = parent.join(dest.file_name().ok_or_else(|| vcs("Choose a file name."))?);
        let repo = gix::open(&self.root).map_err(vcs)?;
        let blob = repo.find_blob(id).map_err(vcs)?;
        let mut tmp = tempfile::NamedTempFile::new_in(&parent).map_err(|e| Error::io(parent, e))?;
        tmp.write_all(&blob.data).and_then(|()| tmp.as_file().sync_all()).map_err(|e| Error::io(&dest, e))?;
        tmp.persist_noclobber(&dest).map_err(|e| Error::io(&dest, e.error))?;
        Ok(())
    }

    pub fn versions(&self, index: usize) -> Result<Versions> {
        let doc = self.documents.get(index).ok_or_else(|| vcs("No such change"))?;
        let repo = gix::open(&self.root).map_err(vcs)?;
        let show = |entry: Option<Entry>| -> Result<String> {
            let Some((_, id)) = entry else { return Ok("Absent".into()) };
            let blob = repo.find_blob(id).map_err(vcs)?;
            if !is_binary(&blob.data)
                && let Ok(text) = std::str::from_utf8(&blob.data)
            {
                if doc.path.starts_with(SCENES_DIR)
                    && let Some((meta, prose)) = DocumentFile::parts(text)
                {
                    return Ok(format!("{}\n{prose}", meta.unwrap_or_default()));
                }
                return Ok(text.to_owned());
            }
            Ok(format!("Binary file · {} bytes · {id}", blob.data.len()))
        };
        let resolved = !doc.conflict() || doc.choice.is_some();
        Ok(Versions {
            local: show(doc.left)?,
            incoming: show(doc.right)?,
            proposed: resolved.then(|| show(doc.result())).transpose()?,
        })
    }
}

type Moves = BTreeMap<String, String>;

/// Map old to new, never guessing between copies of the same document.
fn moves(base: &Files, files: &Files, commits: &[CommitInfo]) -> Moves {
    let mut found = Moves::new();
    let mut ambiguous = BTreeSet::new();
    for (new, blob) in files.iter().filter(|(path, _)| !base.contains_key(*path)) {
        let mut previous = new.clone();
        for commit in commits {
            if let Some(old) = history::recorded(&commit.message, &previous) {
                previous = old;
            }
        }
        if previous == *new || !base.contains_key(&previous) || files.contains_key(&previous) {
            let mut matches = base.iter().filter(|(p, b)| *b == blob && !files.contains_key(*p));
            let Some((old, _)) = matches.next() else { continue };
            if matches.next().is_some() {
                continue;
            }
            previous.clone_from(old);
        }
        if found.insert(previous.clone(), new.clone()).is_some() {
            ambiguous.insert(previous);
        }
    }
    found.retain(|old, _| !ambiguous.contains(old));
    found
}

fn order(repo: &Repository, files: &Files) -> Option<Structure> {
    let blob = repo.find_blob(files.get(STRUCTURE_FILE)?.1).ok()?;
    toml::from_str(std::str::from_utf8(&blob.data).ok()?).ok()
}

fn changes(repo: &Repository, base: &Files, files: &Files, moves: &Moves) -> BTreeMap<String, String> {
    let mut labels = BTreeMap::new();
    for (path, entry) in files {
        if !base.contains_key(path) {
            labels.insert(path.clone(), "Added".into());
        } else if base.get(path) != Some(entry) {
            labels.insert(path.clone(), "Edited".into());
        }
    }
    for path in base.keys().filter(|p| !files.contains_key(*p)) {
        labels.insert(path.clone(), "Removed".into());
    }
    for (from, to) in moves {
        labels.insert(to.clone(), format!("Moved from {from}"));
        labels.insert(from.clone(), format!("Moved to {to}"));
    }
    if let (Some(old), Some(new)) = (order(repo, base), order(repo, files)) {
        let kept = snapshot::stationary(&old, &new);
        for scene in new.documents().filter(|id| !kept.contains(*id)) {
            let path = format!("{SCENES_DIR}/{scene}.html");
            if let (Some(from), Some(to)) = (snapshot::place(&old, scene), snapshot::place(&new, scene)) {
                let edit = if labels.contains_key(&path) { " and edited" } else { "" };
                labels.insert(path, format!("Moved{edit} · {from} → {to}"));
            }
        }
    }
    labels
}

pub(super) fn compare(
    repo: &Repository,
    base: &Files,
    local: &Files,
    incoming: &Files,
    ours: &[CommitInfo],
    theirs: &[CommitInfo],
) -> Result<Vec<Document>> {
    let left_moves = moves(base, local, ours);
    let right_moves = moves(base, incoming, theirs);
    let mut left_labels = changes(repo, base, local, &left_moves);
    let mut right_labels = changes(repo, base, incoming, &right_moves);
    let mut before = base.clone();
    let mut left = local.clone();
    let mut right = incoming.clone();
    // A move and an edit on different computers can coexist. Typed IDs
    // also live inside files, so leave those for explicit review.
    for (from, to) in left_moves.iter().chain(&right_moves) {
        if crate::items::ItemPath::parse(from).is_none() || crate::items::ItemPath::parse(to).is_none() {
            continue;
        }
        if left_moves.get(from).zip(right_moves.get(from)).is_some_and(|(l, r)| l != r) {
            return Err(vcs(format!("Both computers moved {from} to different folders. Match their names first.")));
        }
        let (other, labels) =
            if left_moves.contains_key(from) { (&mut right, &mut right_labels) } else { (&mut left, &mut left_labels) };
        if !other.contains_key(to)
            && let Some(entry) = other.get(from).copied()
            && let Some(old) = before.get(from).copied()
        {
            if let Some(label) = labels.remove(from) {
                labels.insert(to.clone(), format!("{label} at {from}"));
            }
            other.remove(from);
            before.remove(from);
            other.insert(to.clone(), entry);
            before.insert(to.clone(), old);
        }
    }
    let mut documents = Vec::new();
    let paths = left_labels.keys().chain(right_labels.keys()).cloned().collect::<BTreeSet<_>>();
    for path in paths {
        let (a, b, c) = (before.get(&path).copied(), left.get(&path).copied(), right.get(&path).copied());
        // Removing the last annotation removes its file. If the scene
        // survives on both sides, this is an empty set of records and
        // must still combine with independently added comments.
        let options = if let Some(id) = path.strip_prefix("annotations/").and_then(|s| s.strip_suffix(".jsonl"))
            && a.is_some()
            && b != a
            && c != a
            && b.is_some() != c.is_some()
            && [local, incoming].iter().all(|tree| tree.contains_key(&format!("{SCENES_DIR}/{id}.html")))
        {
            let empty = (gix::objs::tree::EntryKind::Blob, repo.write_blob([]).map_err(vcs)?.detach());
            let merged = combine(repo, &path, a, b.or(Some(empty)), c.or(Some(empty)))?;
            Options { local: merged.local.filter(|e| *e != empty), incoming: merged.incoming.filter(|e| *e != empty) }
        } else {
            combine(repo, &path, a, b, c)?
        };
        documents.push(Document {
            local: left_labels.remove(&path).unwrap_or_else(|| "Unchanged".into()),
            incoming: right_labels.remove(&path).unwrap_or_else(|| "Unchanged".into()),
            options,
            left: local.get(&path).copied().or(b),
            right: incoming.get(&path).copied().or(c),
            path,
            choice: None,
        });
    }
    documents.sort_by_key(|d| !d.conflict());
    Ok(documents)
}
