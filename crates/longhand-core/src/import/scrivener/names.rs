//! Paths for the notes and research files an import writes: titles made
//! safe as file names, and kept unique.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Unique paths, for notes and research files. Folders are claimed in
/// both, so their trees stay parallel.
#[derive(Default)]
pub(super) struct Names {
    taken: HashSet<String>,
}

impl Names {
    /// `dir/stem.ext`, or `dir/stem 2.ext`… if taken (case-insensitive).
    /// `ext` includes its dot, or is empty.
    pub(super) fn file(&mut self, space: char, dir: &Path, stem: &str, ext: &str) -> PathBuf {
        (1..)
            .map(|n| dir.join(if n == 1 { format!("{stem}{ext}") } else { format!("{stem} {n}{ext}") }))
            .find(|path| self.taken.insert(Self::key(space, path)))
            .unwrap_or_default()
    }

    pub(super) fn dir(&mut self, parent: &Path, name: &str) -> PathBuf {
        (1..)
            .map(|n| parent.join(if n == 1 { name.to_owned() } else { format!("{name} {n}") }))
            .find(|path| {
                let (notes, research) = (Self::key(NOTES, path), Self::key(RESEARCH, path));
                if self.taken.contains(&notes) || self.taken.contains(&research) {
                    return false;
                }
                self.taken.insert(notes);
                self.taken.insert(research);
                true
            })
            .unwrap_or_default()
    }

    fn key(space: char, path: &Path) -> String {
        format!("{space}:{}", path.to_string_lossy().to_lowercase())
    }
}

pub(super) const NOTES: char = 'n';
pub(super) const RESEARCH: char = 'r';

/// A title as a file name: no path separators or characters Windows
/// refuses, no leading dot, not too long; "Untitled" if nothing is left.
pub(super) fn safe_name(title: &str) -> String {
    let replaced: String =
        title
            .chars()
            .map(|c| {
                if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                    '-'
                } else {
                    c
                }
            })
            .collect();
    let mut name: String = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    name = name.trim_start_matches(['.', ' ']).trim_end_matches(['.', ' ']).to_owned();
    if name.chars().count() > 100 {
        name = name.chars().take(100).collect::<String>().trim_end_matches(['.', ' ']).to_owned();
    }
    if name.is_empty() {
        return "Untitled".into();
    }
    let reserved = ["con", "prn", "aux", "nul"];
    let lower = name.to_lowercase();
    let device = lower.len() == 4
        && (lower.starts_with("com") || lower.starts_with("lpt"))
        && lower.as_bytes().get(3).is_some_and(u8::is_ascii_digit);
    if reserved.contains(&lower.as_str()) || device {
        name.push('_');
    }
    name
}
