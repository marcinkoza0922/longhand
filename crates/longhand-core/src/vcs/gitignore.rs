//! Keeping a pattern listed in the project's `.gitignore`, for folders
//! Longhand writes that shouldn't be versioned, such as exports.

use std::fs;
use std::path::Path;

use crate::{Error, Result};

/// Make sure the project's `.gitignore` lists `pattern` (such as
/// `exports/`), adding the line if it isn't there; creates the file if
/// there is none. A line that differs only by a leading `/` or the trailing
/// `/` counts as listed. Returns whether the file changed.
pub fn ensure_ignored(root: &Path, pattern: &str) -> Result<bool> {
    let path = root.join(".gitignore");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(Error::io(&path, e)),
    };
    let bare = |line: &str| line.trim().trim_start_matches('/').trim_end_matches('/').to_owned();
    let wanted = bare(pattern);
    if text.lines().any(|line| bare(line) == wanted) {
        return Ok(false);
    }
    let mut text = text;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(pattern.trim());
    text.push('\n');
    crate::fsutil::write_atomic(&path, text.as_bytes())?;
    Ok(true)
}

#[cfg(test)]
mod ensure_ignored_tests {
    use super::*;

    #[test]
    fn adds_the_line_once() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(root.join(".gitignore"), "*.tmp").unwrap();
        assert!(ensure_ignored(root, "exports/").unwrap());
        assert_eq!(fs::read_to_string(root.join(".gitignore")).unwrap(), "*.tmp\nexports/\n");
        assert!(!ensure_ignored(root, "exports/").unwrap(), "already listed");
        assert_eq!(fs::read_to_string(root.join(".gitignore")).unwrap(), "*.tmp\nexports/\n");
    }

    #[test]
    fn spellings_of_the_same_folder_count() {
        let dir = tempfile::tempdir().unwrap();
        for listed in ["/exports/\n", "exports\n", "  /exports  \n"] {
            fs::write(dir.path().join(".gitignore"), listed).unwrap();
            assert!(!ensure_ignored(dir.path(), "exports/").unwrap(), "{listed:?}");
        }
    }

    #[test]
    fn creates_a_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        assert!(ensure_ignored(dir.path(), "exports/").unwrap());
        assert_eq!(fs::read_to_string(dir.path().join(".gitignore")).unwrap(), "exports/\n");
    }
}
