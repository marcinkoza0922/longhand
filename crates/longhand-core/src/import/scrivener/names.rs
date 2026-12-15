//! Paths for the notes and research files an import writes, kept unique
//! ([`crate::filename::safe_name`] makes the titles safe as names).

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
