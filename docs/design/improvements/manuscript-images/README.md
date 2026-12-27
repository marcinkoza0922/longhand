# Manuscript images and two-page spreads

Add images to Longhand manuscripts across every authoring surface and export
target: **inline images** inside sentences, **block figures**, **full-page
plates** (including chapter-opening verso plates), **panoramic two-page
spreads** (one wide image split across verso and recto at layout time), and
**paired two-page spreads** (two facing images, or an image facing short text).

This directory is an implementation-ready specification intended to be executed
phase by phase without ambiguity.

## Parts

- [Data model, storage and formats](data-and-formats.md): the `media/` folder,
  manifest format 12, reversible scene HTML and Markdown syntax, `longhand-core`
  AST, asset probing, collation `Plate` hint and MCP behavior.
- [Exports and spread pagination](exports-and-spreads.md): Typst virtual file
  loading, `#box(clip: true)` spine slicing, two-pass verso-floating
  pagination, EPUB 3, DOCX/ODT, Standard Manuscript Format placeholders and
  Markdown export.
- [Editor, Reading mode and Book layout](editor-and-book-layout.md): inline
  tokens and preview cards in the prose editor, the image popover, Reading mode,
  print-edition `bleed`/spine/matter controls, flush spread previews, preflight
  warnings and verification.

## Settled product decisions

1. **Dedicated `media/` folder.** Manuscript images live in top-level `media/`
   (beside `research/` and `notes/`), never mixed with reference clutter.
   Imports default to **Keep original** (no lossy downscale to 1920 px WebP) so
   300+ DPI print spreads and vector SVGs stay intact.
2. **Five image forms, one canonical text representation.** Inline images,
   block figures, full-page plates, panoramic spreads and paired spreads all
   round-trip cleanly between scene HTML and the internal Markdown buffer.
3. **Both panoramic and paired spreads.** A single panoramic file is sliced at
   layout time in Typst (zero duplicate cropped files on disk); a paired spread
   pins two distinct sides (image+image or image+short text) to verso+recto.
   A plate on a chapter opening can target the facing verso opposite a recto
   chapter title.
4. **Industry-standard SMF behavior.** Standard Manuscript Format (DOCX, ODT,
   Manuscript PDF) defaults to centered bracketed art placeholders
   (`[Two-page spread: …]`), with an **Embed images** export checkbox (off by
   default). Draft DOCX/ODT, EPUB 3, Book PDF and Reading mode embed images by
   default.
5. **Zero new third-party crates.** `longhand-core` already depends on `image`,
   `webp`, `resvg`, `roxmltree`, `pulldown-cmark`, `zip` and vendored
   `docx-rs`; `longhand-pdf` already embeds `typst` 0.15.1.

## Implementation order

Execute in four self-contained phases. Keep `cargo nextest run --profile agent`,
`cargo xtask lint` and `cargo lint-rs` green after each phase.

| Phase | Scope | Primary crates | Key verification |
|---|---|---|---|
| **1. Core & formats** | `media/` store & probing, format 12 upgrade-on-write, `Inline::Image` & `Block::Image`, Markdown/HTML round-trip, `Book::assets`, `CollationHint::Plate`, word counts, fuzz target updates | `longhand-core`, `longhand-fuzz` | Round-trip tests, malformed HTML rejection, word-count exclusion, DPI & missing-file diagnostics |
| **2. Exporters & spreads** | `LonghandWorld` virtual files, Typst inline/figure/plate/spread markup, 2-pass floating verso placement, EPUB 3, Draft & SMF DOCX/ODT, Markdown | `longhand-core`, `longhand-pdf` | Golden Typst/XHTML/DOCX/ODT tests, parity & 2-pass float tests, `--run-ignored only external_checks` |
| **3. Editor & Reading mode** | `InsertImage`, drag-and-drop, inline image tokens, block/spread overlay cards, image popover, Reading mode & Continuous draft | `longhand` | Editor & workspace tests, undo/redo/motion tests, headless `cargo xtask shot` checks |
| **4. Book layout & manual** | `Edition` `bleed`/`spread_spine`/`Matter` plates & spreads, flush facing preview with guides, preflight panel, manual chapters | `longhand-core`, `longhand-pdf`, `longhand` | Edition save/load/validation tests, DPI/overflow/blank-recto warning tests, manual & `cargo xtask lint` |

## Agent guardrails

Before writing code, review `AGENTS.md` and observe every repository rule:

- Keep every `.rs` file at or under **500 lines** (split into submodules along
  clean seams; use `foo.rs` + `foo/`, never `foo/mod.rs`). Every `.rs` file in
  `crates/` starts with a `//!` doc comment.
- No `unwrap()`, `panic!`, `as` casts, indexing/slicing (`v[i]`, `&s[a..b]`),
  wildcard enum matches (`_ =>`), `#[allow]` (use `#[expect(lint, reason = "...")]`),
  or `let _ =` on fallible results/tasks. Use `longhand_core::num::LossyFrom`
  for deliberate numeric conversions and `BTreeMap` (not `HashMap`) wherever
  iteration order affects written files or generated markup.
- Follow the [visual and interaction style guide](../../ui/style-guide.md) and
  [shared vocabulary](../../ui/README.md#one-word-per-thing) for all UI labels,
  tooltips, empty states and validation messages.
