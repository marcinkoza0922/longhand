//! A derived record becomes stale when a source document disappears or its
//! saved prose changes (`docs/spec/story.md#story-014`). The stored hashes
//! are described in `docs/design/file-formats/story-records.md`.

use super::records::{RecordRef, SourceHashes};
use crate::Slug;

/// `"b3:"` and the first 16 hex digits of the BLAKE3 hash of the prose
/// bytes. Changing the document's title alone preserves this hash.
pub fn prose_hash(prose: &str) -> String {
    let hash = blake3::hash(prose.as_bytes()).to_hex();
    let short: String = hash.chars().take(16).collect();
    format!("b3:{short}")
}

/// Why a source makes a record stale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaleReason {
    /// The document's prose changed.
    Changed,
    /// The document is missing.
    Missing,
}

/// A stale record and the documents that made it so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleRecord {
    pub record: RecordRef,
    pub scenes: Vec<(Slug, StaleReason)>,
}

/// Compare stored hashes with the current hash of each source document.
/// A missing document has no current hash.
pub fn stale_sources(hashes: &SourceHashes, current: impl Fn(&Slug) -> Option<String>) -> Vec<(Slug, StaleReason)> {
    hashes
        .iter()
        .filter_map(|(id, hash)| match current(id) {
            None => Some((id.clone(), StaleReason::Missing)),
            Some(now) if &now != hash => Some((id.clone(), StaleReason::Changed)),
            Some(_) => None,
        })
        .collect()
}
