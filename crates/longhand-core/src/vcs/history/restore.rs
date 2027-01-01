//! Compare and restore the earlier version under the open document's ID.
//! Never rewrite IDs in prose, nor change other files to fit an old version.

use std::path::Path;

use super::{resolve, trail, vcs};
use crate::entity::{EntityFile, EntityMeta};
use crate::fsutil::{checked_path, write_atomic, write_checked};
use crate::items::{ItemPath, records::Index};
use crate::note::{Note, NotePath};
use crate::scene::{DocumentFile, DocumentMeta};
use crate::{Error, Result, Slug};

fn stem(path: &str) -> Option<Slug> {
    Slug::new(Path::new(path).file_stem()?.to_str()?).ok()
}

fn scene(text: &str, path: &str) -> Option<DocumentFile> {
    let id = stem(path)?;
    let scene = DocumentFile::parse(Path::new(path), text, || DocumentMeta::new(id.clone(), "")).ok()?;
    (scene.meta().id == id).then_some(scene)
}

fn entity(text: &str, path: &str) -> Option<EntityFile> {
    let id = stem(path)?;
    let header = crate::frontmatter::split(text).yaml?;
    let meta: EntityMeta = serde_saphyr::from_str(header).ok()?;
    if meta.id != id {
        return None;
    }
    EntityFile::parse(Path::new(path), text, || meta).ok()
}

/// Give the old file today's ID, leaving its other fields and body alone.
/// A failed parse or an unexpected embedded ID is never a confident match.
pub fn under_current_id(bytes: &[u8], old: &str, current: &str) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    if old == current || current.starts_with("notes/") || current.starts_with("research/") {
        return Some(text.to_owned());
    }
    let id = stem(current)?;
    if current.starts_with("manuscript/scenes/") {
        let mut doc = scene(text, old)?;
        doc.set_meta(DocumentMeta { id, ..doc.meta().clone() }).ok()?;
        Some(doc.to_text())
    } else if current.starts_with("codex/") && current.ends_with(".md") {
        let mut doc = entity(text, old)?;
        doc.set_meta(EntityMeta { id, ..doc.meta().clone() }).ok()?;
        Some(doc.to_text())
    } else if current.ends_with(".toml") {
        let mut doc = text.parse::<toml_edit::DocumentMut>().ok()?;
        if let Some(field) = doc.get_mut("id") {
            if field.as_str()? != stem(old)?.as_str() {
                return None;
            }
            *field = toml_edit::value(id.to_string());
        }
        Some(doc.to_string())
    } else {
        None
    }
}

/// Fields that can carry references must still agree. When a target has
/// changed elsewhere in the project, restoring an old reference verbatim
/// could silently point at a different document with the same ID.
fn compatible(path: &str, old: &str, current: &str) -> Option<bool> {
    if path.starts_with("manuscript/scenes/") {
        let (a, b) = (scene(old, path)?, scene(current, path)?);
        let (a, b) = (a.meta(), b.meta());
        return Some(a.pov == b.pov && a.threads == b.threads && a.time == b.time && a.template == b.template);
    }
    if path.starts_with("codex/") && path.ends_with(".md") {
        let (a, b) = (entity(old, path)?, entity(current, path)?);
        let (a, b) = (a.meta(), b.meta());
        return Some(a.kind == b.kind && a.extra == b.extra && a.source_hashes == b.source_hashes);
    }
    let references = |text: &str| {
        let mut fields = text.parse::<toml::Table>().ok()?;
        if let Some(id) = fields.get("id") && id.as_str()? != stem(path)?.as_str() {
            return None;
        }
        for key in ["name", "title", "summary", "statement", "truth", "provenance", "description", "icon"] {
            fields.remove(key);
        }
        Some(fields)
    };
    Some(references(old)? == references(current)?)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Restoration {
    Restored,
    /// The current identity or references couldn't be verified. The
    /// revision can still be opened as an independent project.
    InspectCopy,
}

/// Called after committing current edits. Repeat the walk to guard against
/// a stale selection, a path reused since then or a changed HEAD.
pub fn restore_document(root: &Path, commit: &str, path: &str) -> Result<Restoration> {
    let target = checked_path(root, path)?;
    let repo = gix::open(root).map_err(vcs)?;
    let head = repo.head_id().map_err(vcs)?.detach();
    let wanted = resolve(&repo, commit)?;
    let mut selected = None;
    trail::visit(&repo, head, path, false, |row, version, blob| {
        if row.id == wanted {
            selected = blob.map(|id| (version.path, id));
            return Ok(false);
        }
        Ok(true)
    })?;
    let Some((old, id)) = selected else { return Ok(Restoration::InspectCopy) };
    // A note promoted to the Codex (or the reverse) changed its file
    // format as well as its name. Inspect it in its original project.
    if ItemPath::parse(&old).is_some() != ItemPath::parse(path).is_some() {
        return Ok(Restoration::InspectCopy);
    }
    let bytes = repo.find_blob(id).map_err(vcs)?;
    let now = std::fs::read(&target).map_err(|e| Error::io(&target, e))?;
    if super::blob_at(&repo, head, path)?.as_ref() != Some(&now) {
        return Err(Error::ChangedOnDisk(target));
    }
    if path.starts_with("research/") && !ItemPath::parse(path).is_some_and(|p| p.page_candidate()) {
        write_atomic(&target, &bytes.data)?;
    } else if let Some(note) = NotePath::page_path(path) {
        let (Some(previous), Ok(then), Ok(current)) = (
            NotePath::page_path(&old), std::str::from_utf8(&bytes.data), std::str::from_utf8(&now)
        ) else { return Ok(Restoration::InspectCopy) };
        if then.contains('\0') || current.contains('\0') || previous.is_plain_text() != note.is_plain_text() {
            return Ok(Restoration::InspectCopy);
        }
        let a = Note::parse(&previous, then);
        let b = Note::parse(&note, current);
        let compatible = match (a.bookmark(), b.bookmark()) {
            (Some(_), Some(_)) => true,
            (None, None) => (!crate::note::bookmark::marked(then) && !crate::note::bookmark::marked(current) || note.is_plain_text()) && a.meta() == b.meta(),
            (Some(_), None) | (None, Some(_)) => false,
        };
        if !compatible || !same_page(root, &repo, wanted, &old, path)? {
            return Ok(Restoration::InspectCopy);
        }
        write_checked(&target, Some(current), then)?;
    } else {
        let Some(text) = under_current_id(&bytes.data, &old, path) else { return Ok(Restoration::InspectCopy) };
        let current = std::str::from_utf8(&now).map_err(vcs)?;
        if compatible(path, &text, current) != Some(true) {
            return Ok(Restoration::InspectCopy);
        }
        write_atomic(&target, text.as_bytes())?;
    }
    Ok(Restoration::Restored)
}

/// A page can acquire its first ID when an attachment is added. Follow
/// the history trail before that point, but never cross a different ID
/// or restore reference bytes as an editable page.
fn same_page(root: &Path, repo: &gix::Repository, revision: gix::ObjectId, old: &str, path: &str) -> Result<bool> {
    let (Some(previous), Some(current)) = (ItemPath::parse(old), ItemPath::parse(path)) else { return Ok(false) };
    let index = Index::read(root)?;
    if index.check().is_err() {
        return Ok(false);
    }
    let id = index.find(&current);
    if id.and_then(|id| index.record(id)).is_some_and(|record| record.storage.is_some()) {
        return Ok(false);
    }
    let mut found = false;
    for (file, (_, blob)) in super::files_of(repo, revision)? {
        if !file.starts_with("item-links/") || !file.ends_with(".toml") {
            continue;
        }
        let data = repo.find_blob(blob).map_err(vcs)?;
        let Some((old_id, record)) = std::str::from_utf8(&data.data).ok()
            .and_then(|text| crate::items::records::parse(Path::new(&file), text.to_owned()).ok())
        else { return Ok(false) };
        if record.path == previous {
            if found || Some(old_id) != id || record.storage.is_some() {
                return Ok(false);
            }
            found = true;
        }
    }
    Ok(true)
}
