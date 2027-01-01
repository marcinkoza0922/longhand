//! Scrivener import (`docs/design/import-export/import.md`): a `.scriv`
//! folder (Scrivener 3, `Files/Data/<UUID>/`, or 2, `Files/Docs/<n>.rtf`)
//! to an [`ImportPlan`].
//!
//! The Draft folder becomes the manuscript:
//!
//! - each top-level folder, or text with children, is a chapter; its own
//!   text, if any, is its first scene;
//! - its texts are scenes, deeper levels flattened into it in order. A
//!   sub-folder's title is kept as `scrivener_folder` on the first scene
//!   from it, since a heading would be exported;
//! - each top-level text with no children is a chapter of one scene;
//! - a folder that holds only folders is a part; one of parts is flattened,
//!   its title lost, with a warning: a new novel has one level above the
//!   chapter.
//!
//! The Research folder, and any other top-level item outside the Draft
//! and the Trash: texts become notes, other files (images, PDFs) are
//! copied to `research/`, both keeping the folder tree. The Trash is
//! skipped. What has no scene to go with (the synopsis and notes of a media
//! item or a folder, the text of the Draft and Research folders) becomes a
//! note too. A media item in the Draft is copied, and if it has documents
//! under it, is a chapter or sub-folder as well.
//!
//! Per scene: synopsis → `synopsis`; status → `status` when it is one of
//! ours or one of Scrivener's defaults (`map_status`), else
//! `scrivener_status`; label → `label`; not included in compile →
//! `compile: false`; the document's notes → the scene's notes.

mod binder;
mod files;
mod importer;
mod names;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use self::binder::Binder;
use self::files::Files;
use self::importer::Importer;
use super::ImportPlan;
use super::rtf;
use crate::scene::DocumentStatus;
use crate::{Error, Result};

/// The project's title: the `.scriv` folder's name without the extension.
pub fn title(scriv: &Path) -> String {
    scriv.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Imported".into())
}

/// Read the `.scriv` folder at `scriv` into a plan. `scriv` may also be
/// the `.scrivx` file inside it.
pub fn plan(scriv: &Path) -> Result<ImportPlan> {
    let (root, scrivx) = find_scrivx(scriv)?;
    let bytes = std::fs::read(&scrivx).map_err(|e| Error::io(&scrivx, e))?;
    let binder = Binder::parse(&rtf::decode_text(&bytes)).map_err(|message| Error::parse(&scrivx, message))?;
    let files = Files::new(&root, &binder);
    let mut importer = Importer::new(&binder, files);
    importer.run();
    Ok(importer.finish())
}

/// The `.scrivx` of a `.scriv` folder: the one named like the folder, or
/// the only one there. Returns the folder and the file.
fn find_scrivx(scriv: &Path) -> Result<(PathBuf, PathBuf)> {
    let is_scrivx = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("scrivx"));
    if scriv.is_file() && is_scrivx(scriv) {
        let root = scriv.parent().unwrap_or(Path::new(".")).to_path_buf();
        return Ok((root, scriv.to_path_buf()));
    }
    let entries = std::fs::read_dir(scriv).map_err(|e| Error::io(scriv, e))?;
    let mut found: Vec<PathBuf> =
        entries.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file() && is_scrivx(p)).collect();
    found.sort();
    let stem = title(scriv);
    let chosen = match found.iter().find(|p| p.file_stem().is_some_and(|s| s.to_string_lossy() == stem)) {
        Some(p) => p.clone(),
        None if found.len() == 1 => found.remove(0),
        None if found.is_empty() => {
            return Err(Error::Invalid(format!(
                "{} has no .scrivx file: it isn't a Scrivener project",
                scriv.display()
            )));
        }
        None => {
            return Err(Error::Invalid(format!(
                "{} has several .scrivx files, and none is named like the folder",
                scriv.display()
            )));
        }
    };
    Ok((scriv.to_path_buf(), chosen))
}

/// Our status for a Scrivener status name, case-insensitive: ours by name,
/// and Scrivener's default list.
///
/// | Scrivener                  | Longhand  |
/// |----------------------------|-----------|
/// | To Do                      | `idea`    |
/// | In Progress, First Draft   | `draft`   |
/// | Revised Draft              | `revised` |
/// | Final Draft, Done          | `final`   |
pub(crate) fn map_status(name: &str) -> Option<DocumentStatus> {
    Some(match name.trim().to_lowercase().as_str() {
        "idea" | "to do" | "todo" => DocumentStatus::Idea,
        "outline" => DocumentStatus::Outline,
        "draft" | "first draft" | "in progress" => DocumentStatus::Draft,
        "revised" | "revised draft" => DocumentStatus::Revised,
        "final" | "final draft" | "done" => DocumentStatus::Final,
        _ => return None,
    })
}
