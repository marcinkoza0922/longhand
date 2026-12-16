//! The projects that `shot` and `export` start from: the sample novel
//! (`longhand_core::sample`) with its problems, and a new one.

use std::fs;
use std::path::{Path, PathBuf};

use longhand_core::{Project, sample};

use crate::Result;

/// A fresh copy of the sample novel, with the problems it has on purpose.
pub(crate) fn sample_project(dir: &Path) -> Result<PathBuf> {
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(sample::create_with_problems(dir)?.root().canonicalize()?)
}

/// A new novel, as New project makes it: one empty scene and the default types.
pub(crate) fn new_project(dir: &Path) -> Result<PathBuf> {
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(Project::create(dir, "New Novel")?.root().canonicalize()?)
}
