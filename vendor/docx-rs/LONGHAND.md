# docx-rs (vendored)

- Upstream: [docx-rs](https://github.com/bokuweb/docx-rs), crate
  `docx-core`, published as `docx-rs` **0.4.22** (git
  `f04cf8b47a925b2b6fff850dcb75069aae89dab4`, from `.cargo_vcs_info.json`).
- Copied unmodified from crates.io; the workspace uses it through
  `[patch.crates-io]` in the root `Cargo.toml`.
- License: MIT (`LICENSE`). The published crate has no license file, so
  `LICENSE` was taken from the upstream repository at the same commit.

## Why

Longhand's DOCX manuscript writer (`crates/longhand-core/src/export/docx.rs`)
needs three things docx-rs couldn't write: small caps, the number at the
start of each footnote (`<w:footnoteRef/>`; without it Word shows none),
and the title, author and language in the core properties (the fields were
private and written as "unknown"), with the language also in the default
run properties. The writer used to edit the generated XML before zipping
it; now docx-rs writes them.

## Changes

Each is marked with a `// longhand:` comment (new files say so at the top),
and each has tests in the crate's style beside the code.

1. **Small caps, and caps on runs and styles.** A `SmallCaps` element
   (`w:smallCaps`, modelled on `Caps`, so `<w:smallCaps w:val="true" />`),
   `RunProperty::small_caps` and a `small_caps` field written right after
   `caps`; `Run::caps` and `Run::small_caps`, `Style::caps` and
   `Style::small_caps` (upstream had `caps` on `RunProperty` only). Files:
   `src/documents/elements/small_caps.rs` (new), `run_property.rs`,
   `run.rs`, `style.rs`, `mod.rs`; `src/xml_builder/elements.rs`.
2. **The footnote reference mark.** A `FootnoteRef` element
   (`w:footnoteRef`, modelled on `CarriageReturn`), a
   `RunChild::FootnoteRef` variant (written, serialized to JSON as
   `{"type":"footnoteRef"}`, skipped by the document tree visitor) and
   `Run::add_footnote_ref()`, for a footnote's own content. Unlike
   `add_footnote_reference` it leaves the run's properties alone; style the
   run `FootnoteReference` as Word does. Files:
   `src/documents/elements/footnote_ref.rs` (new), `run.rs`, `mod.rs`;
   `src/documents/document_tree.rs`; `src/xml_builder/elements.rs`;
   `src/documents/mod.rs` (a test).
3. **Language.** A `Lang` element (`w:lang`, `w:val` only, escaped),
   `RunProperty::lang` / `Run::lang` (written last in `w:rPr`), and the
   default language: `RunPropertyDefault::lang`, `DocDefaults::lang`,
   `Styles::default_lang`, `Docx::default_lang`. Files:
   `src/documents/elements/lang.rs` (new), `run_property.rs`, `run.rs`,
   `run_property_default.rs`, `doc_defaults.rs`, `mod.rs`;
   `src/documents/styles.rs`, `src/documents/mod.rs`;
   `src/xml_builder/elements.rs`.
4. **Core property setters.** `title`, `creator`, `last_modified_by` and
   `language` on `CoreProps`, `DocProps` and `Docx`, like the existing
   `created_at` / `updated_at`. The values are escaped when set (as
   `Text::new` escapes): the XML builder writes element text as is, so
   upstream would write an `&` in a title unescaped. Files:
   `src/documents/doc_props/core.rs`, `src/documents/doc_props/mod.rs`,
   `src/documents/mod.rs`.

Not changed: the reader doesn't read `w:smallCaps`, `w:lang` or
`w:footnoteRef` (Longhand reads DOCX with its own importer), and
`subject`, `description` and `revision` still have no setters.

## Tests

The crate's own tests need the upstream repository's `fixtures/` (the
reader tests `include_bytes!` them), so they don't build from
`vendor/docx-rs`. To run them, check out upstream at the commit above,
copy `vendor/docx-rs/src/` over `docx-core/src/` and run
`cargo nextest run -p docx-rs` there: 393 tests pass (372 upstream, 21
ours). The changed files are rustfmt-clean with upstream's settings.

## Upstream

Nothing was found upstream for small caps, `w:footnoteRef` or core
property setters (searched issues and pull requests, and `main` as of
`fec8542`). Related:

- [#715 Include language directives?](https://github.com/bokuweb/docx-rs/issues/715)
  asks for `w:lang` on the reading side (open).
- [#716 Footnote support](https://github.com/bokuweb/docx-rs/issues/716) and
  [#718 Footnotes initial support](https://github.com/bokuweb/docx-rs/pull/718)
  added footnotes, without the reference mark inside them.
- [#827 Support caps](https://github.com/bokuweb/docx-rs/pull/827) added
  `w:caps`, the model for small caps.

Not yet proposed. Each change would make a small pull request on its own;
before sending, add reader support (`XMLElement` variants and
`reader/run_property.rs`, `reader/run.rs`), the remaining core property
setters, and the `docx-wasm` bindings, as upstream does for new
properties.
