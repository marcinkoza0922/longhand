//! A project archive adds a ZIP suffix to the project folder name.

use std::path::{Path, PathBuf};

use crate::filename::{PROJECT_EXTENSION, project_folder, project_stem};

pub const EXTENSION: &str = "longhand.zip";

fn has_archive_suffix(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
        && path.file_stem().and_then(|stem| Path::new(stem).extension())
            .is_some_and(|ext| ext.eq_ignore_ascii_case(PROJECT_EXTENSION))
}

/// Only claim Longhand's own ZIPs when opening files from the desktop.
pub fn is_archive(path: &Path) -> bool {
    has_archive_suffix(path) && path.is_file()
}

/// Accept a bare name, a project name or a ZIP name in the save dialog.
pub fn archive_path(mut path: PathBuf) -> PathBuf {
    if has_archive_suffix(&path) {
        return path;
    }
    if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip")) {
        path.set_extension(EXTENSION);
    } else {
        path = project_folder(path);
        path.add_extension("zip");
    }
    path
}

/// Suggest a free sibling of the archive, numbering before the project suffix.
pub fn default_destination(archive: &Path) -> PathBuf {
    let folder = archive.with_extension("");
    let stem = project_stem(&folder).display();
    std::iter::once(folder.clone())
        .chain((2..).map(|n| project_folder(archive.with_file_name(format!("{stem} ({n})")))))
        .find(|path| path.symlink_metadata().is_err())
        .expect("some number is free")
}
