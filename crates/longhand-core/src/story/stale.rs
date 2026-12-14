//! Staleness: records derived from scenes remember a hash of each scene's
//! prose, and are stale once a scene changes or is deleted
//! (`docs/design/file-formats/story-records.md`, "Staleness").

use super::records::{RecordRef, SourceHashes};
use crate::Slug;

/// `"b3:"` and the first 16 hex digits of the BLAKE3 hash of a scene's
/// prose (its body, as in the file).
pub fn prose_hash(prose: &str) -> String {
    let hash = blake3::hash(prose.as_bytes()).to_hex();
    let short: String = hash.chars().take(16).collect();
    format!("b3:{short}")
}

/// Why a source makes a record stale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaleReason {
    /// The scene's prose changed since.
    Changed,
    /// The scene no longer exists.
    Missing,
}

/// A stale record and the scenes that made it so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleRecord {
    pub record: RecordRef,
    pub scenes: Vec<(Slug, StaleReason)>,
}

/// The sources of `hashes` that no longer match, given each scene's
/// current hash (`None`: the scene is gone).
pub fn stale_sources(hashes: &SourceHashes, current: impl Fn(&Slug) -> Option<String>) -> Vec<(Slug, StaleReason)> {
    hashes
        .iter()
        .filter_map(|(scene, hash)| match current(scene) {
            None => Some((scene.clone(), StaleReason::Missing)),
            Some(now) if &now != hash => Some((scene.clone(), StaleReason::Changed)),
            Some(_) => None,
        })
        .collect()
}
