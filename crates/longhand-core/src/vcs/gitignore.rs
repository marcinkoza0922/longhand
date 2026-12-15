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
    let bare = |line: &str| trim_line(line).trim_start_matches('/').trim_end_matches('/').to_owned();
    let wanted = bare(pattern);
    if text.lines().any(|line| bare(line) == wanted) {
        return Ok(false);
    }
    let mut text = text;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(trim_line(pattern));
    text.push('\n');
    crate::fsutil::write_atomic(&path, text.as_bytes())?;
    Ok(true)
}

/// Make sure the project's `.gitignore` leaves out the one file at
/// `rel_path` (relative to the root, `/` separators), whatever characters
/// its name holds: the line is anchored and escaped so that it matches only
/// that file. Returns whether the file changed.
pub fn ignore_file(root: &Path, rel_path: &str) -> Result<bool> {
    if rel_path.contains(['\n', '\r']) {
        return Err(Error::Invalid(format!("{rel_path:?} can't be listed in .gitignore")));
    }
    let mut pattern = String::from("/");
    for c in rel_path.chars() {
        // Wildcards, the escape itself, and spaces (trailing ones would be
        // dropped). A leading `!` or `#` can't occur after the `/`.
        if matches!(c, '\\' | '[' | ']' | '*' | '?' | ' ') {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    ensure_ignored(root, &pattern)
}

/// A `.gitignore` line without its leading whitespace and the trailing
/// spaces git ignores; a space escaped with a backslash is kept.
fn trim_line(line: &str) -> &str {
    let line = line.trim_start();
    let trimmed = line.trim_end();
    if trimmed.ends_with('\\') && trimmed.len() < line.len() {
        return line.get(..=trimmed.len()).unwrap_or(trimmed);
    }
    trimmed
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
    fn a_file_is_listed_literally() {
        let dir = tempfile::tempdir().unwrap();
        assert!(ignore_file(dir.path(), "research/photo [1]*?.tif ").unwrap());
        let text = fs::read_to_string(dir.path().join(".gitignore")).unwrap();
        assert_eq!(text, "/research/photo\\ \\[1\\]\\*\\?.tif\\ \n");
        assert!(!ignore_file(dir.path(), "research/photo [1]*?.tif ").unwrap(), "already listed");
        assert!(ignore_file(dir.path(), "a\nb").is_err());
    }

    #[test]
    fn creates_a_missing_file() {
        let dir = tempfile::tempdir().unwrap();
        assert!(ensure_ignored(dir.path(), "exports/").unwrap());
        assert_eq!(fs::read_to_string(dir.path().join(".gitignore")).unwrap(), "exports/\n");
    }
}
