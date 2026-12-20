# harper-core (vendored)

- Upstream: [harper](https://github.com/automattic/harper), crate
  `harper-core`, published as `harper-core` **3.2.0** (git
  `ea9ab1b8f95be99a5d4040c53be92a6c2ad7f7f3`, from
  `.cargo_vcs_info.json`).
- Copied unmodified from crates.io; the workspace uses it through
  `[patch.crates-io]` in the root `Cargo.toml`.
- License: Apache-2.0 (`LICENSE`).

## Why

Profiling Longhand's idle memory usage and startup latency showed that
initializing `harper-core` added ~155 MB of permanent anonymous heap
memory (~80% of the app's heap) and ~300 ms of first-build latency due
to redundant curated dictionary allocations.

## Changes

Each is marked with a `// longhand:` comment.

1. **Share `MutableDictionary::curated()` inside `FstDictionary::curated()`.**
   Upstream deep-cloned `MutableDictionary::curated()` and constructed a
   second copy of the full curated `WordMap` (~65 MB) inside
   `FstDictionary::DICT`, keeping both copies resident forever. Added
   `FstDictionary::from_mutable(Arc<MutableDictionary>)` so
   `FstDictionary::curated()` builds only the ~2.6 MB FST directly from
   the shared `Arc<MutableDictionary>`. File:
   `src/spell/fst_dictionary.rs`.
2. **Avoid building `TrieDictionary::curated()` for `SplitWords`.**
   `SplitWords` was the only linter in `LintGroup::new_curated` using
   `TrieDictionary::curated()` (~28 MB `Trie<char>`), solely to check
   which prefixes `chars[..k]` of an unrecognized word are exact
   dictionary words. It now queries `FstDictionary::curated()` directly
   with `contains_exact_word(&chars[..k])` for `1..chars.len()`. File:
   `src/linting/split_words.rs`.
3. **Compact `WordMap` storage and flat FST construction.**
   - Replaced inline 72-byte `CharString` (`SmallVec<[char; 16]>`) and
     redundant 16-byte `WordIdPair` inside `WordMap::canonical` with a flat
     `Vec<char>` arena plus `(chars_start: u32, chars_len: u16)` offsets.
   - Packed `WordMap::case_folded` values into a single `u32` (high bit 0 =
     single canonical index, high bit 1 = index into `overflow: Vec<Vec<u32>>`),
     halving `case_folded`'s hash-table footprint and avoiding ~150k per-word
     heap allocations.
   - Pre-sized `WordMap` in `WordMap::from_rune_files` and added
     `WordMap::shrink_to_fit()` to release growth slack.
   - Built `FstDictionary::from_mutable` from one flat UTF-8 buffer +
     `(start, len, id)` index slice instead of allocating ~200k temporary
     `String`s.
   Files: `src/spell/word_map/mod.rs`, `src/spell/mutable_dictionary.rs`,
   `src/spell/fst_dictionary.rs`.
4. **Exempt `"earlier"` in `ThatThan`.**
   `ThatThan` exempted `"later"` (for temporal phrases like *"later that
   day"* and complement clauses like *"gathered later that …"*) but not
   `"earlier"`, causing false positives on *"earlier that day"* and
   *"said earlier that …"*. Added `"earlier"` to the exception list.
   File: `src/linting/that_than.rs`.

## Upstream

Not yet proposed upstream. All four changes are small, preserve
existing public APIs and test behavior, and would make clean upstream
pull requests.
