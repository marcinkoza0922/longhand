//! Undoing an agent task (`docs/design/version-control/milestone-9.md#undo-this-agent-task`):
//! reversing one commit's changes, file by file, without losing what was
//! written since.
//!
//! [`plan`] works out what would happen to each file the commit changed,
//! so the app can show it before anything is written; [`UndoPlan::apply`]
//! writes it. Committing the result is the caller's.

use std::fs;
use std::path::Path;

use super::history::{blob_at, changes, first_parent, resolve};
use super::vcs;
use crate::annotation::{ANNOTATIONS_DIR, DocumentAnnotations};
use crate::scene::SCENES_DIR;
use crate::{Error, Result};

/// What undoing a commit would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoPlan {
    /// The commit undone, as a full hex id.
    pub commit: String,
    /// Its message's first line: the agent task's title.
    pub summary: String,
    /// One per file the commit changed, by path.
    pub steps: Vec<UndoStep>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoStep {
    /// Relative to the project root, with `/` separators.
    pub path: String,
    pub action: UndoAction,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoAction {
    /// The file is as the commit left it: write it as it was before.
    Restore(Vec<u8>),
    /// The commit added the file and it is unchanged since: delete it.
    Delete,
    /// An annotations file changed since: the commit's annotations are
    /// taken out and later ones kept (`None`: nothing is left, delete it).
    Merge(Option<Vec<u8>>),
    /// The file is already as it was before the commit.
    AlreadyUndone,
    /// The file changed since and can't be merged: left as it is.
    Kept,
}

impl UndoPlan {
    /// The files that would be written or deleted.
    pub fn writes(&self) -> impl Iterator<Item = &UndoStep> {
        self.steps.iter().filter(|s| match s.action {
            UndoAction::Restore(_) | UndoAction::Delete | UndoAction::Merge(_) => true,
            UndoAction::AlreadyUndone | UndoAction::Kept => false,
        })
    }

    /// The files left as they are because they changed since.
    pub fn kept(&self) -> impl Iterator<Item = &UndoStep> {
        self.steps.iter().filter(|s| matches!(s.action, UndoAction::Kept))
    }

    /// Write the plan into the work tree. Returns the paths changed.
    pub fn apply(&self, root: &Path) -> Result<Vec<String>> {
        apply_steps(root, self.writes())
    }
}

pub(super) fn apply_steps<'a>(root: &Path, steps: impl Iterator<Item = &'a UndoStep>) -> Result<Vec<String>> {
    let mut changed = Vec::new();
    for step in steps {
        let path = root.join(&step.path);
        match &step.action {
            UndoAction::Restore(bytes) | UndoAction::Merge(Some(bytes)) => {
                if let Some(dir) = path.parent() {
                    fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
                }
                crate::fsutil::write_atomic(&path, bytes)?;
            }
            UndoAction::Delete | UndoAction::Merge(None) => match fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(Error::io(&path, e)),
            },
            UndoAction::AlreadyUndone | UndoAction::Kept => continue,
        }
        changed.push(step.path.clone());
    }
    Ok(changed)
}

/// What undoing `commit` (a full hex id) would do to each file it changed,
/// judged against the work tree as it is now.
pub fn plan(root: &Path, commit: &str) -> Result<UndoPlan> {
    let repo = gix::open(root).map_err(vcs)?;
    let id = resolve(&repo, commit)?;
    let parent = first_parent(&repo, id)?;
    let summary = super::history::commit_info(root, commit)?.summary;
    // Plan document restores first so merged annotations can anchor to
    // the prose each document will have after undo.
    let mut steps = Vec::new();
    let mut to_merge = Vec::new();
    for change in changes(root, commit)? {
        let after = blob_at(&repo, id, &change.path)?;
        let before = match parent {
            Some(parent) => blob_at(&repo, parent, &change.path)?,
            None => None,
        };
        let path = root.join(&change.path);
        let now = match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(Error::io(&path, e)),
        };
        let action = if now == before {
            UndoAction::AlreadyUndone
        } else if now == after {
            match before {
                Some(bytes) => UndoAction::Restore(bytes),
                None => UndoAction::Delete,
            }
        } else {
            to_merge.push((steps.len(), now, after, before));
            UndoAction::Kept
        };
        steps.push(UndoStep { path: change.path, action });
    }
    for (index, now, after, before) in to_merge {
        let Some(path) = steps.get(index).map(|s| s.path.clone()) else { continue };
        if path.starts_with("entry-annotations/") && path.ends_with(".jsonl") {
            if let Some(merged) = merge_entry(now.as_deref(), after.as_deref(), before.as_deref())
                && let Some(step) = steps.get_mut(index) {
                step.action = if merged == now { UndoAction::AlreadyUndone } else { UndoAction::Merge(merged) };
            }
            continue;
        }
        let Some(scene) = annotation_document_id(&path) else { continue };
        let document_path = format!("{SCENES_DIR}/{scene}.html");
        let restored = steps.iter().find_map(|s| match &s.action {
            UndoAction::Restore(bytes) if s.path == document_path => Some(bytes.clone()),
            UndoAction::Restore(_)
            | UndoAction::Delete
            | UndoAction::Merge(_)
            | UndoAction::AlreadyUndone
            | UndoAction::Kept => None,
        });
        let document_text = match restored {
            Some(bytes) => String::from_utf8(bytes).ok(),
            None => fs::read_to_string(root.join(&document_path)).ok(),
        };
        let Some(document_text) = document_text else { continue };
        let action = match merge_annotations(&document_text, now.as_deref(), after.as_deref(), before.as_deref()) {
            None => UndoAction::Kept,
            Some(merged) if merged == now => UndoAction::AlreadyUndone,
            Some(merged) => UndoAction::Merge(merged),
        };
        if let Some(step) = steps.get_mut(index) {
            step.action = action;
        }
    }
    Ok(UndoPlan { commit: id.to_string(), summary, steps })
}

fn merge_entry(now: Option<&[u8]>, after: Option<&[u8]>, before: Option<&[u8]>) -> Option<Option<Vec<u8>>> {
    let parse = |bytes: Option<&[u8]>| {
        let (notes, errors) = DocumentAnnotations::parse_entry(std::str::from_utf8(bytes.unwrap_or_default()).ok()?);
        errors.is_empty().then_some(notes)
    };
    let mut ours = parse(now)?;
    let base = parse(after)?;
    let original = parse(before)?;
    if original.iter().any(|(item, _)| base.get(&item.id) != Some(item)
        && ours.get(&item.id) != base.get(&item.id) && ours.get(&item.id) != Some(item)) {
        return None;
    }
    ours.merge(&base, &original, "");
    let text = ours.entry_jsonl();
    Some((!text.is_empty()).then(|| text.into_bytes()))
}

/// The document ID shared by the prose file and `annotations/<id>.jsonl`.
fn annotation_document_id(path: &str) -> Option<&str> {
    let id = path.strip_prefix(ANNOTATIONS_DIR)?.strip_prefix('/')?.strip_suffix(".jsonl")?;
    (!id.contains('/')).then_some(id)
}

/// Undo the commit's annotation changes by ID using the committed version
/// as the base for [`DocumentAnnotations::merge`]. Anchor all three versions
/// to the post-undo prose in `document_text`. Return `Some(None)` for an
/// empty result and `None` if a version can't be read.
fn merge_annotations(
    document_text: &str,
    now: Option<&[u8]>,
    after: Option<&[u8]>,
    before: Option<&[u8]>,
) -> Option<Option<Vec<u8>>> {
    let prose = crate::scene::DocumentFile::parts(document_text)?.1;
    let text = |bytes: Option<&[u8]>| -> Option<String> {
        match bytes {
            Some(bytes) => std::str::from_utf8(bytes).ok().map(str::to_owned),
            None => Some(String::new()),
        }
    };
    let attached = |text: &str| {
        let mut set = DocumentAnnotations::parse(text).0;
        set.attach(&prose);
        set
    };
    let mut ours = attached(&text(now)?);
    ours.merge(&attached(&text(after)?), &attached(&text(before)?), &prose);
    if ours.is_empty() {
        return Some(None);
    }
    ours.reanchor(&prose);
    Some(Some(ours.to_jsonl(&prose).into_bytes()))
}
