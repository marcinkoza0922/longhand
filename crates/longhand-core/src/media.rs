//! Manuscript image storage in top-level `media/`.
//!
//! Unlike `research/`, manuscript imports default to keeping the original
//! file intact (no lossy conversion or downscaling) so 300+ DPI print spreads
//! and vector SVGs remain unchanged on disk.

mod probe;
mod transcode;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::{Path, PathBuf};

pub use probe::{ImageMetrics, MediaKind, probe, probe_bytes};
pub use transcode::{Target, Transcoded, for_target};

use crate::fsutil::{checked_path, copy_atomic, ordinary_name};
use crate::{Error, Result};

/// The folder, relative to the project root, that manuscript images go into.
pub const MEDIA_DIR: &str = "media";

/// Accepted manuscript image extensions (lowercase).
pub const MEDIA_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff", "svg"];

/// Whether `path` names a supported manuscript image format by extension.
pub fn is_media(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| MEDIA_EXTENSIONS.iter().any(|known| known.eq_ignore_ascii_case(ext)))
}

/// Whether `path` is a safe project-relative path inside `media/`.
pub fn valid_path(path: &str) -> bool {
    path.starts_with("media/") && path.split('/').all(ordinary_name)
}

/// Resolve a validated `media/...` relative path to an existing file on disk.
pub fn file_path(root: &Path, path: &str) -> Result<PathBuf> {
    if valid_path(path) {
        let file = checked_path(root, path)?;
        if file.is_file() {
            return Ok(file);
        }
    }
    Err(Error::Invalid(format!("Unavailable media file {path}")))
}

/// Copy `source` into `root/media/` without altering its bytes.
///
/// - If `source` is already a file under `root/media/`, returns its existing
///   relative path without duplicating it.
/// - If `source` is under `root/research/`, promotes a copy into `media/`
///   so the manuscript never depends on scratch reference files.
/// - Otherwise copies the external file into `media/` with collision-safe
///   suffixing (`name-2.ext`, `name-3.ext`, ...).
///
/// Returns the project-relative path with `/` separators.
pub fn add_file(root: &Path, source: &Path) -> Result<String> {
    if !is_media(source) {
        return Err(Error::Invalid(format!(
            "Unsupported image format for {}",
            source.file_name().map_or_else(|| source.display().to_string(), |n| n.to_string_lossy().into_owned())
        )));
    }
    // Check if source is already inside root/media/.
    if let Ok(rel) = relative_inside(root, source)
        && valid_path(&rel)
        && checked_path(root, &rel).is_ok_and(|p| p.is_file())
    {
        return Ok(rel);
    }

    let name = source
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| Error::Invalid(format!("{} isn't a file", source.display())))?;
    if !ordinary_name(&name) {
        return Err(Error::Invalid(format!("Invalid media file name {name:?}")));
    }
    let (stem, extension) = split_name(&name);
    fs::create_dir_all(root).map_err(|e| Error::io(root, e))?;
    let dir = root.join(MEDIA_DIR);
    if let Err(e) = fs::create_dir(&dir) && e.kind() != std::io::ErrorKind::AlreadyExists {
        return Err(Error::io(&dir, e));
    }
    let dir = checked_path(root, MEDIA_DIR)?;
    let target = reserve_name(&dir, stem, extension)?;
    let dest = dir.join(&target);
    if let Err(e) = copy_atomic(source, &dest) {
        // Give the reserved name back; the copy error is the one to report.
        fs::remove_file(&dest).ok();
        return Err(e);
    }
    Ok(format!("{MEDIA_DIR}/{target}"))
}

/// Normalize a path relative to `root` if `source` lies strictly inside `root`.
fn relative_inside(root: &Path, source: &Path) -> Result<String> {
    let abs_root = fs::canonicalize(root).map_err(|e| Error::io(root, e))?;
    let abs_src = fs::canonicalize(source).map_err(|e| Error::io(source, e))?;
    let rel = abs_src
        .strip_prefix(&abs_root)
        .map_err(|_| Error::Invalid("path is outside the project".into()))?;
    let mut parts = Vec::new();
    for component in rel.components() {
        let std::path::Component::Normal(os) = component else {
            return Err(Error::Invalid("path contains non-normal component".into()));
        };
        let Some(s) = os.to_str() else {
            return Err(Error::Invalid("path is not valid UTF-8".into()));
        };
        parts.push(s);
    }
    Ok(parts.join("/"))
}

fn split_name(name: &str) -> (&str, Option<&str>) {
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => (stem, Some(extension)),
        Some(_) | None => (name, None),
    }
}

fn reserve_name(dir: &Path, stem: &str, extension: Option<&str>) -> Result<String> {
    let make = |suffix: Option<u32>| {
        let s = suffix.map_or_else(|| stem.to_owned(), |n| format!("{stem}-{n}"));
        extension.map_or_else(|| s.clone(), |ext| format!("{s}.{ext}"))
    };
    for candidate in std::iter::once(None).chain((2..).map(Some)).map(make) {
        let path = dir.join(&candidate);
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => return Ok(candidate),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(Error::io(&path, e)),
        }
    }
    Err(Error::Invalid(format!("no free name for {stem} in {}", dir.display())))
}
