# fontdb (vendored)

- Upstream: [fontdb](https://github.com/RazrFalcon/fontdb), published as
  `fontdb` **0.23.0** (git `62cfd96671eba4debe73eeecf541b1a3a051d223`,
  from `.cargo_vcs_info.json`).
- Copied unmodified from crates.io; the workspace uses it through
  `[patch.crates-io]` in the root `Cargo.toml`.
- License: MIT (`LICENSE`).

## Why

On Linux, GPUI initializes `CosmicTextSystem` synchronously at startup,
which calls `fontdb::Database::load_system_fonts()`. With thousands of
installed system fonts (e.g., Fedora's Noto collection), sequential
directory scanning and font-header parsing stalls cold startup for over
a second and adds tens of milliseconds even with a warm disk cache.

## Changes

Each is marked with a `// longhand:` comment.

1. **Parallel font file loading and directory deduplication.**
   `load_fontconfig` now deduplicates fontconfig `<dir>` paths and
   collects all candidate font files first, and `load_font_files` parses
   them in parallel across up to 8 threads via `std::thread::scope`
   before inserting the resulting `FaceInfo` entries in deterministic
   order. File: `src/lib.rs`.
2. **Mtime- and size-validated disk cache for system fonts.**
   `load_system_fonts` collects system font paths across all platforms
   and checks an atomic binary cache (`fontdb-v1.bin` under the user's
   cache directory; bypassable with `LONGHAND_NO_FONT_CACHE=1`). Each
   file's cached `FaceInfo` entries are reused whenever `(len, mtime)`
   matches `std::fs::metadata`, avoiding opening and memory-mapping
   hundreds of megabytes of unchanged system font files on cold boot.
   Added, modified, or removed files trigger a partial re-parse and
   atomic cache refresh. Files: `src/cache.rs`, `src/lib.rs`.
3. **Deprecation warning cleanup.**
   Replaced deprecated `core::u64::MAX` with `u64::MAX` in `ID::dummy`
   so building `fontdb` as a path dependency produces zero warnings.
   File: `src/lib.rs`.
4. **Fontconfig directory-mtime snapshot cache (`fontdb-fc-v1.bin`).**
   `load_fontconfig` checks a compact snapshot cache storing resolved generic
   family aliases, deduplicated file paths, `FaceInfo` entries, and the
   `(path, mtime)` list of fontconfig config paths and every traversed font
   directory. When all watched mtimes match (and `FONTCONFIG_FILE` is
   unchanged), startup skips fontconfig XML parsing, recursive directory
   walking, symlink canonicalization, and per-file `stat()` calls, streaming
   `FaceInfo` entries directly into `self.faces`. Any directory or config
   change falls back to the full fontconfig + per-file `fontdb-v1.bin` path
   and refreshes the snapshot atomically. Files: `src/cache.rs`, `src/lib.rs`.

## Upstream

Not yet proposed upstream. Parallel directory loading behind the `std`
feature (using `std::thread::scope`, with no extra dependencies) would
be a small, self-contained pull request.
