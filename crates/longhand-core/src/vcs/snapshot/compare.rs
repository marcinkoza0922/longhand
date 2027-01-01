//! Read-only comparison of a draft and the saved working files. Follow
//! document IDs through moves, including the removal of a whole chapter.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use gix::ObjectId;
use gix::objs::tree::EntryKind;
use similar::{Algorithm, DiffOp, capture_diff_slices};

use super::{CATALOGUE, Snapshot};
use crate::diff::{self, Diff};
use crate::scene::{SCENES_DIR, DocumentFile, DocumentMeta, UNTITLED};
use crate::structure::{STRUCTURE_FILE, Structure};
use crate::vcs::history::{self, ChangeKind, FileChange};
use crate::vcs::{Vcs, vcs};
use crate::{Error, Result, Slug};

#[derive(Debug, Default)]
pub struct Comparison {
    pub added: Vec<DocumentChange>,
    pub moved: Vec<DocumentChange>,
    pub changed: Vec<DocumentChange>,
    pub removed: Vec<DocumentChange>,
    pub other: Vec<FileChange>,
}

#[derive(Debug)]
pub struct DocumentChange {
    pub id: Slug,
    pub title: String,
    pub before: Option<String>,
    pub after: Option<String>,
    pub diff: Diff,
}

type Files = BTreeMap<String, (EntryKind, ObjectId)>;

/// Files a push of `commit` won't recover as they are on disk, including
/// uncommitted edits, held-back files, ignored files and links.
pub fn uncommitted(root: &Path, commit: &str) -> Result<Vec<String>> {
    let repo = gix::open(root).map_err(vcs)?;
    let old = history::files_of(&repo, history::resolve(&repo, commit)?)?;
    let mut omitted = Vec::new();
    let changes = changes(&repo, root, old, Some(&mut omitted))?;
    omitted.extend(changes.into_keys());
    omitted.sort();
    omitted.dedup();
    Ok(omitted)
}

/// Compare files without staging, committing or writing objects for
/// uncommitted research. Stream large binaries one at a time.
fn changes(
    repo: &gix::Repository,
    root: &Path,
    mut old: Files,
    ignored: Option<&mut Vec<String>>,
) -> Result<BTreeMap<String, ChangeKind>> {
    let mut changes = BTreeMap::new();
    let work = Vcs { root: root.to_owned(), hashes: Default::default() };
    for file in work.scan_reporting(repo, &old, ignored)? {
        let Some((kind, id)) = old.remove(&file.path) else {
            changes.insert(file.path, ChangeKind::Added);
            continue;
        };
        let path = root.join(&file.path);
        let mut input = fs::File::open(&path).map_err(|e| Error::io(&path, e))?;
        let current = gix::objs::compute_stream_hash(
            repo.object_hash(),
            gix::objs::Kind::Blob,
            &mut input,
            file.size,
            &mut gix::progress::Discard,
            &Default::default(),
        )
        .map_err(vcs)?;
        if kind != file.kind || id != current {
            changes.insert(file.path, ChangeKind::Modified);
        }
    }
    changes.extend(old.into_keys().map(|p| (p, ChangeKind::Deleted)));
    Ok(changes)
}

pub fn compare(root: &Path, draft: &Snapshot) -> Result<Comparison> {
    let repo = gix::open(root).map_err(vcs)?;
    let commit = history::resolve(&repo, &draft.commit)?;
    let old = history::files_of(&repo, commit)?;
    let mut files = changes(&repo, root, old, None)?;
    files.remove(CATALOGUE);
    files.retain(|path, _| !super::submission::is_record(path));
    let before = history::blob_at(&repo, commit, STRUCTURE_FILE)?
        .ok_or_else(|| Error::Invalid("The draft has no manuscript structure.".into()))?;
    let before = structure(std::str::from_utf8(&before).map_err(vcs)?)?;
    let after = structure(&crate::fsutil::read_to_string(&root.join(STRUCTURE_FILE))?)?;
    let stationary = stationary(&before, &after);

    let mut result = Comparison::default();
    let mut seen = BTreeSet::new();
    // Visit documents in current binder order, then the snapshot's
    // order for removals. Unplaced files follow in ID order.
    let unplaced: Vec<Slug> = files
        .keys()
        .filter_map(|path| Slug::new(path.strip_prefix(SCENES_DIR)?.strip_prefix('/')?.strip_suffix(".html")?).ok())
        .collect();
    for id in after.documents().chain(before.documents()).chain(&unplaced) {
        if !seen.insert(id) {
            continue;
        }
        let path = format!("{SCENES_DIR}/{id}.html");
        let change = files.remove(&path);
        let moved = !stationary.contains(id) && (after.position(id).is_some() || before.position(id).is_some());
        if change.is_none() && !moved {
            continue;
        }
        let old = history::blob_at(&repo, commit, &path)?.unwrap_or_default();
        let old = std::str::from_utf8(&old).map_err(vcs)?;
        let new = if change == Some(ChangeKind::Deleted) {
            String::new()
        } else {
            crate::fsutil::read_to_string(&root.join(&path))?
        };
        let text = if new.is_empty() { old } else { &new };
        let title = DocumentFile::parse(Path::new(&path), text, || DocumentMeta::new(id.clone(), UNTITLED))
            .map(|document| {
                if document.meta().title == UNTITLED {
                    crate::text::first_words(document.prose(), 6)
                } else {
                    document.meta().title.clone()
                }
            })
            .unwrap_or_default();
        let document = DocumentChange {
            id: id.clone(),
            title: if title.trim().is_empty() { id.to_string() } else { title },
            before: place(&before, id),
            after: place(&after, id),
            diff: diff::scene(old, &new),
        };
        match change {
            Some(ChangeKind::Added) => result.added.push(document),
            Some(ChangeKind::Deleted) => result.removed.push(document),
            Some(ChangeKind::Modified) | None if moved => result.moved.push(document),
            Some(ChangeKind::Modified) | None => result.changed.push(document),
        }
    }
    result.other = files.into_iter().map(|(path, kind)| FileChange { path, kind }).collect();
    Ok(result)
}

fn structure(text: &str) -> Result<Structure> {
    let structure: Structure = toml::from_str(text).map_err(|e| Error::parse(STRUCTURE_FILE, e))?;
    structure.validate()?;
    Ok(structure)
}

pub(in crate::vcs) fn place(structure: &Structure, id: &Slug) -> Option<String> {
    let (section_index, index) = structure.position(id)?;
    let section = structure.sections.get(section_index)?;
    Some(format!("{} · scene {}", section.title, index + 1))
}

/// Compare document IDs together with their full paths of section IDs.
/// A common subsequence keeps an insertion from making every later
/// document appear to move.
pub(in crate::vcs) fn stationary(before: &Structure, after: &Structure) -> BTreeSet<Slug> {
    fn order(structure: &Structure) -> Vec<(&Slug, Vec<&Slug>)> {
        let mut order = Vec::new();
        for section in &structure.sections {
            let mut parents: Vec<_> = structure.ancestors(&section.id).into_iter().map(|s| &s.id).collect();
            parents.push(&section.id);
            order.extend(section.scenes.iter().map(|id| (id, parents.clone())));
        }
        order
    }
    let (old, new) = (order(before), order(after));
    let mut kept = BTreeSet::new();
    for op in capture_diff_slices(Algorithm::Myers, &old, &new) {
        if let DiffOp::Equal { old_index, len, .. } = op {
            kept.extend(old.iter().skip(old_index).take(len).map(|(id, _)| (*id).clone()));
        }
    }
    kept
}
