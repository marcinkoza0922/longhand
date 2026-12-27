# Editor, Reading mode and Book layout

This part covers **Phases 3 and 4**: authoring and viewing images in the prose
editor and Reading mode, print-edition controls and spread previews in Book
layout, manual updates and end-to-end verification.

## 1. Prose editor (`crates/longhand/src/editor/`)

### Inserting images

- **Action:** `editor::InsertImage` ("Insert Image…", menu **Insert › Image…**,
  command palette, and an icon button on the scene formatting toolbar in
  `crates/longhand/src/editor/toolbar.rs`).
- **Picker flow:**
  - Offers **Choose file…** (system file picker filtered to supported image
    extensions) or picking an existing image already in `media/` (or promoting
    one from `research/`).
  - External files are copied into `media/` via `media::add_file` on a
    background task, keeping original format and resolution.
  - Inserts at the cursor:
    - If the cursor sits inside a non-empty line of prose, inserts an **inline
      image** `![<stem>](media/<file>)` (with cursor placed after it).
    - If the cursor sits on a blank line (or at a paragraph boundary), inserts
      a **block figure** `![<stem>](media/<file>)` separated by blank lines.
  - Opens the **Image popover** immediately on insertion so the writer can set
    alt text, caption or switch to Plate / Spread without hunting for controls.
- **Drag and drop:** Dropping an image file directly onto an open scene editor
  inserts it into the scene (copying into `media/`) rather than routing to
  `research/`. Dropping on the Research binder section or welcome screen keeps
  its existing `research/` behavior.

### Rendering in the editor

Build directly on the vendored `gpui-base` hooks already used by Longhand
(`vendor/gpui-base/LONGHAND.md`):

1. **Inline images (via `InlineTokens`):**
   - Register inline image spans (`![alt](path){…}` inside text lines) as inline
     tokens in `crates/longhand/src/editor/visibility.rs`.
   - In the editor's `set_token_renderer`, render the token as a GPUI `img(...)`
     (loaded/cached from disk off the UI thread via an `Arc<RenderImage>` /
     GPUI `ImageSource` cache keyed by `(path, mtime)`) sized to
     `height_em * prose_font_size`, vertically aligned to the line baseline.
   - Missing image renders a subtle bordered broken-image pill showing the alt
     text (or filename).
   - Clicking an inline image token opens the Image popover. Backspace/delete,
     selection, copy/paste and Vim/Helix motions treat the token atomically.
2. **Block figures, plates and spreads (via `LineHeight` + frame-synced overlay):**
   - Extend `crates/longhand/src/editor/spacing.rs` (`Spacing::compute`) so any
     line (or `::: spread` fenced block) parsed as a `Block::Image` reserves
     the exact display height needed for its preview card using `LineHeight`
     (capped cleanly, e.g. `140–280 px` for figures/plates and `180–260 px` for
     wide spreads, computed from probed aspect ratio and current prose column
     width).
   - Conceal the raw Markdown source on those lines (same mechanism as scene
     breaks) and draw a frame-synced GPUI overlay card at the line's painted
     coordinates (mirroring `crates/longhand/src/editor/title.rs` and
     `crates/longhand/src/editor/marks/`):
     - **Figure card:** thumbnail at configured `width_pct` and alignment,
       caption below, subtle hover action bar (**Edit**, **Remove**).
     - **Plate card:** framed page-ratio thumbnail with a quiet `Plate` pill
       (or `Facing opening` pill when `facing=opening`).
     - **Panoramic spread card:** full-column panoramic thumbnail with a subtle
       vertical **center fold line** down the middle and a `Spread` pill
       showing placement (`Float` / `Break`).
     - **Paired spread card:** two-column verso | center fold | recto card.
       Image sides show thumbnails; text sides show a formatted excerpt with an
       **Edit text** button that temporarily reveals the raw fenced block lines
       for direct editing (and re-conceals on blur or Escape).
   - Pressing `Enter` when the caret is on a concealed image line opens the
     Image popover; `Backspace` / `dd` deletes the block as a single undo step.

### Image popover (`crates/longhand/src/editor/image_popover.rs`)

Anchored to the clicked/focused image card or inline token, keyboard-navigable
(`Escape` closes, `Enter` saves):

- **Role** (segmented/select): `Inline` · `Figure` · `Plate` · `Panoramic spread` · `Paired spread`
  *(switching between `Inline` and block roles adjusts surrounding newlines
  cleanly in one atomic undo step; switching to `Paired spread` wraps the image
  as the verso side and offers choosing an image or short text for the recto side).*
- **File:** filename display + **Replace…** button + image dimensions readout
  (e.g. `3600 × 2400 px`).
- **Alt text** (single-line input, placeholder `Describe the image for readers`).
- **Caption** (single-line input, placeholder `None`; hidden for `Inline`).
- **Role-specific controls:**
  - *Inline:* **Height** (`0.8em`, `1em`, `1.2em`, `1.5em`, `2em`).
  - *Figure:* **Width** (`Narrow`, `Medium`, `Full`, or custom `%`) and **Align**
    (`Left`, `Center`, `Right`).
  - *Plate:* **Fit** (`Contain`, `Cover`), **Bleed** toggle, **Placement**
    (`Float`, `Break`), **Face chapter opening** toggle (when at chapter start).
  - *Panoramic spread:* **Placement** (`Float to next spread`, `Break here`),
    **Spine** (`Edition default`, `Continuous`, `Gutter-safe`, `Binding overlap`),
    **Fit** (`Contain`, `Cover`), **Bleed** toggle.
  - *Paired spread:* **Placement** (`Float to next spread`, `Break here`), plus
    **Verso** / **Recto** side pickers (Image or Text, with **Swap sides**).
- **Remove** button (removes the image reference from the scene; never deletes
  the file from `media/`).

## 2. Reading mode and Continuous draft

- **Reading mode (`crates/longhand/src/workspace/reading_mode/`):**
  - Render `Inline::Image` inline inside text paragraphs.
  - Render `Block::Image(Figure::Block)` centered/aligned at `width_pct` with
    caption.
  - Render plates and panoramic spreads full-width in continuous scroll, and on
    a dedicated page (or side-by-side spread frame when the Review viewport is
    wide enough for two pages) in paginated mode.
  - Render paired spreads side-by-side when wide, stacked verso-then-recto when
    narrow.
  - Selection/anchor mapping (`manuscript::sample`) skips non-textual image
    blocks cleanly so bookmarks, highlights and comments on surrounding prose
    stay anchored.
- **Continuous draft:** Uses `SceneEditor` instances per scene, so editor cards
  and inline tokens work automatically; verify `SceneEditor::inline_height`
  includes image card row heights without clipping.

## 3. Book layout (`Edition` and preview)

### `Edition` model (`crates/longhand-core/src/project/edition.rs`)

Add backwards-compatible fields (using `#[serde(default)]` so existing version-1
editions load unchanged; bump manifest to format 12 on save when any new field
is non-default):

```rust
#[serde(default)]
pub bleed: f64,                       // 0.0..=0.5 in (default 0.0)
#[serde(default)]
pub spread_spine: SpineMode,          // Continuous (default) | Gutter | Overlap
```

Extend `Matter`:

```rust
pub enum Matter {
    Title,
    Contents,
    Blank,
    Text { title: String, body: String },
    Plate { path: String, alt: String, caption: String, fit: FitMode, bleed: bool },
    Spread { path: String, alt: String, caption: String, spine: SpreadSpine, fit: FitMode, bleed: bool },
}
```

- Validate `bleed` in `(0.0..=0.5)` and validate `Matter::Plate`/`Spread` paths
  through `media::valid_path` (missing files warn in preview rather than
  blocking edition load).
- Update `crates/longhand/src/export/dialog/edition/controls.rs` and `matter.rs`:
  - **Paper tab:** add **Bleed** input (`0` in default, quick note `0.125 in for full-bleed print`) and **Spread spine** selector (`Continuous` · `Gutter-safe` · `Binding overlap`).
  - **Matter tab:** allow adding **Plate** and **Two-page spread** items to
    front and back matter (choosing from `media/` or importing a file).

### Flush spread preview and preflight warnings

In `crates/longhand/src/export/dialog/pages.rs` and `crates/longhand-pdf/src/pages.rs`:

- **Flush facing view:** When displaying a verso+recto pair in facing-page
  preview, join the two SVG pages **with zero horizontal gap** at the spine and
  draw a subtle vertical spine crease gradient across the join so panoramic
  spreads look like a real open book.
- **Toggleable print guides:** Add a **Print guides** toggle in the preview
  toolbar that draws:
  - Dashed trim lines inset by `edition.bleed` (when `bleed > 0`).
  - A faint translucent **spine-safe band** down the center join sized to
    `edition.gutter` (or `0.125 in` minimum) so the writer immediately sees
    whether map labels or faces sit inside the binding hinge.
- **Preflight warnings (`Preview::warnings: Vec<PreflightWarning>`):**
  Compute on the background worker alongside PDF compilation and show as a
  compact collapsible strip above the preview (never blocking draft export,
  always clearly worded):
  1. **Low print DPI:** Effective DPI `< 300` (warn `< 300`, caution `< 150`)
     computed from `asset.metrics` vs. printed inches in the current edition:
     *"`media/harbour-map.png` prints at 174 DPI in Paperback (300 DPI
     recommended for print)."* (Skipped for vector SVGs.)
  2. **Missing image:** *"`media/old-map.png` is missing from `media/`."*
  3. **Paired spread overflow:** *"Right side of paired spread on page 42
     overflows one page. Shorten the text or move it into a scene."*
  4. **Blank recto before spread:** *"Spread on page 18 left page 17 blank.
     Switch placement to Float to next spread to fill the page."*
  5. **Non-facing edition:** *"Two-page spreads print as single pages while
     Facing pages is off."*

## 4. User manual and verification checklist

Update `crates/longhand/manual/` in the same milestone:
- Add a concise section on manuscript images and spreads in the writing/editor
  and export/book-layout manual chapters, using exact control names and
  describing `media/`, SMF placeholders and print DPI/bleed rules.

### Required checks before marking complete

1. **Unit & round-trip tests (`longhand-core`):**
   - Scene HTML ↔ Markdown round-trip for all 5 image forms + special characters
     in alt/caption + malformed attribute stability + HTML rejection of unknown
     attributes/tags.
   - `media::add_file`, collision naming, `research/` promotion, SVG/raster
     probing, WebP/SVG transcoding.
   - Word count and Harper token exclusion of image syntax.
   - `CollationHint::Plate` producing headingless chapters.
2. **Export & pagination tests (`longhand-core`, `longhand-pdf`):**
   - Typst golden tests for inline, figure, plate, facing-opening plate,
     panoramic spread (all 3 spine modes × `bleed` × `contain`/`cover`), and
     paired spreads (image+image, image+text).
   - Two-pass floating verso tests: anchor on odd page, anchor on even page,
     multiple floats in one chapter (verifying `+2` parity preservation),
     chapter ending on even page fallback, paired spread text overflow warning.
   - EPUB 3, Draft DOCX, SMF DOCX (placeholder & embedded), ODT and Markdown
     golden tests + `cargo nextest run --run-ignored only external_checks`
     (validating with `epubcheck`, LibreOffice, `pdfcraft` when installed).
3. **UI & workspace tests (`longhand`):**
   - `InsertImage`, popover role switching, undo/redo atomicity, `SceneEditor`
     inline token and card height calculations, Reading mode rendering,
     `Edition` bleed/spine/matter round-trip and preflight warning generation.
   - Headless screenshots via `cargo xtask shot` inspecting the prose editor
     (inline image + figure + panoramic spread card) and Book layout facing
     spread preview with print guides.
4. **Repository gates:**
   - `cargo nextest run --profile agent`
   - `cargo xtask lint`
   - `cargo lint-rs`
