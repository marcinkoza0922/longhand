# gpui-base (vendored)

- Upstream: [gpui-kit](https://github.com/longbridge/gpui-kit), crate
  `crates/base`, published as `gpui-base` **1.1.0** (updated from
  0.13.0 by 3-way merge preserving Longhand's changes).
- Copied unmodified from crates.io; the workspace uses it through
  `[patch.crates-io]` in the root `Cargo.toml`.
- License: Apache-2.0 (`LICENSE-APACHE`).

## Why

Review uses `InputBaseState::range_location` to find the first visible
fragment of a passage or its direction outside the viewport. The query
shares the shaped geometry of range decorations so a wrapped passage can
be located even when both endpoints are off screen.

Milestone 2's modal keymaps (Helix and Vim) need a block caret in normal
mode, so the writer can see which mode they are in and which character a
command acts on. The text input only draws a bar. Milestone 4 moved the
prose editor to the code-editor mode (`EditorState`) for its overview
ruler and spacers, which needed inline tokens there and a few small hooks
(see `docs/design/editor/README.md#gutter-overview-ruler-and-spacing` and
`docs/spikes/prose-editor/milestone-4.md`).

## Changes

- `ResizablePanel::controlled_size` uses a host-fitted size between drags.
  `handle_offset` moves a divider and its grab band by the same distance
  while the workspace slides a sidebar (`src/resizable/panel.rs` and
  `src/resizable/resize_handle.rs`).

- Added `set_readonly_preserving_history` so switching a Codex entry to
  View mode keeps Notes undo and redo available for the next edit.

Each is marked with a `// longhand:` comment.

1. **Block caret.** `CursorShape { Bar, Block }`, exported from
   `input`, and `InputBaseState::set_cursor_shape` / `cursor_shape`. A block
   caret is as wide as the character after the cursor (half a line height
   at the end of a line) and drawn at 45% opacity so the character stays
   readable. Only the active caret becomes a block, and never during IME
   composition. Files: `src/input/base/cursor.rs`, `src/input/mod.rs`,
   `src/input/base/state.rs`, `src/input/base/element.rs`.
2. **Inline tokens in the code editor.** Upstream refuses tokens when
   `M::CODE_EDITOR` (`check_token_mode`, `install_tokens`) and implements the
   token API (`set_tokens`, `tokens`, `content`, `replace_with_token`, …) only
   for the single-line input and the textarea. Both checks are gone and the
   API is implemented for `EditorMode` too. The token layout path was
   already mode-agnostic (it handles soft wrap and spacers); with folding
   off, nothing else needed changing. File: `src/input/base/inline_tokens.rs`.
3. **A token renderer on the state.** `InputBaseState::set_token_renderer`
   sets the element every token renders as, and wins over the one a styled
   control installs on each render. The styled `Editor` (gpui-component)
   has no `.token()` like `Textarea`, and installs the default chip
   renderer every frame, so this is how a code editor gets its own token
   look without vendoring gpui-component too. File:
   `src/input/base/token_presentation.rs`.
4. **Turning the active-line band off.** `EditorState::active_line(false)`
   (a field on `LayoutMode::CodeEditor`). In a prose editor a line is a
   whole paragraph, so the band would light up the paragraph. Files:
   `src/input/base/mode.rs`, `src/input/base/state.rs`,
   `src/input/base/element.rs`.
5. **Overview ruler hit testing.** The ruler remembers its painted marks,
   each across the whole track with the first byte offset of the
   decorations it shows: `InputBaseState::overview_ruler_marks` and
   `overview_ruler_mark_at(position, slop)`. These hooks supported the
   original clickable ticks. Longhand now groups and draws its own ticks
   in the scrollbar renderer so hovering and clicking share a target.
   Files: `src/input/base/element.rs`
   (`OverviewRulerRows::hits`, `layout_overview_ruler`),
   `src/input/base/state.rs`.
6. **Undo steps a host can follow.** Each undo step has an id:
   `InputBaseState::last_undo_step` gives the newest one's, and
   `InputHistoryEvent { step, undo }` is emitted when a step is undone or
   redone (after the change it replayed). `push_undo_marker` adds a step
   that changes no text, which undo and redo reach in order and replay as
   nothing (no `Change` is emitted for it). Longhand ties annotation
   statuses to them: undoing an applied suggestion opens it again, and
   rejects and resolves are undo steps. Files:
   `src/input/base/undo_manager.rs`, `src/input/base/state.rs`.
7. **Telling replayed edits apart.** `InputEditsEvent::is_replay` is true
   for the edits undo and redo make (a `replaying_step` flag on the state
   while a step is replayed), so a host that reacts to the writer's edits
   can leave those alone: Longhand marks edits made during a revision pass,
   but not undoing them. File: `src/input/base/state.rs`.

8. **Rows of different heights.** A display row was always one line
   height tall: scroll height was rows × line height, and the visible
   range, `display_row_y`, revealing the cursor, the overview ruler and
   scroll-to positions multiplied or divided by it. Now a buffer line's rows
   can be any multiple of the line height (`LineHeight { line, height }`,
   asked from the `SpacerProvider` with the spacers, by a new
   `line_heights` method that defaults to none). The display map projects
   them onto display rows after the spacers (`RowHeights`: sorted runs of
   rows that are not one line height, each with its top, so row → y and
   y → row are binary searches over the runs; rebuilt only when the display
   rows or the heights change) and answers `display_row_top`,
   `display_row_height`, `display_row_at_y` and `buffer_line_height`, all
   in line heights. Each laid-out line (`LineLayout::height`) lays out,
   paints and hit-tests its rows at its own height, so the code that walks
   lines (`row_extents`, mouse hits, `range_to_bounds`, tokens, IME origins)
   follows without change; what used the line height for a row directly now
   uses the row's: scroll height (less `row_height_shortfall`), the visible
   range, `LastLayout::display_row_y`, revealing the cursor (in prepaint and
   `scroll_to_with_padding`), the caret's height, selection and search
   corners, vertical moves, page up/down, gutter decorations and icons,
   fold icons and folded lines, indent guides, the active-line band and the
   overview ruler. The display map's `version()` moves with the heights.
   Spacer rows keep the line height. With no heights, every result is what
   it was. Files: `src/input/editor/display_map/row_heights.rs` (new),
   `display_map.rs`, `mod.rs`, `text_wrapper.rs`,
   `src/input/editor/spacers.rs`, `src/input/editor/indent.rs`,
   `src/input/mod.rs`, `src/input/base/layout.rs`, `element.rs`,
   `state.rs`, `movement.rs`. Longhand uses it for paragraph spacing: the
   blank line between paragraphs is half a row tall in live preview and
   rendered (`docs/spikes/prose-editor/milestone-7.md`).

   Not changed: line numbers on a shorter or taller row are still drawn at
   the line height (Longhand shows none); the touch caret handles, the
   placeholder of a folded line, a fold icon's centering and the IME panel's
   offset below the caret still use the line height; the auto-grow
   textarea, which has no spacer provider, counts whole rows. The crate's own tests were not run
   here (its dev-dependencies build a second GPUI); the test-only
   `LastLayout` literals were given the new field so they still compile.
   Longhand's tests (`crates/longhand/src/editor/tests.rs`) cover it.

9. **What was typed.** `InputTypedEvent { text }` is emitted by a code
   editor after a change made by typing (keys, an IME commit), never by a
   paste, undo or redo, or a programmatic edit: from the mode's
   `on_text_typed` hook, which upstream uses only for completion triggers.
   Longhand's typographic autocorrect acts on it. Files:
   `src/input/editor/mod.rs`, `src/input/base/state.rs`.
10. **Revealing the cursor with its surrounding lines.**
   `InputBaseState::reveal_cursor` scrolls the active cursor into view
   keeping `cursor_surrounding_lines` clear, as a vertical move does; a
   programmatic move (`set_selected_range`, `set_selections`,
   `set_cursor_position`) reveals only minimally. Longhand's typewriter
   scrolling asks for more surrounding lines than fit (clamped to half the
   viewport) and reveals after every selection change. A wrapper around
   `scroll_to_with_padding`; nothing in the row ↔ y mapping changed. File:
   `src/input/base/state.rs`.
11. **Replacing several ranges as one undo step.**
   `InputBaseState::replace_ranges` makes the crate's own
   `replace_text_in_ranges` (multi-cursor edits) available to the host,
   as one atomic undo step. Replace all in Find in Project uses it, so
   every match in the open scene is one step to undo and each edit
   reaches the `InputEditsEvent` (annotations follow exactly, unlike the
   built-in replace-all, which replaces the whole text). File:
   `src/input/base/state.rs`.
12. **Collapsing a panel by dragging.** `ResizablePanel::collapsible(below,
   size)`: a drag that would make the panel narrower than `below` (less than
   its minimum, where the drag used to stop) lays it out at `size` while it
   lasts (`ResizableState::collapsing_panel`), and, if released there, puts
   every panel's size back to what it was before the drag and tells the host
   to hide the panel (`ResizableState::take_collapsed`). Dragging back first
   undoes it. The two places that resized on a drag call a new
   `drag_handle`, which does as before for panels that aren't collapsible.
   Also, dragging a `fixed` panel while another is hidden records its size
   as its preference, not its last preference plus what it moved: a fixed
   panel never stretches over the hidden one's space. Longhand's binder,
   inspector and bottom panel use it (`docs/design/ui/page-and-panels.md`).
   And a `fixed` panel that is hidden in its group's first frame keeps its
   size when it is first shown; it wasn't known to be fixed yet, so it was
   shrunk to its minimum.
   Longhand's tests (`crates/longhand/src/workspace/tests/panels.rs`) cover
   it. Files: `src/resizable/mod.rs`, `src/resizable/panel.rs`.

   Reflow anchoring in `src/input/base/state.rs` and `src/input/base/element.rs`
   uses the visible input bounds for the reading position and toolbar
   displacement. The text bounds already include the scroll offset.
The binder opts into branch transitions in `src/tree.rs` and
`src/tree/branch.rs`. A single disclosure sample drives the chevron,
the clipped children and the following rows. Collapsing replays only
visible drawing commands so removed entries cannot receive input.

13. **The tree's arrow keys skip disabled rows.** Up and Down went onto a
   disabled item, which a click can't select; now they go to the next
   enabled one (`next_enabled`). Longhand's binder has a disabled row as
   the line above Notes (`docs/design/sections/notes.md`), and its test
   `vim_keys_move_in_the_binder` covers it. File: `src/tree.rs`.
14. **Expanding a tree's item from outside.** `TreeState::expand(id)` opens
   a collapsed item without selecting it; `toggle_expand` is private. The
   binder opens a collapsed row that a drag rests on
   (`docs/design/ui/binder.md`). File: `src/tree.rs`.

15. **Adjust a direct edit before recording it.** A scene can set
   `set_interactive_edit` to balance invisible delimiters on a deletion,
   a typed replacement or a paragraph break. The adjusted text and caret
   reach history and annotations together. Other inputs, programmatic
   edits, IME composition and replay keep their normal behavior.
   File `src/input/base/state.rs`.

16. **Keep a passage in view across layout changes.** Longhand calls
   `keep_place_on_reflow` before changing panel sizes or prose spacing.
   The next layout places the visible cursor or a line of text near the
   middle at its former window height even if the toolbar wraps. It does
   this after wrapping and measuring spacers and
   before painting. An explicit scroll takes precedence. Files
   `src/input/base/state.rs` and `src/input/base/element.rs`.

17. **Measure and paint formatted prose.** Longhand supplies disjoint
    `RichRun` ranges with font, size and paragraph settings. Soft wrapping,
    painting, hit testing and caret movement share the shaped fragments,
    including inline tokens, indents and justification. The existing
    line-height provider supplies vertical geometry. Plain inputs keep
    their original layout path.

18. **O(1) inline token validation and in-place building.** Upstream's
    `validate_range` scanned `text.grapheme_indices(true)` from byte 0 for
    both endpoints of every token, making `sync_tokens` O(N * M) on every
    keystroke. Replaced with an O(1) ASCII fast-path plus
    `GraphemeCursor::is_boundary`, and added `InputContent::reserve_tokens`
    and `InputContent::try_push_token` (with an O(1) sorted-append fast path)
    so hosts do not clone `InputContent` per token. File:
    `src/input/base/inline_tokens.rs`.

19. **Laid-out document height without viewport floor.**
    `InputBaseState::document_height_f64` records the wrapped text and spacer
    height before `fit_content_height_f64` floors it to the viewport or adds
    `scroll_beyond_last_line`, and `geometry_changed` notifies when it changes.
    Inline editors (entity-sheet notes, reading view) size themselves to this
    height so they grow and shrink with their text without triggering an
    internal scrollbar. Files: `src/input/base/state.rs`,
    `src/input/base/element.rs`.

20. **Eliminate per-keystroke double-draw and duplicate initial token wrapping.**
    - `geometry_changed` in `prepaint` no longer triggers `cx.notify()` solely
      because `cursor_bounds` moved: caret-anchored popovers already prepaint
      deferred in the same frame and IME coordinates update in `paint`, while
      notifying on every caret move forced a second full window draw after
      every keystroke and cursor movement.
    - `measure_tokens` deduplicates off-screen token measurement by token value
      and skips `state.update` when the cache key, revision, and widths are
      unchanged.
    - On the first wrapped layout with inline tokens, unique token widths and
      `inline_metrics` are seeded before `on_layout_changed(wrap_width)` (and
      `TextWrapper::set_inline_metrics` stores metrics without wrapping while
      `wrap_width` is `None`), avoiding a full second wrap pass on scene open.
    Files: `src/input/base/element.rs`,
    `src/input/editor/display_map/text_wrapper.rs`.

21. **Cache shaped visible lines across frames and index token runs.**
    - Added `LinesLayoutCache` on `InputBaseState` so `TextElement::prepaint`
      reuses `Rc<Vec<LineLayout>>` in O(1) — skipping `highlight_lines`, run
      splitting, and `layout_lines` — when text, decorations, wrapping,
      viewport, rich runs, and token metrics are unchanged (cursor movement,
      cursor blink, hover, focus changes).
    - Replaced the linear `runs_for_range` scan inside `layout_token_lines`
      with `RunIndex::new(runs)` (O(log N) binary search per piece).
    Files: `src/input/base/state.rs`, `src/input/base/element.rs`.

22. **Never clip descenders in single-line inputs.**
    `TextElement` in single-line mode now floors its `line_height` at
    `(ascent + descent).ceil()` from the resolved font (`single_line_height`)
    and uses `prepaint.last_layout.line_height` when painting, so the
    `overflow_x_hidden` frame (which clips both axes in GPUI) never cuts off
    descenders (`g`, `y`, `p`, `q`) or ascenders even if a caller sets a
    larger font size or tight line height. Multi-line editors keep
    `window.line_height()` unchanged. File: `src/input/base/element.rs`.

23. **Smooth vertical easing for cursor-reveal scrolling.**
    `InputBaseState::set_smooth_scroll(Option<Duration>)` enables cubic
    ease-out interpolation inside `scroll_to_with_padding` when reduced motion
    is off, so typewriter scrolling and jump commands glide instead of
    snapping. Starting a smooth scroll holds `from_y` on the initial frame and
    skips `compute_scroll_y`'s instant selection reveal while active so the
    viewport never teleports to `target_y` and snaps back before the first
    animation tick. Manual wheel scrolling, scrollbar dragging, and explicit
    scroll setters cancel any in-flight animation immediately. Files:
    `src/input/base/state.rs`, `src/input/base/element.rs`.

24. **Use glyph positions to guide proportional wrapping.** For a fresh
    layout of an ordinary paragraph up to 4096 bytes, shape the paragraph
    once and estimate each line's last legal word break. Measure that
    break and its successor exactly. If either check fails, use the
    existing search. Resizes still use the measured width ranges.
    Files: `src/input/editor/display_map/text_wrapper.rs` and its
    `wrap_width/tests.rs`.

25. **Run the layout tests against GPUI 0.3.16.** The test shapers use
    `ShapedGlyphs`, and the test windows wait on the foreground executor.
    Files: `src/input/base/tab_stops.rs`, `src/text/inline.rs`,
    `src/input/base/state.rs` and `src/number_input.rs`.

26. **Tree Left/Right move to parent and first child.** When the selected
    folder is already expanded, pressing the key toward the end edge
    (`Right` in LTR, `Left` in RTL) moves to its first enabled child; when
    collapsed or on a leaf, pressing the key toward the start edge moves to
    its parent (skipping disabled rows). File: `src/tree.rs`.

27. **Rounded corners and horizontal padding on `RangeDecoration`.**
    Added `with_corner_radius(Pixels)` / `corner_radius()` and
    `with_padding(Pixels)` / `padding()` on `RangeDecoration` (both default to
    `0`). `layout_range_decorations` uses a closed orthogonal outline builder
    with quadratic-curve corners (collapsing duplicate and collinear vertices
    across wrapped lines) for both `Fill` and `Frame` styles. Range
    decoration fills and frames are not clipped against the empty `gap` margin
    when a code editor has no line numbers, folding, or gutter decorations, so
    left-edge padding and rounded corners are never cut off. Files:
    `src/input/editor/decorations.rs`, `src/input/base/element.rs`.

28. **Rewrap only rows whose typography changed.** Shift rich runs with
    single and batched edits, use the same ranges for painting and layout,
    and merge changed rows before splicing them into the wrap map. Probe
    word breaks first when fitting rich text, falling back to graphemes
    for oversized words. Files in `src/input/` include `rich.rs`,
    `base/{element,state}.rs` and `editor/display_map/`.

29. **Fallback cap height for inline code backgrounds.** Fonts with OS/2 v1
    tables (such as DejaVu Sans Mono) omit `sCapHeight`, so swash reports `0`
    and `code_background` collapses the rounded pill around the baseline.
    When `cap_height` is not positive, fall back to
    `(font_size * 0.7).min(shaped_line.ascent)`. File:
    `src/text/inline_flow.rs`.

30. **Highlight selected text.** The optional `RangeDecorationStyle::Overlay`
    paints a translucent tint after selection and before glyphs. The writer
    can see a new color while the passage stays selected. Files in
    `src/input/` include `editor/decorations.rs` and `base/element.rs`.

31. **Paint backgrounds in formatted prose.** Track background colors on
    shaped text fragments in `layout_token_lines` so the editor paints
    highlights even when a hidden formatting marker or an inline image
    selects this layout path. File: `src/input/base/element.rs`.

32. **Lay out manuscript tables and grids.** A rich paragraph can specify
    equal columns and a rule color. Measure each cell at its column width
    and map source-ordered fragments to visual rows for painting, selection
    and hit testing. The display map and shaped layout share each fragment's
    column and visual line. Count only the tallest cell for scrolling, row
    spacing and rules, including empty cells.
    Files in `src/input/` include `rich.rs`, `base/element.rs` and
    `editor/display_map/text_wrapper.rs`.

## Upstream

Not yet proposed upstream. A cursor-shape option would help any modal
editor built on GPUI Kit; worth an issue once the API has settled here.
The same goes for tokens in the code editor (with a `token()` builder on the
styled `Editor`, which would make change 3 unnecessary), an active-line
switch, clickable overview-ruler marks, undo-step ids, a typed-text event,
a public cursor reveal and collapsible resizable panels.

Rows of different heights (change 8) would suit an upstream pull request:
it is general (any editor can make lines shorter or taller, e.g. for
headings or spacing in a Markdown or notebook editor), self-contained,
additive (a default trait method and new accessors; no existing signature
changed) and a no-op without heights. Before proposing it: run the crate's
own test suite, add unit tests for `RowHeights` beside `spacer_map`'s and
element tests beside the spacer ones, finish the line-height uses listed as
not changed, and settle whether the provider belongs on `SpacerProvider` or
a trait of its own.

- Suggesting uses `divert_edits` to send single-range input, deletion and
  composition intents to the host before changing the source. Batch edits
  and history replay are blocked while diverted. The host owns the separate
  replacement input and temporarily lifts diversion for explicit decisions.

- Reuse shaped lines when navigating soft-wrapped prose in code editor
  mode without a syntax highlighter. Include the display map version in
  the cache key so changes to wrapping and spacers invalidate the lines
  even when the row count stays the same.

- Preserve the distance to the first visible text when wrapping changes.
  A spacer at the top of the viewport can be part of a scene heading.
  Measure from its associated text row using the actual row heights.
