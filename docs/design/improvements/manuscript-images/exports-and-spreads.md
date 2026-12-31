# Exports and spread pagination

This part covers **Phase 2**: rendering inline images, figures, plates,
panoramic spreads and paired spreads across Book PDF (Typst), EPUB 3, Draft and
Standard Manuscript DOCX/ODT, and Markdown.

## 1. Book PDF (`crates/longhand-pdf`)

### Virtual image assets in `LonghandWorld`

In `crates/longhand-pdf/src/world.rs`:

- Extend `LonghandWorld` with `files: BTreeMap<FileId, Bytes>` built from
  `book.assets` (plus any `Edition` front/back matter images). Intern each path
  as `RootedPath::new(VirtualRoot::Project, VirtualPath::new(&asset.path)?)`.
- In `World::file(&self, id: FileId)`, look up `id` in `self.files` before
  returning `Err(not_found(id))`.
- Keep the strict determinism guarantee: `LonghandWorld` still never touches
  the filesystem or network; BMP/TIFF assets are transcoded to PNG before
  insertion into `files`.
- Missing assets (present in `book.missing_assets`) emit a subtle bordered
  placeholder box (`#lh-missing(alt, path)`) rather than aborting Typst
  compilation, while surfacing a preflight warning in `Preview`.

### Page geometry, bleed and quiet furniture

In `crates/longhand-pdf/src/markup/book.rs` and `book.typ`:

- **Bleed (`Edition::bleed`, inches, default `0.0`):**
  - When `e.bleed > 0.0`, keep the physical PDF page size at
    `(e.width + e.bleed)` × `(e.height + 2 * e.bleed)` (outer, top and bottom
    bleed — standard print-on-demand geometry where the spine edge has no
    bleed), and increase the page's outer/top/bottom margins by `e.bleed` so
    the text block sits at the exact same trim coordinates.
  - Store `#let lh-bleed = <bleed>in`, `#let lh-trim-w = <w>in`,
    `#let lh-trim-h = <h>in`, `#let lh-gutter = <gutter>in`,
    `#let lh-inside = <inside>in`, `#let lh-outside = <outside>in`,
    `#let lh-top = <top>in`, `#let lh-bottom = <bottom>in`.
- **Quiet headers and folios:**
  - Extend `lh-quiet(p)` in `book.typ` to also return `true` when page `p`
    contains `<lh-plate>` or `<lh-spread>` metadata (so running heads and
    folios are suppressed automatically on full-page plates and both halves of
    every spread).

### Rendering each image form in Typst

1. **Inline image:**
   ```typst
   #box(height: <h>em, baseline: 15%, image(<path>, height: 100%))
   ```
2. **Block figure:**
   ```typst
   #lh-figure(<path>, width: <w>%, align: <left|center|right>, caption: <opt>)
   ```
   Unbreakable block (`breakable: false`) with `1em` vertical breathing room,
   no first-line indent, and centered 9 pt italic caption below when present.
3. **Full-page plate:**
   - If `facing_opening == true` and `e.recto == true` and this plate is the
     first block of a chapter: emit the plate on an **even (verso)** page
     *before* `#pagebreak(to: "odd")` and the chapter title! If `e.recto == false`,
     emit as a normal plate before the chapter title.
   - Otherwise break to a fresh page (`#pagebreak(weak: true)`), emit
     `#metadata(none) <lh-plate>`, and draw the image filling either the
     margin-safe text box (`bleed == false`) or the full trimmed+bleed page
     (`bleed == true`, using negative margin offsets via `#place(top + left, dx: ..., dy: ...)`).
   - Caption (if any and `bleed == false`) sits below the image at the bottom
     of the plate box.
4. **Panoramic spread (`e.facing == true`):**
   - Always starts on an **even (verso)** page (`#pagebreak(to: "even", weak: true)`),
     followed by `#metadata(none) <lh-spread>`, the verso half, `#pagebreak()`,
     `#metadata(none) <lh-spread>`, the recto half, and `#pagebreak()`.
   - **Single-image clipping math** (zero raster duplication; works for SVGs too):
     - Let `box_w` and `box_h` be the target half-page artwork box on each page:
       - If `bleed == true`: `box_w = trim_w + bleed` (spanning from the spine
         to the outer bleed edge), `box_h = trim_h + 2 * bleed`.
       - If `bleed == false`: `box_w = trim_w - outside - inner_pad`,
         `box_h = trim_h - top - bottom`, where `inner_pad` depends on spine mode:
     - **Three spine modes** (resolve `SpreadSpine::Edition` → `e.spread_spine`):
       1. **`Continuous` (exact 50/50):** `inner_pad = 0pt`; total virtual
          spread width `S = 2 * box_w`. Verso clips `[0, box_w]` (`dx: 0pt`);
          recto clips `[box_w, 2 * box_w]` (`dx: -box_w`).
       2. **`Gutter` (binding-safe split):** `inner_pad = lh-inside + lh-gutter`
          on both sides (image stops at the inside margin on each page, leaving
          a clean symmetric center channel). Total virtual spread width
          `S = 2 * box_w`. Verso clips `[0, box_w]` (`dx: 0pt`); recto clips
          `[box_w, 2 * box_w]` (`dx: -box_w`).
       3. **`Overlap` (creep compensation):** `inner_pad = 0pt`; let
          `ov = max(lh-gutter, 0.125in)`. Total virtual spread width
          `S = 2 * box_w - ov`. Verso clips `[0, box_w]` (`dx: 0pt`); recto
          clips `[box_w - ov, 2 * box_w - ov]` (`dx: -(box_w - ov)`). The
          center `ov` strip repeats on both inner edges so glue creep swallows
          the duplicate rather than missing detail.
     - **Fit mode:**
       - `Contain`: compute scaled `(draw_w, draw_h)` in Rust from
         `asset.metrics` so the image fits inside `(S, box_h)` preserving
         aspect ratio, centered horizontally (`pad_x = (S - draw_w) / 2`) and
         vertically (`pad_y = (box_h - draw_h) / 2`), and pass exact lengths to
         `#box(clip: true, width: box_w, height: box_h, move(dx: ..., dy: pad_y, image(path, width: draw_w, height: draw_h)))`.
       - `Cover`: scale `(draw_w, draw_h)` to cover `(S, box_h)`, centered with
         negative `pad_x` / `pad_y` overflow clipped cleanly by `#box(clip: true)`.
     - Computing exact `(draw_w, draw_h, dx_verso, dx_recto, dy)` in Rust from
       `ImageMetrics` keeps `book.typ` tiny, deterministic and easy to unit test!
   - **Non-facing fallback (`e.facing == false`):** render as a single full-width
     plate on its own page and record a non-fatal notice in `Preview::warnings`.
5. **Paired spread:**
   - Starts on an even (verso) page (when `e.facing == true`).
   - Emit `#metadata("lh-paired-start-<i>") <lh-paired-start>`, render `verso`
     (either a plate image or a page-sized container of blocks), `#pagebreak()`,
     `#metadata("lh-paired-mid-<i>") <lh-paired-mid>`, render `recto`,
     `#metadata("lh-paired-end-<i>") <lh-paired-end>`, `#pagebreak()`.
   - **Overflow check in `pages.rs`:** compare physical pages of
     `lh-paired-start-<i>`, `lh-paired-mid-<i>` and `lh-paired-end-<i>` via
     `document.introspector()`. If `mid != start + 1` or `end != mid`, emit a
     preflight warning naming the overflowing side (*"Left/Right side of paired
     spread overflows one page"*).

### Two-pass floating verso pagination

When a book has one or more spreads with `Placement::Float` and `e.facing == true`:

1. **Why this converges rapidly:** inserting a 2-page spread on an odd→even
   boundary shifts all following pages by **`+2`**, preserving `page % 2`
   (odd/even parity) for every subsequent page in the book.
2. **Algorithm (`crates/longhand-pdf/src/float.rs`):**
   - Identify every floating spread by `(chapter_idx, scene_idx, block_idx)`.
   - **Pass 1:** Emit markup with floating spreads omitted at their anchors.
     Emit `#metadata("a:<id>") <lh-float-anchor>` at each anchor and
     `#metadata("b:<c>:<s_i>:<b_i>") <lh-block-end>` immediately after every
     subsequent top-level block in the same chapter (not inside quotes or
     footnotes).
   - Compile with `world::compile` and inspect physical 1-based page numbers
     via `document.introspector().elements().query_labelled()`.
   - For each floating spread anchored on physical page `p_anchor`:
     - Walk subsequent `lh-block-end` markers in the same chapter to find the
       **first boundary** where block `k` ends on an **odd** page `p >= p_anchor`
       and block `k + 1` starts on `p + 1` (even) — OR if no clean transition
       exists on `p`, the **last** `lh-block-end` on the first odd page
       `p >= p_anchor`.
     - If the chapter ends before any odd page (i.e. chapter ends on an even
       page), place the spread at the end of the chapter (which falls back to
       `#pagebreak(to: "even")` and records a blank-recto preflight notice).
     - Record `resolved_slot[spread_id] = (c, s_i, after_b_i)`.
   - **Pass 2 (and convergence guard):** Emit final markup placing each spread
     immediately after its resolved block (multiple spreads resolving to the
     same slot emit consecutively as back-to-back spreads), omitting Pass 1
     block-end markers. If any spread's resolved page fell on an unexpected
     parity (only possible after a chapter-end blank page flipped parity by +1),
     re-run up to a hard cap of **3 passes**; if still unstable, fall back to
     `Placement::Break` for that spread.
   - Record how many paragraphs each floating spread moved in `Preview::warnings`
     only if it hit a fallback (clean floats stay quiet).

## 2. EPUB 3 (`crates/longhand-core/src/export/epub.rs`, `xhtml.rs`)

- **Manifest & bundling:** Iterate `book.assets` in `BTreeMap` order. For each
  asset, call `media::for_target(Target::Epub)` to get `(bytes, ext, mime)`,
  write it stored (uncompressed) at `OEBPS/media/<stable-id>.<ext>`, and list
  it in `content.opf` `<manifest>` with unique ID `img-<n>`.
- **XHTML & CSS:**
  - **Inline image:** `<img src="media/…" alt="…" class="inline-img" style="height: 1.2em"/>`
    with CSS `.inline-img { width: auto; vertical-align: -0.15em; }`.
  - **Block figure:** `<figure class="figure" style="width: 65%; …"><img …/><figcaption>…</figcaption></figure>`.
  - **Plate & Panoramic spread:** Never slice a spread in reflowable EPUB. Emit
    the **full unsplit image** in `<figure class="spread-page"><img …/><figcaption>…</figcaption></figure>`
    with CSS `break-before: page; break-after: page; page-break-before: always; page-break-after: always; text-align: center;` and `img { max-width: 100%; max-height: 92vh; height: auto; }` so e-readers allow tap-to-zoom and landscape rotation cleanly.
  - **Paired spread:** Emit two consecutive `<section class="spread-side">`
    blocks (each `break-before: page; break-after: page`), preserving reading
    order (verso then recto).
  - **Missing asset:** Emit `<p class="raw">[Missing image: alt]</p>` so the
    EPUB stays 100% valid under `epubcheck`.

## 3. DOCX, ODT and Standard Manuscript Format

Add `pub include_images: bool` to `ManuscriptOptions` in
`crates/longhand-core/src/export.rs`:
- Default: `false` when `draft == false` (Standard Manuscript Format), `true`
  when `draft == true` (Draft DOCX / Draft ODT).
- Expose as an **Embed images** checkbox in the Export dialog for SMF formats.

### Placeholder mode (`include_images == false`)

Emit centered paragraphs (in `export/smf.rs`, shared by DOCX, ODT and
Manuscript PDF):
- Block figure: `[Illustration: <alt or caption>]` (fallback `[Illustration]`).
- Full-page plate: `[Plate: <alt or caption>]`.
- Panoramic spread: `[Two-page spread: <alt or caption>]`.
- Paired spread: `[Two-page spread: <verso summary> / <recto summary>]` (plus
  any text-side blocks immediately following if a side contains prose).
- Inline image: `[Image: <alt>]` (or `[Image]` if alt is empty).

### Embedded mode (`include_images == true`)

- **DOCX (`crates/longhand-core/src/export/docx.rs`):**
  - Use vendored `docx_rs::Pic::new_with_dimensions(png_or_jpeg_bytes, w_px, h_px).size(w_emu, h_emu)`
    inside `Run::new().add_image(pic)` (`1 inch = 914_400 EMU`, `1 pt = 12_700 EMU`).
  - Transcode WebP/SVG/BMP/TIFF via `media::for_target(Target::Office)` to PNG.
  - Inline image: sized to `height_em * font_pt` in EMU, width preserving aspect.
  - Block figure: scaled to `width_pct` of `smf::text_width(options.page)`
    (clamped to printable height), aligned left/center/right, followed by a
    centered caption paragraph if present.
  - Plate & panoramic spread: page break before and after, full unsplit image
    scaled to fit `text_width × text_height`, centered, with caption.
  - Paired spread: verso on its own page, page break, recto on the next page,
    page break.
  - *Check `vendor/docx-rs` during implementation:* confirm `Pic` writes valid
    media relationships and content types under LibreOffice / WordCraft; if
    `docx-rs` has any bug with JPEG or multiple images, fix it cleanly in
    `vendor/docx-rs` with a `// longhand:` comment and update
    `vendor/docx-rs/LONGHAND.md`.
- **ODT (`crates/longhand-core/src/export/odt/`):**
  - Store transcoded images in `Pictures/img-<n>.<ext>` (stored, uncompressed)
    and declare each `<manifest:file-entry>` in `META-INF/manifest.xml`.
  - Add `xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0"` and
    `xmlns:xlink="http://www.w3.org/1999/xlink"` to `NAMESPACES`.
  - Emit `<draw:frame draw:name="img-N" text:anchor-type="as-char" svg:width="…" svg:height="…"><draw:image xlink:href="Pictures/img-N.png" xlink:type="simple" xlink:show="embed" xlink:actuate="onLoad"/></draw:frame>`
    with optional `<svg:title>` / `<svg:desc>` for alt text.
  - Apply the same page-break and scaling rules as DOCX.

## 4. Markdown export (`crates/longhand-core/src/export/markdown.rs`)

- Emit the exact Pandoc-compatible Markdown syntax from
  [Data model, storage and formats](data-and-formats.md#the-five-forms) for all
  five forms (inline, figure, plate, panoramic spread, paired spread).
- Copy only the selected sample's images into a sibling `media/` folder,
  including when exporting to `exports/`. Reuse identical files. The save
  dialog covers only the Markdown file, so a different file at any image
  path stops export. Stage new images and publish them without overwriting
  files before replacing the Markdown file [atomically](../../../spec/interchange.md#io-021).
