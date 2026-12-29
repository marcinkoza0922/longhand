//! Keeping a pattern listed in the project's `.gitignore`, for folders
//! Longhand writes that shouldn't be versioned, such as exports.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::{Error, Result};

/// Check the ignore rules even before a new project file exists.
pub(crate) fn check_included(root: &Path, path: &str) -> Result<()> {
    use super::vcs;
    let repo = gix::open(root).map_err(vcs)?;
    let index = gix::index::State::new(repo.object_hash());
    let mut excludes = repo
        .excludes(&index, None, gix::worktree::stack::state::ignore::Source::WorktreeThenIdMappingIfNotSkipped)
        .map_err(vcs)?;
    if excludes.at_path(path, Some(gix::index::entry::Mode::FILE)).map_err(vcs)?.is_excluded() {
        return Err(Error::Invalid(format!("History ignores {path}. Check the project's ignore rules.")));
    }
    Ok(())
}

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
    ensure_ignored(root, &literal(rel_path)?)
}

fn literal(rel_path: &str) -> Result<String> {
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
    Ok(pattern)
}

// Pair each generated rule with its exact spelling. A hand-edited rule
// or a separate user rule for the same path belongs to the writer.
const REFERENCE: &str = "# Longhand reference ";

/// Protect a destination before publishing the reference bytes.
pub(crate) fn ignore_reference(root: &Path, path: &str) -> Result<()> {
    update_references(root, BTreeSet::from([literal(path)?]), false)
}

/// Reconcile the generated rules with the live reference identities.
pub(crate) fn sync_references(root: &Path, paths: &BTreeSet<String>) -> Result<()> {
    let rules = paths.iter().map(|path| literal(path)).collect::<Result<_>>()?;
    update_references(root, rules, true)
}

fn update_references(root: &Path, mut rules: BTreeSet<String>, prune: bool) -> Result<()> {
    let before = crate::fsutil::read_optional(root, ".gitignore")?;
    let original = before.as_deref().unwrap_or_default();
    let mut lines = original.split_inclusive('\n').peekable();
    let mut text = String::new();
    while let Some(line) = lines.next() {
        if let Some(rule) = line.trim_end_matches(['\r', '\n']).strip_prefix(REFERENCE)
            && lines.peek().is_some_and(|next| next.trim_end_matches(['\r', '\n']) == rule)
        {
            let keep = rules.remove(rule) || !prune;
            if let Some(pattern) = lines.next() && keep {
                text.push_str(line);
                text.push_str(pattern);
            }
        } else {
            text.push_str(line);
        }
    }
    for rule in rules {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("{REFERENCE}{rule}\n{rule}\n"));
    }
    if text != original {
        crate::fsutil::write_checked(&root.join(".gitignore"), before.as_deref(), &text)?;
    }
    Ok(())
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
    fn keeps_user_rules_when_a_reference_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let user = "*.log\r\n/notes/file.txt\r\n";
        fs::write(root.join(".gitignore"), user).unwrap();
        ignore_reference(root, "notes/file.txt").unwrap();
        sync_references(root, &BTreeSet::new()).unwrap();
        assert_eq!(fs::read_to_string(root.join(".gitignore")).unwrap(), user);
    }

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
