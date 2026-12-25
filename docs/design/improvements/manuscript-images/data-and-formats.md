# Data model, storage and formats

This part covers **Phase 1**: how manuscript images are stored on disk,
represented in scene HTML and the editor's Markdown buffer, parsed into the
`Book` model, collated and exposed to agents.

## 1. Asset storage (`media/`)

Add a new module `crates/longhand-core/src/media.rs` (with submodules
`probe.rs` and `transcode.rs` to stay under 500 lines).

- **Folder:** Top-level `media/` inside the project root (`pub const MEDIA_DIR: &str = "media";`).
  Allow nested subfolders under `media/` (e.g. `media/maps/harbour.png`), using
  the same safe path validation as `research::valid_path` (no `..`, no absolute
  paths, no symlinks, ordinary filenames only, `/` separators).
- **Accepted formats:** Raster (`png`, `jpg`, `jpeg`, `webp`, `gif`, `bmp`,
  `tif`, `tiff`) and vector (`svg`).
- **Import semantics (`media::add_file`):**
  - Always **copy**, never move, external files into `media/` with collision-safe
    suffixing (`name-2.ext`, `name-3.ext`, …), reusing the atomic write helper
    in `crates/longhand-core/src/fsutil.rs`.
  - **Default to Keep original:** unlike `research/` (milestone 9), manuscript
    imports do **not** convert to WebP or downscale to 1920 px by default.
    Optional conversion remains available from the Large files dialog if a file
    exceeds `[versioning] max_file_mb`.
  - **Promote from `research/`:** if the writer picks a file already under
    `research/`, copy it into `media/` so the manuscript never depends on
    scratch reference files. If the file is already under `media/`, reference
    its existing relative path without duplicating it.
  - **Cover compatibility:** `[export] cover` in `longhand.toml` accepts paths
    under either `media/` or `research/`; new cover selections copy external
    files into `media/` by default while keeping existing `research/` cover
    paths valid.
- **Archive and VCS:**
  - `.longhand.zip` archive packing (`crates/longhand-core/src/export/archive.rs`)
    already packs project folders other than `.git` and `exports/`; verify
    `media/` is included and tested.
  - Git large-file checks (`crates/longhand-core/src/vcs/`) treat `media/`
    files like any other binary file under `max_file_mb` / `max_binaries_mb`.
    When **Shrink** in Large files renames a `media/` file (changing extension),
    update matching `src` paths in scenes and `longhand.toml` editions/cover
    (mirroring existing `export.cover` update behavior).

### Probing and transcoding (`media/probe.rs`, `media/transcode.rs`)

Use existing workspace crates only (`image` 0.25, `resvg` 0.51):

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind { Png, Jpeg, Webp, Gif, Bmp, Tiff, Svg }

#[derive(Debug, Clone, PartialEq)]
pub struct ImageMetrics {
    pub kind: MediaKind,
    /// Intrinsic pixel width/height (for SVG: viewBox width/height in CSS px,
    /// rounded up, at least 1×1).
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}
```

- **Raster probing:** decode header dimensions via `image::ImageReader` (apply
  EXIF orientation when computing display dimensions, matching `research::probe`).
- **SVG probing:** parse via `resvg::usvg::Tree::from_data` with `Options::default()`
  (disable external resource loading so untrusted SVGs never read disk or
  network) and read `tree.size().width()` / `height()`.
- **Transcoding (`media::for_target`):**
  - **Typst (PDF):** supports PNG, JPEG, GIF, SVG, WebP natively (pass bytes
    through unchanged; convert BMP/TIFF to PNG).
  - **EPUB 3:** pass PNG, JPEG, GIF, SVG unchanged; transcode WebP/BMP/TIFF to
    PNG (alpha present) or JPEG quality 90 (opaque) so older EPUB 3 readers
    render reliably.
  - **DOCX & ODT:** pass PNG and JPEG unchanged; transcode WebP/GIF/BMP/TIFF to
    PNG; rasterize SVG via `resvg` to PNG at **300 DPI** relative to the target
    printed width in inches (capped at 4096 px on the long edge).

## 2. Manifest format version

In `crates/longhand-core/src/manifest.rs`:

- Add `pub const IMAGE_FORMAT: u32 = 12;` and set `FORMAT_VERSION = IMAGE_FORMAT`.
- Allow formats `4..=12` in `Manifest::check_format`.
- **Upgrade-on-write:** opening an older project (formats 4–11) does not modify
  `longhand.toml`. The first time Longhand writes a scene containing an image,
  a `Plate` collation hint, or an edition with `bleed > 0` / `Matter::Plate` /
  `Matter::Spread`, upgrade `format` to `12` before writing.

## 3. Scene buffer syntax and HTML round-trip

Every image form must round-trip losslessly between the internal Markdown
buffer and `manuscript/scenes/<id>.html` (`crates/longhand-core/src/scene/html/read.rs`
and `write.rs`). Unknown attributes or unsupported tags must still be rejected
by the HTML reader, and resources are never loaded when parsing HTML.

### Attribute grammar

Attributes use Pandoc's `{…}` syntax (matching `[text]{.run …}` and
`::: centered` already parsed in `crates/longhand-core/src/manuscript/parse/`).
Quote values containing spaces with `"..."` (escaping `\"` and `\\` inside
quotes). Allowed keys:

| Key | Valid values | Applies to |
|---|---|---|
| `.plate` | class flag | Block image → full-page plate |
| `.spread` | class flag | Block image → panoramic two-page spread |
| `width` | `10%`–`100%` (integer %) or `narrow` (40%), `medium` (70%), `full` (100%) | Block figure |
| `align` | `left`, `center` (default), `right` | Block figure |
| `height` | `0.5em`–`4.0em` (e.g. `1em`, `1.2em`) | Inline image (default `1em`) |
| `caption` | quoted text | Figure, plate, panoramic spread, paired side |
| `fit` | `contain` (default), `cover` | Plate, spread, paired image side |
| `bleed` | `no` (default), `yes` | Plate, spread, paired image side |
| `placement` | `float` (default in chapter), `break` | Plate, spread |
| `spine` | `edition` (default, inherits `Edition::spread_spine`), `continuous`, `gutter`, `overlap` | Panoramic spread |
| `facing` | `none` (default), `opening` | Plate (places on verso facing chapter opening) |

Unrecognized or malformed attribute blocks stay literal text so unfinished
hand typing never loses characters (same invariant as `draft::spans`).

### The five forms

1. **Inline image** (inside a paragraph with other text or line breaks):
   - Buffer: `She pressed the ![Crescent seal](media/crescent.svg){height=1.2em} into the wax.`
   - HTML: `<p>She pressed the <img src="media/crescent.svg" alt="Crescent seal" data-height="1.2em"/> into the wax.</p>`
   - Default `height=1em` omits `data-height` on disk.

2. **Block figure** (a paragraph containing only one image, without `.plate` or `.spread`):
   - Buffer: `![The docks at low tide](media/docks.png){width=65% caption="Port Calder, 1182"}`
   - HTML:
     ```html
     <figure class="figure" data-width="65%">
       <img src="media/docks.png" alt="The docks at low tide"/>
       <figcaption>Port Calder, 1182</figcaption>
     </figure>
     ```
   - Omit `data-width`, `data-align` and `<figcaption>` when default/empty.

3. **Full-page plate** (standalone image with `.plate`):
   - Buffer: `![Frontispiece](media/frontispiece.png){.plate fit=cover bleed=yes facing=opening}`
   - HTML:
     ```html
     <figure class="plate" data-fit="cover" data-bleed="yes" data-facing="opening">
       <img src="media/frontispiece.png" alt="Frontispiece"/>
     </figure>
     ```

4. **Panoramic spread** (standalone image with `.spread`):
   - Buffer: `![Harbour map](media/harbour-map.png){.spread placement=float spine=gutter}`
   - HTML:
     ```html
     <figure class="spread" data-placement="float" data-spine="gutter">
       <img src="media/harbour-map.png" alt="Harbour map"/>
     </figure>
     ```

5. **Paired spread** (Pandoc fenced div `::: spread` … `:::`):
   - Buffer (image + image):
     ```markdown
     ::: spread {placement=break}
     ![West coast](media/west.png){fit=cover}

     ![East coast](media/east.png){fit=cover}
     :::
     ```
   - Buffer (image + short text; either side may use `::: left` or `::: right`):
     ```markdown
     ::: spread {placement=break}
     ![The Eastern Reach](media/east-map.png){fit=cover}

     ::: right
     ### Gazetteer

     Port Calder sits at the mouth of the Tarn.
     :::
     :::
     ```
   - HTML:
     ```html
     <figure class="spread" data-kind="paired" data-placement="break">
       <div data-side="verso"><img src="media/east-map.png" alt="The Eastern Reach" data-fit="cover"/></div>
       <div data-side="recto"><h3>Gazetteer</h3><p>Port Calder sits at the mouth of the Tarn.</p></div>
     </figure>
     ```
   - Validation rule: a paired spread must have **exactly two sides** (verso,
     then recto). A `::: spread` div with fewer or more than two sides stays
     `Block::Raw` during parsing rather than panicking or dropping content.
     Nested `::: spread` inside a paired spread is rejected (kept raw).

## 4. `longhand-core` AST and `Book` asset table

Extend `crates/longhand-core/src/manuscript.rs` (extracting image types into
`crates/longhand-core/src/manuscript/image.rs` to respect the 500-line cap):

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct InlineImage {
    pub path: String,
    pub alt: String,
    /// Height in em (0.5..=4.0, default 1.0).
    pub height_em: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ImageAlign { Left, #[default] Center, Right }

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FitMode { #[default] Contain, Cover }

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Placement { #[default] Float, Break }

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpineMode { #[default] Continuous, Gutter, Overlap }

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpreadSpine { #[default] Edition, Override(SpineMode) }

#[derive(Debug, Clone, PartialEq)]
pub struct PlateImage {
    pub path: String,
    pub alt: String,
    pub caption: Option<String>,
    pub fit: FitMode,
    pub bleed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpreadSide {
    Image(PlateImage),
    Text(Vec<Block>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Figure {
    Block {
        path: String,
        alt: String,
        caption: Option<String>,
        /// Percentage of text column width (10..=100, default 100).
        width_pct: u8,
        align: ImageAlign,
    },
    Plate {
        image: PlateImage,
        placement: Placement,
        facing_opening: bool,
    },
    PanoramicSpread {
        image: PlateImage,
        placement: Placement,
        spine: SpreadSpine,
    },
    PairedSpread {
        verso: SpreadSide,
        recto: SpreadSide,
        placement: Placement,
    },
}
```

- Add `Inline::Image(InlineImage)` and `Block::Image(Figure)`.
- Add `pub assets: BTreeMap<String, BookAsset>` to `Book`, keyed by normalized
  project-relative path (`media/...`):
  ```rust
  #[derive(Debug, Clone, PartialEq)]
  pub struct BookAsset {
      pub path: String,
      pub bytes: Vec<u8>,
      pub metrics: crate::media::ImageMetrics,
  }
  ```
- Also collect `pub missing_assets: Vec<String>` (deduplicated, sorted) on
  `Book` whenever a referenced image path is missing or unreadable on disk, so
  exports never panic and Book Layout/Export can warn cleanly.
- **Exhaustive matches:** Every `match` on `Block` and `Inline` across
  `longhand-core`, `longhand-pdf`, `longhand-mcp` and `longhand` must name the
  new variants explicitly (workspace lint `wildcard_enum_match_arm` is enabled).

### Parsing, word counts, collation and MCP

- **Markdown parser (`crates/longhand-core/src/manuscript/parse/`):**
  - Extend `divs.rs` to recognize `::: spread` (with optional `{…}` attributes)
    and inner `::: left` / `::: right` fences.
  - Extend `builder.rs` / `spans.rs` to handle `pulldown_cmark::Event::Start(Tag::Image { … })`
    plus immediately trailing `{…}` attribute blocks. Promote a paragraph whose
    only inline is an image (no surrounding non-whitespace text) to
    `Block::Image(Figure::…)`.
  - Keep `renumber_notes` recursing into `SpreadSide::Text(blocks)` so footnotes
    inside paired spread text still number sequentially across the book.
- **Word counts & language checking:**
  - `crates/longhand-core/src/words.rs` (and `language/tokens.rs` for Harper):
    skip raw image syntax (`![alt](path){…}`) and fence headers (`::: spread …`)
    so filenames, paths and attributes never inflate word counts or trigger
    spelling errors. Text inside `SpreadSide::Text` *is* prose-checked and
    counted normally.
- **Collation (`crates/longhand-core/src/structure.rs`, `collation.rs`):**
  - Add `CollationHint::Plate` (label `"Plate"`). In `CollationPlan`, a document
    with `CollationHint::Plate` opens an unnumbered chapter with
    `print_title = false` so standalone map/illustration documents in the binder
    never print a chapter heading above the artwork in EPUB, PDF or DOCX.
- **MCP (`crates/longhand-mcp`):**
  - Scene reads already return the Markdown buffer, so agents automatically see
    image alt text, captions, paths and layout roles without binary blobs.
  - Add `list_media` (optional or in `project_info` summary) only if needed;
    existing read tools must not fail on format 12 projects or `Block::Image`.
- **Fuzzing (`crates/longhand-fuzz`):**
  - Ensure existing scene HTML and Markdown fuzz targets exercise `<figure>`,
    `<img>` and `::: spread` without panics.
