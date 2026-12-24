use std::sync::{Arc, LazyLock};

use hashbrown::{DefaultHashBuilder, HashMap};
use indexmap::IndexMap;

use crate::{
    CharString, DictWordMetadata,
    spell::{
        dictionary::{ANNOTATIONS_STR, CURATED_DICT_STR},
        rune::{self, AttributeList, parse_word_list},
        word_id::{CanonicalWordId, CaseFoldedWordId},
    },
};

pub mod word_map_entry;
pub use word_map_entry::WordMapEntry;

// longhand: compact internal entry referencing `WordMap::chars` instead of
// storing a 72-byte `CharString` (`SmallVec<[char; 16]>`) and redundant
// 16-byte `WordIdPair` inline per word (~15 MB saved on the curated dict).
#[derive(Debug, Clone, Eq, PartialEq)]
struct StoredWord {
    metadata: DictWordMetadata,
    chars_start: u32,
    chars_len: u16,
}

type CanonicalStorage = IndexMap<CanonicalWordId, StoredWord, DefaultHashBuilder>;

const OVERFLOW_BIT: u32 = 1 << 31;

/// The most basic dictionary. Stores a list of words and their metadata, while allowing for
/// efficient case-folded lookups.
///
/// This is the underlying data structure for all other dictionaries (at the time of writing).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WordMap {
    /// Underlying container for the entries in the word map.
    canonical: CanonicalStorage,
    /// Flat contiguous char arena storing all canonical spellings.
    chars: Vec<char>,
    /// A map containing indices into `canonical` for a specific `CaseFoldedWordId`.
    /// High bit 0 = single canonical index; high bit 1 = index into `overflow`.
    // longhand: pack single-entry case-folded indices into a single `u32`
    // (halving `case_folded` hash table footprint).
    case_folded: HashMap<CaseFoldedWordId, u32>,
    overflow: Vec<Vec<u32>>,
}

/// Slice of canonical indices for a case-folded word ID.
enum CaseFoldedSlice<'a> {
    Empty,
    Single(u32),
    Many(&'a [u32]),
}

impl<'a> CaseFoldedSlice<'a> {
    fn as_indices(&self) -> &[u32] {
        match self {
            Self::Empty => &[],
            Self::Single(idx) => std::slice::from_ref(idx),
            Self::Many(slice) => slice,
        }
    }
}

impl WordMap {
    /// Create an empty word map.
    pub fn new() -> Self {
        Default::default()
    }

    /// A word map containing entries from the curated dictionary.
    pub fn curated() -> Arc<Self> {
        /// A word map containing entries from the curated dictionary.
        static CURATED: LazyLock<Arc<WordMap>> = LazyLock::new(|| {
            Arc::new(WordMap::from_rune_files(CURATED_DICT_STR, ANNOTATIONS_STR).unwrap())
        });

        (*CURATED).clone()
    }

    #[inline]
    fn spelling(&self, word: &StoredWord) -> &[char] {
        let start = word.chars_start as usize;
        let end = start + word.chars_len as usize;
        &self.chars[start..end]
    }

    #[inline]
    fn case_folded_indices(&self, id: CaseFoldedWordId) -> CaseFoldedSlice<'_> {
        match self.case_folded.get(&id).copied() {
            None => CaseFoldedSlice::Empty,
            Some(v) if (v & OVERFLOW_BIT) == 0 => CaseFoldedSlice::Single(v),
            Some(v) => CaseFoldedSlice::Many(&self.overflow[(v & !OVERFLOW_BIT) as usize]),
        }
    }

    /// Does the word map contain a word with the given [`CanonicalWordId`]?
    pub fn contains_canonical(&self, id: CanonicalWordId) -> bool {
        self.canonical.contains_key(&id)
    }

    /// Does the word map contain any words with the given [`CaseFoldedWordId`]?
    pub fn contains_case_folded(&self, id: CaseFoldedWordId) -> bool {
        self.case_folded.contains_key(&id)
    }

    /// Get metadata and canonical spelling for a canonical word identifier.
    pub fn get_canonical(&self, id: CanonicalWordId) -> Option<(&DictWordMetadata, &[char])> {
        self.canonical
            .get(&id)
            .map(|w| (&w.metadata, self.spelling(w)))
    }

    /// Get the entries corresponding to the provided [`CaseFoldedWordId`].
    pub fn get_case_folded(
        &self,
        id: CaseFoldedWordId,
    ) -> impl ExactSizeIterator<Item = (&DictWordMetadata, &[char])> {
        let slice = self.case_folded_indices(id);
        let len = slice.as_indices().len();
        (0..len).map(move |i| {
            let canonical_index = slice.as_indices()[i] as usize;
            let w = &self.canonical[canonical_index];
            (&w.metadata, self.spelling(w))
        })
    }

    /// Convenience wrapper for [`Self::get_case_folded`].
    pub fn get_case_folded_chars(
        &self,
        word: &[char],
    ) -> impl ExactSizeIterator<Item = (&DictWordMetadata, &[char])> + use<'_> {
        self.get_case_folded(CaseFoldedWordId::from_word_chars(word).0)
    }

    /// Borrow a word's metadata mutably
    pub fn get_metadata_mut_canonical(
        &mut self,
        id: CanonicalWordId,
    ) -> Option<&mut DictWordMetadata> {
        self.canonical.get_mut(&id).map(|v| &mut v.metadata)
    }

    /// Insert an entry into the word map.
    ///
    /// This will merge the new metadata with the existing if an entry with an identical
    /// [`CanonicalWordId`] is already contained in the word map.
    ///
    /// If you are appending many words, consider using [`Self::extend`] instead.
    pub fn insert(&mut self, entry: WordMapEntry) {
        let (canonical_id, case_folded_id) =
            (entry.word_ids.canonical(), entry.word_ids.case_folded());

        if let Some(existing_entry) = self.canonical.get_mut(&canonical_id) {
            existing_entry.metadata.merge(&entry.metadata);
        } else {
            let chars_start = u32::try_from(self.chars.len()).expect("WordMap char arena overflow");
            let chars_len =
                u16::try_from(entry.canonical_spelling.len()).expect("word exceeds u16 length");
            self.chars.extend_from_slice(&entry.canonical_spelling);
            let stored = StoredWord {
                metadata: entry.metadata,
                chars_start,
                chars_len,
            };
            let (canonical_idx, _) = self.canonical.insert_full(canonical_id, stored);
            let idx_u32 = u32::try_from(canonical_idx).expect("WordMap entry count overflow");
            match self.case_folded.get_mut(&case_folded_id) {
                Some(slot) => {
                    if (*slot & OVERFLOW_BIT) == 0 {
                        let first = *slot;
                        if first != idx_u32 {
                            let overflow_idx =
                                u32::try_from(self.overflow.len()).expect("overflow index");
                            self.overflow.push(vec![first, idx_u32]);
                            *slot = OVERFLOW_BIT | overflow_idx;
                        }
                    } else {
                        let list = &mut self.overflow[(*slot & !OVERFLOW_BIT) as usize];
                        if !list.contains(&idx_u32) {
                            list.push(idx_u32);
                        }
                    }
                }
                None => {
                    self.case_folded.insert(case_folded_id, idx_u32);
                }
            }
        }
    }

    /// Reserves capacity for at least `additional` more elements to be inserted
    /// in the `WordMap`.
    pub fn reserve(&mut self, additional: usize) {
        self.canonical.reserve(additional);
        self.case_folded.reserve(additional);
    }

    // longhand: fetch spelling and metadata together, in iter() order.
    pub(super) fn entry_at(&self, index: usize) -> (&DictWordMetadata, &[char]) {
        let (_, word) = self.canonical.get_index(index).expect("FST row in its source map");
        (&word.metadata, self.spelling(word))
    }

    /// Iterate through the canonical spellings and metadata of the words in the map.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = (&DictWordMetadata, &[char])> {
        self.canonical
            .values()
            .map(|w| (&w.metadata, self.spelling(w)))
    }

    /// The number of words in the word map.
    pub fn len(&self) -> usize {
        self.canonical.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            canonical: IndexMap::with_capacity_and_hasher(capacity, DefaultHashBuilder::default()),
            chars: Vec::with_capacity(capacity.saturating_mul(9)),
            case_folded: HashMap::with_capacity(capacity),
            overflow: Vec::new(),
        }
    }

    pub fn from_rune_files(word_list: &str, attr_list: &str) -> Result<Self, rune::Error> {
        let word_list = parse_word_list(word_list)?;
        let attr_list = AttributeList::parse(attr_list)?;

        // longhand: pre-size for affix expansion (~3x root words) to avoid
        // repeated multi-megabyte hash-table reallocations during startup.
        let estimated = word_list.len().saturating_mul(3);
        let mut word_map = WordMap::with_capacity(estimated);

        attr_list.expand_annotated_words(word_list, &mut word_map);
        // longhand: release hash-table and arena growth slack after bulk loading.
        word_map.shrink_to_fit();

        Ok(word_map)
    }

    // longhand: reclaim unused capacity after bulk construction.
    pub fn shrink_to_fit(&mut self) {
        self.canonical.shrink_to_fit();
        self.chars.shrink_to_fit();
        self.case_folded.shrink_to_fit();
        self.overflow.shrink_to_fit();
        for list in &mut self.overflow {
            list.shrink_to_fit();
        }
    }
}

// Functions for backward compatibility.
impl WordMap {
    /// Append a single word to the dictionary.
    pub fn append_word(&mut self, word: impl AsRef<[char]>, metadata: DictWordMetadata) {
        self.insert(WordMapEntry::new(word.as_ref()).with_md(metadata));
    }

    /// Append a single word to the dictionary.
    pub fn append_word_str(&mut self, word: &str, metadata: DictWordMetadata) {
        self.insert(WordMapEntry::new_str(word).with_md(metadata));
    }

    /// Appends words to the dictionary.
    pub fn extend_words(
        &mut self,
        words: impl IntoIterator<Item = (impl AsRef<[char]>, DictWordMetadata)>,
    ) {
        self.extend(words.into_iter().map(|(canonical_spelling, metadata)| {
            WordMapEntry::new(canonical_spelling.as_ref()).with_md(metadata)
        }))
    }
}

impl Extend<WordMapEntry> for WordMap {
    fn extend<T: IntoIterator<Item = WordMapEntry>>(&mut self, iter: T) {
        let iter = iter.into_iter();
        let reserve = if self.is_empty() {
            iter.size_hint().0
        } else {
            iter.size_hint().0.div_ceil(2)
        };
        self.reserve(reserve);
        iter.for_each(move |wme| {
            self.insert(wme);
        });
    }
}

impl IntoIterator for WordMap {
    type Item = WordMapEntry;
    type IntoIter = std::vec::IntoIter<WordMapEntry>;

    fn into_iter(self) -> Self::IntoIter {
        let chars = self.chars;
        let entries: Vec<WordMapEntry> = self
            .canonical
            .into_values()
            .map(|w| {
                let start = w.chars_start as usize;
                let end = start + w.chars_len as usize;
                let spelling: CharString = chars[start..end].into();
                WordMapEntry::new(spelling).with_md(w.metadata)
            })
            .collect();
        entries.into_iter()
    }
}

impl FromIterator<WordMapEntry> for WordMap {
    fn from_iter<T: IntoIterator<Item = WordMapEntry>>(iter: T) -> Self {
        let mut out = Self::new();
        out.extend(iter);
        out
    }
}
