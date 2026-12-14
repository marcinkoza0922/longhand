//! Scrivener import (`docs/design.md` §9): a `.scriv` folder (Scrivener 3,
//! `Files/Data/<UUID>/`, or 2, `Files/Docs/<n>.rtf`) to an
//! [`ImportPlan`]. Placeholder: lands in milestone 8.

use std::path::Path;

// Used by the reader; named here so the placeholder builds without warnings.
use roxmltree as _;

use super::ImportPlan;
use crate::{Error, Result};

/// The project's title: the `.scriv` folder's name without the extension.
pub fn title(scriv: &Path) -> String {
    scriv.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Imported".into())
}

/// Read the `.scriv` folder at `scriv` into a plan.
pub fn plan(_scriv: &Path) -> Result<ImportPlan> {
    Err(Error::Invalid("Scrivener import isn't built yet".into()))
}
