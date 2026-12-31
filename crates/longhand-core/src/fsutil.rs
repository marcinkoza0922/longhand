//! File system helpers: atomic writes and copies.
use std::fs;
#[cfg(not(any(test, feature = "test-support")))]
use std::io::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{Error, Result};
#[cfg(any(test, feature = "test-support"))]
use crate::test_support::{self, Effect, Op};

#[cfg(test)]
mod tests;

/// Write `contents` to `path` atomically: write a temporary file in the same
/// directory, flush it to disk, then rename it over the target.
pub(crate) fn write_atomic(path: &Path, contents: &[u8]) -> Result<()> {
    replace_atomic(path, |mut file| write_synced(path, &mut file, contents))
}

fn write_synced(_path: &Path, file: &mut fs::File, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(any(test, feature = "test-support"))]
    {
        test_support::write(_path, file, bytes)
    }
    #[cfg(not(any(test, feature = "test-support")))]
    {
        file.write_all(bytes)?;
        file.sync_all()
    }
}

/// Only replace the file we edited. Check again after syncing the temporary
/// file so an editor saving while we write cannot silently lose its changes.
pub(crate) fn write_checked(path: &Path, before: Option<&str>, text: &str) -> Result<()> {
    let mut conflict = false;
    let result = replace_atomic(path, |mut file| {
        write_synced(path, &mut file, text.as_bytes())?;
        #[cfg(any(test, feature = "test-support"))]
        let metadata = test_support::io(path, Op::Compare, |_| fs::symlink_metadata(path));
        #[cfg(not(any(test, feature = "test-support")))]
        let metadata = fs::symlink_metadata(path);
        let same = match metadata {
            Ok(meta) if meta.is_file() => {
                file.set_permissions(meta.permissions())?;
                #[cfg(any(test, feature = "test-support"))]
                let text = test_support::io(path, Op::Read, |_| fs::read_to_string(path))?;
                #[cfg(not(any(test, feature = "test-support")))]
                let text = fs::read_to_string(path)?;
                before == Some(text.as_str())
            }
            Ok(_) => false,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => before.is_none(),
            Err(e) => return Err(e),
        };
        if !same {
            conflict = true;
            return Err(std::io::Error::other("file changed"));
        }
        Ok(())
    });
    if conflict { Err(Error::ChangedOnDisk(path.into())) } else { result }
}

/// Copy `source` to `path` atomically, as [`write_atomic`] does, without
/// reading the whole file into memory. `source` is left as it is. The copy
/// gets the permissions any new file gets, not `source`'s, so a read-only
/// original makes a writable copy.
pub(crate) fn copy_atomic(source: &Path, path: &Path) -> Result<()> {
    replace_atomic(path, |mut file| {
        let mut from = fs::File::open(source)?;
        std::io::copy(&mut from, &mut file)?;
        file.sync_all()
    })
}

/// Make a temporary file next to `path` with `fill`, then rename it over
/// `path`. On failure the temporary file is removed.
fn replace_atomic(path: &Path, fill: impl FnOnce(fs::File) -> std::io::Result<()>) -> Result<()> {
    let dir = path.parent().ok_or_else(|| Error::Invalid(format!("{} has no parent", path.display())))?;
    fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // A number of its own for each write, so two threads writing the same
    // file at once never share a temporary file.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".{name}.{}.{n}.tmp", std::process::id()));
    // Never follow or clean up a pre-existing file or link from the project.
    #[cfg(any(test, feature = "test-support"))]
    let file = test_support::io(path, Op::Create, |effect| {
        if matches!(effect, Some(Effect::Collision)) {
            fs::write(&tmp, "sentinel")?;
        }
        fs::File::create_new(&tmp)
    });
    #[cfg(not(any(test, feature = "test-support")))]
    let file = fs::File::create_new(&tmp);
    let file = file.map_err(|e| Error::io(path, e))?;
    #[cfg(any(test, feature = "test-support"))]
    let result = fill(file).and_then(|()| test_support::io(path, Op::Rename, |_| fs::rename(&tmp, path)));
    #[cfg(not(any(test, feature = "test-support")))]
    let result = fill(file).and_then(|()| fs::rename(&tmp, path));
    if let Err(e) = result {
        // Best-effort cleanup: the write's error is the one to report.
        #[cfg(any(test, feature = "test-support"))]
        test_support::io(path, Op::Cleanup, |_| fs::remove_file(&tmp)).ok();
        #[cfg(not(any(test, feature = "test-support")))]
        fs::remove_file(&tmp).ok();
        return Err(Error::io(path, e));
    }
    #[cfg(test)]
    test_support::io(path, Op::Installed, |_| Ok(())).map_err(|e| Error::io(path, e))?;
    Ok(())
}

pub(crate) fn read_to_string(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| Error::io(path, e))
}

pub(crate) fn read_optional(root: &Path, relative: &str) -> Result<Option<String>> {
    match checked_path(root, relative) {
        Ok(path) => read_to_string(&path).map(Some),
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// A single ordinary file name in a slash-separated project path.
pub(crate) fn ordinary_name(part: &str) -> bool {
    let mut components = Path::new(part).components();
    matches!(components.next(), Some(std::path::Component::Normal(name)) if name == part)
        && components.next().is_none()
        && !part.contains('\0')
        && !part.eq_ignore_ascii_case(".git")
}

/// An existing path reached through ordinary directories inside a project.
/// Recheck at the point of use, as a cached binder row may now be a link.
pub(crate) fn checked_path(root: &Path, relative: &str) -> Result<std::path::PathBuf> {
    let mut path = root.to_path_buf();
    for part in relative.split('/') {
        if !ordinary_name(part) {
            return Err(Error::Invalid(format!("Unsafe project path {relative:?}")));
        }
        path.push(part);
        let meta = fs::symlink_metadata(&path).map_err(|e| Error::io(&path, e))?;
        if !(meta.is_dir() || meta.is_file()) {
            return Err(Error::Invalid(format!("Can't follow a link or special file at {relative}")));
        }
    }
    Ok(path)
}

/// Check the entire existing prefix, including the final component if present.
/// Missing directories are normal for sidecars and linked items after a clone.
pub(crate) fn optional_path(root: &Path, relative: &str) -> Result<std::path::PathBuf> {
    if !relative.split('/').all(ordinary_name) {
        return Err(Error::Invalid(format!("Unsafe project path {relative:?}")));
    }
    match checked_path(root, relative) {
        Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => Ok(root.join(relative)),
        result => result,
    }
}
