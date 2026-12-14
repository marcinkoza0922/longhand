# Milestone 7: paragraph spacing

**A blank line between paragraphs is now `[prose] paragraph_spacing` rows
tall** (default 0.5) in live preview and rendered, and a full row in
Source. It is still a row of the buffer: the cursor stops on it (Up/Down,
a click on it or past its end), a drag selects onto it, and typing there
turns it into a paragraph, a full row again. Scene breaks keep a whole row
of space on each side: the blank lines beside a `***` stay full rows, and
spacers add one where the Markdown has none, as before.

**The engine** (vendored `gpui-base`, `LONGHAND.md` change 7). Rows had one
height, so every place that turned rows into pixels multiplied by the line
height. Now:

- The app gives **line heights** (`LineHeight { line, height }`, in line
  heights) through the same `SpacerProvider` that gives the spacers, from a
  new `line_heights` method; they are asked for at the same times (rows
  moved, or `refresh_spacers`), since both move every row below them.
- The **display map** projects them onto display rows after the spacers,
  as `RowHeights`: sorted runs of rows that are not one line height, each
  with the top of its first row. Row → y (`display_row_top`) and y → row
  (`display_row_at_y`) are binary searches over the runs, O(log runs), and
  the projection is rebuilt only when the display rows or the heights
  change (an edit, a rewrap, a fold, new spacers), in O(runs). With no
  heights the runs are empty and everything is what it was.
- **Layout is per line**, so each `LineLayout` carries its rows' height,
  and its own methods (size, positions, hits, painting) use it. The code
  that walks the laid-out lines (row extents, mouse hits, `range_to_bounds`,
  token placement) needed no change. What used the line height for a row
  directly now uses the row's: scroll height, the visible range,
  `display_row_y`, revealing the cursor, the caret (as tall as its row
  allows), selection corners, vertical moves and page up/down, gutter
  decorations and icons, the overview ruler, and a few folding and indent
  guide spots Longhand doesn't use.

**Longhand** (`editor/spacing.rs`): `paragraph_heights` picks each run of
blank lines with a paragraph on both sides (a heading counts; a scene break
doesn't); runs at the start and end of the text, and beside a scene break,
stay full rows. `Spacing` answers both spacers and heights; `sync_spacing`
recomputes them on every change and view switch, and on a render where the
setting changed. A run of several blank lines makes each one short.

**Tests** (`editor/tests.rs`): row bounds and the display map's row ↔ y on
short rows, Source keeping full rows; typing on a short row and deleting it
again; Up/Down through short rows with the caret inside each; clicks on,
past the end of, just above and just below a short row; dragging onto and
across short rows; the scroll height (Source minus live preview is exactly
the rows' shortfall); revealing the cursor far down an 80-paragraph scene,
on a short row near the end, and with Page Down/Up (this test fails if the
reveal multiplies rows by the line height); gutter icons beside paragraphs
below short rows; overview ruler ticks standing where their rows are.
`spacing.rs` tests which lines are short.

**In the window** (`cargo xtask shot --view preview|rendered`): paragraph
spacing at half a row, the scene break with full rows around it, gutter
icons beside their rows. The caret and a selection on a short row could
not be checked there: `--keys` did not reach the window in this session
(not even the documented `ctrl-alt-m` example), so those rest on the tests.

**Performance.** The sample project has no long scene, so it was measured
headlessly instead: a 26,800-word scene of 400 paragraphs (three times the
8,100-word target), with 399 short rows. One typed character plus a full
frame: about 1.0–1.4 ms in a release build, in Source and in live preview
alike (11–14 ms in a debug build, where live preview, which also re-hides
markers and recomputes spacing on each change, is the slower); one Down
plus a frame: about 0.45 ms (release), 5 ms (debug), in both. No lag is
visible in the window on the sample scene. The row heights cost a binary
search per row ↔ y query and an O(short lines) rebuild per edit.
