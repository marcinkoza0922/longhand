use serde::{Deserialize, Deserializer, Serialize};
use smallvec::SmallVec;

use crate::spell::CanonicalWordId;

/// A container for storing word IDs that a word is considered to be derived from.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Hash)]
pub struct DerivedFrom {
    // longhand: nearly every inflection has just one root. Keep it inline
    // instead of allocating and cloning a tree node for each such word.
    #[serde(deserialize_with = "read_ids")]
    inner: SmallVec<[CanonicalWordId; 1]>,
}

// Preserve the sorted, unique set even for unordered serialized input.
fn read_ids<'de, D: Deserializer<'de>>(de: D) -> Result<SmallVec<[CanonicalWordId; 1]>, D::Error> {
    let mut ids = SmallVec::deserialize(de)?;
    ids.sort_unstable();
    ids.dedup();
    Ok(ids)
}

impl DerivedFrom {
    /// Insert another word ID, if it's not already contained.
    ///
    /// If it is already contained, it's quietly ignored.
    pub fn insert(&mut self, id: CanonicalWordId) {
        if let Err(at) = self.inner.binary_search(&id) {
            self.inner.insert(at, id);
        }
    }

    /// Is the list empty? In other words, Does this word have no known words it's derived from?
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Is the list empty? In other words, Does this word have no known words it's derived from?
    /// This is identical to `is_empty`. It's only here for backward-compatibility.
    pub fn is_none(&self) -> bool {
        self.is_empty()
    }

    /// Is this word derived from the word represented by `id`?
    pub fn contains(&self, id: CanonicalWordId) -> bool {
        self.inner.binary_search(&id).is_ok()
    }

    /// Create a new `DerivedFrom` containing a single initial word ID.
    pub fn from_canonical_word_id(word_id: CanonicalWordId) -> Self {
        Self {
            inner: SmallVec::from_buf([word_id]),
        }
    }

    /// Get an iterator of the contained [`CanonicalWordId`].
    pub fn iter(&self) -> std::slice::Iter<'_, CanonicalWordId> {
        self.inner.iter()
    }
}

impl Extend<CanonicalWordId> for DerivedFrom {
    fn extend<T: IntoIterator<Item = CanonicalWordId>>(&mut self, iter: T) {
        for id in iter {
            self.insert(id);
        }
    }
}

impl<'a> Extend<&'a CanonicalWordId> for DerivedFrom {
    fn extend<T: IntoIterator<Item = &'a CanonicalWordId>>(&mut self, iter: T) {
        self.extend(iter.into_iter().copied());
    }
}

impl IntoIterator for DerivedFrom {
    type Item = CanonicalWordId;

    type IntoIter = smallvec::IntoIter<[CanonicalWordId; 1]>;

    fn into_iter(self) -> Self::IntoIter {
        self.inner.into_iter()
    }
}
