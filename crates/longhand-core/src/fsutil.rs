//! File system helpers: atomic writes and copies.
use std::fs;
use std::io::Write as _;
use std::path::Path;

use crate::{Error, Result};

/// Write `contents` to `path` atomically: write a temporary file in the same
/// directory, flush it to disk, then rename it over the target.
pub(crate) fn write_atomic(path: &Path, contents: &[u8]) -> Result<()> {
    replace_atomic(path, |tmp| {
        let mut file = fs::File::create(tmp)?;
        file.write_all(contents)?;
        file.sync_all()
    })
}

/// Copy `source` to `path` atomically, as [`write_atomic`] does, without
/// reading the whole file into memory. `source` is left as it is.
pub(crate) fn copy_atomic(source: &Path, path: &Path) -> Result<()> {
    replace_atomic(path, |tmp| {
        fs::copy(source, tmp)?;
        fs::File::open(tmp)?.sync_all()
    })
}

/// Make a temporary file next to `path` with `fill`, then rename it over
/// `path`. On failure the temporary file is removed.
fn replace_atomic(path: &Path, fill: impl FnOnce(&Path) -> std::io::Result<()>) -> Result<()> {
    let dir = path.parent().ok_or_else(|| Error::Invalid(format!("{} has no parent", path.display())))?;
    fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let result = fill(&tmp).and_then(|()| fs::rename(&tmp, path));
    if let Err(e) = result {
        // Best-effort cleanup: the write's error is the one to report.
        fs::remove_file(&tmp).ok();
        return Err(Error::io(path, e));
    }
    Ok(())
}

pub(crate) fn read_to_string(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| Error::io(path, e))
}
