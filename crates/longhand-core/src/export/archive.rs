//! The `.longhand` project archive (`docs/design.md` §9): the project
//! folder zipped under one folder named like it, without `.git` unless
//! asked, never `exports/`; and unpacking one safely.
//! Placeholder: lands in milestone 8.

use std::path::{Path, PathBuf};

use crate::{Error, Result};

/// The archive's file extension, without the dot.
pub const EXTENSION: &str = "longhand";
/// Its MIME type.
pub const MIME_TYPE: &str = "application/x-longhand";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArchiveOptions {
    /// Include `.git`, the project's history.
    pub include_history: bool,
}

/// What [`write`] put in the archive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArchiveSummary {
    pub files: usize,
    /// The archive's size.
    pub bytes: u64,
}

/// Zip the project at `root` into `dest` (atomically).
pub fn write(_root: &Path, _dest: &Path, _options: ArchiveOptions) -> Result<ArchiveSummary> {
    Err(Error::Invalid("project archives aren't built yet".into()))
}

/// Where [`unpack`] puts an archive by default: beside it, in a folder
/// named after it, with " (2)", " (3)"… added if that exists.
pub fn default_destination(archive: &Path) -> PathBuf {
    let stem = archive.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Project".into());
    archive.with_file_name(stem)
}

/// Unpack `archive` into `dest`, which must not exist or be empty.
/// Refuses entries that would land outside it (`..`, absolute paths,
/// links). If the archive holds no `.git`, starts a repository with the
/// first commit "Unpacked from <file name>". Returns the project folder.
pub fn unpack(_archive: &Path, _dest: &Path) -> Result<PathBuf> {
    Err(Error::Invalid("project archives aren't built yet".into()))
}
