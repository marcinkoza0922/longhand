//! Holding large files back from automatic commits before they are first
//! committed, and git's test for a binary file, which the limit on
//! binaries uses.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read as _;
use std::path::Path;

use gix::ObjectId;
use gix::objs::tree::EntryKind;

use super::{FileEntry, HeldBack, HoldReason};
use crate::manifest::Versioning;

/// Remove files that exceed the limits and aren't committed yet.
pub(super) fn hold_back(files: &mut Vec<FileEntry>, committed: &BTreeMap<String, (EntryKind, ObjectId)>, limits: &Versioning) -> Vec<HeldBack> {
    let allowed: BTreeSet<&str> = limits.allow_large.iter().map(String::as_str).collect();
    let max_file = limits.max_file_bytes();
    let max_binaries = limits.max_binaries_bytes();
    let exempt = |f: &FileEntry| committed.contains_key(&f.path) || allowed.contains(f.path.as_str());

    // Binaries already committed or explicitly allowed count first; new ones
    // are admitted smallest first while they fit.
    let mut binaries: u64 = files.iter().filter(|f| f.binary && exempt(f)).map(|f| f.size).sum();
    let mut candidates: Vec<(usize, &FileEntry)> =
        files.iter().enumerate().filter(|(_, f)| f.binary && !exempt(f)).collect();
    candidates.sort_by_key(|(_, f)| f.size);

    let mut held = Vec::new();
    let mut drop = BTreeSet::new();
    for (i, file) in files.iter().enumerate() {
        if !exempt(file) && file.size > max_file {
            held.push(HeldBack { path: file.path.clone(), size: file.size, reason: HoldReason::FileTooLarge });
            drop.insert(i);
        }
    }
    for (i, file) in candidates {
        if drop.contains(&i) {
            continue;
        }
        if binaries + file.size > max_binaries {
            held.push(HeldBack { path: file.path.clone(), size: file.size, reason: HoldReason::BinariesTooLarge });
            drop.insert(i);
        } else {
            binaries += file.size;
        }
    }
    let mut ix = 0;
    files.retain(|_| {
        let keep = !drop.contains(&ix);
        ix += 1;
        keep
    });
    held.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.path.cmp(&b.path)));
    held
}

/// Git's heuristic: a NUL byte in the first 8000 bytes means binary.
pub(super) fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8000).any(|&b| b == 0)
}

pub(super) fn sniff_binary(path: &Path) -> bool {
    let mut buf = [0u8; 8000];
    let Ok(mut file) = fs::File::open(path) else { return false };
    let mut filled = 0;
    while let Some(rest) = buf.get_mut(filled..).filter(|rest| !rest.is_empty()) {
        match file.read(rest) {
            Ok(0) | Err(_) => break,
            Ok(n) => filled += n,
        }
    }
    is_binary(buf.get(..filled).unwrap_or(&buf))
}

/// What a snapshot made now could recover, before the first commit and
/// after changes to the limits or ignore rules. This never writes a blob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inclusion {
    Included,
    HeldBack(HoldReason),
    Excluded,
}

impl super::Vcs {
    /// Apply the same exclusions and limits as a snapshot. Reuse the
    /// repository's cache to avoid reopening unchanged binaries.
    pub fn inclusion(&self, path: &str, limits: &Versioning) -> crate::Result<Inclusion> {
        let repo = gix::open(self.root()).map_err(super::vcs)?;
        let old = super::head_files(&repo, repo.head_id().ok().map(|id| id.detach()))?;
        let mut files = self.scan_reporting(&repo, &old, None)?;
        let held = hold_back(&mut files, &old, limits);
        if let Some(file) = held.iter().find(|file| file.path == path) {
            return Ok(Inclusion::HeldBack(file.reason));
        }
        Ok(if files.iter().any(|file| file.path == path) { Inclusion::Included } else { Inclusion::Excluded })
    }
}
