# Spike: can GPUI Kit's editor be Longhand's prose editor?

Milestone 0, 2026-12-13. GPUI Kit 0.13.0 (`gpui-base`/`gpui-component` 0.13.0,
`gpui-pre` 0.3.16).

## Verdict

**Use GPUI Kit's `EditorState` for now; don't write our own editor yet.**

It handles the Source view and a basic Preview today, and it has the hooks
milestones 1–4 need: decorations, spellcheck, edit events and search. The one
real gap is **hiding text**, which a true live preview and the rendered view
both need. Section 3 lists three ways to close it. None of them needs a custom
editor up front.

## What was tested

`crates/longhand/src/editor.rs` sets `EditorState` up for prose:
- soft wrap, no line numbers;
- a proportional serif font at 17 px with 1.6 line height;
- a 720 px centered column;
- Markdown styling from `longhand_core::markdown::spans` through a
  `TextDecorationCollection`.

It was run against a sample project with an 8,100-word scene. The screenshots
were taken on KDE Wayland.

## 1. What works

| Need | Finding |
|---|---|
| Soft wrap, proportional font | Works. Wrapping also accounts for bold and italic runs (`sync_font_spans`), so styled text wraps where it's drawn. |
| Inline styling | `TextDecorationCollection` works like Monaco's API. Ranges follow edits, and overlapping decorations merge. Supports color, weight, italic, background, underline (including wavy), strikethrough and `fade_out`. |
| Long scenes | The 8,100-word scene opens and scrolls with no visible delay. Typing latency is **not measured yet** (see §4). |
| Exact edit events | `InputEditsEvent` reports each edit's range and new text, which is what annotation re-anchoring needs (M4). |
| Spellcheck | There is a `SpellChecker` trait with misspelling, correct and learn hooks. Harper plugs in here (M4). |
| Annotations, revision marks | `RangeDecoration` (backgrounds, underlines), line decorations, gutter icons and overview-ruler marks. |
| Search | Built in (`searchable(true)`). |
| Vertical space | `Spacer` inserts blank rows above or below a line, which the cursor skips. Usable for paragraph spacing or scene-break space in Preview. |
| Programmatic editing | `set_selected_range`, `cursor_position`, `replace_text_in_range`, undo and redo, all with byte offsets into a rope. |
| Headless tests | GPUI's test platform drives the real views: `simulate_input`, `simulate_keystrokes`, and a virtual clock for the autosave delay. See `workspace.rs` tests. |

## 2. Problems found

1. **Bold Noto Sans renders as regular** on this machine. Fedora installs
   dozens of Noto Sans width variants, and GPUI's font matching appears to
   pick the wrong face for weight 700. Noto Serif bold works. **Workaround:**
   the prose font defaults to the first installed family of Noto Serif,
   Source Serif 4, Literata, Libertinus Serif, Liberation Serif and DejaVu
   Serif (`LONGHAND_PROSE_FONT` overrides it). Worth reporting upstream with
   a minimal reproduction.
2. **No font size in decorations.** `HighlightStyle` can't change size, so
   headings inside scenes can only be bold, not bigger. Acceptable for
   prose.
3. The theme's `link` color is close to black in the default light theme, so
   footnote references use `blue` instead. Semantic colors get their own
   palette in M7 anyway.

## 3. The gap: hiding markers (live preview, rendered view)

`EditorState` can't hide a range of text:
- `HighlightStyle` has no "hidden" attribute. `fade_out` only dims, which is
  what the current **Preview** view does.
- Folding works on whole lines.
- Inline tokens, which are atomic ranges drawn by our own element and could
  be drawn with zero width, are **disabled in code-editor mode**
  (`install_tokens`: `supported = !M::CODE_EDITOR`). They are available in
  `TextareaState`.

Options, cheapest first:

| Option | How | Cost / risk |
|---|---|---|
| **A. Textarea + tokens** | Use `TextareaState` for Preview. Make each marker (`*`, `**`, `## `) an inline token rendered as an empty element. The cursor steps over a marker in one keypress, and backspace deletes it whole. | Small to try. Loses the editor-only features (decoration collections, gutter, overview ruler), but Textarea has plain `set_decorations`. Unknown: whether a zero-width token lays out cleanly. |
| **B. Upstream "concealed ranges"** | Propose a decoration that hides text, like Vim's `conceal`, to GPUI Kit. | Cleanest. Depends on the maintainers. |
| **C. Projection buffer** | The rendered view edits a second buffer: prose with the markers removed, styled with decorations. An offset map translates every edit back into the Markdown source. "Italic" in the toolbar inserts or removes markers in the source. | The most work, but uses only APIs we know work, and it is the natural model for the **rendered** view (with toolbar) in any case. |

**Plan:** try A at the start of M1, since it's an afternoon's work. File B
upstream in parallel. Build C for the rendered view regardless.

### Outcome (milestone 1)

**Option A works, for both live preview and the rendered view, so C wasn't
needed.** `crates/longhand/src/editor.rs`:

- All three views use **one `TextareaState`**, not `EditorState`. Switching
  views keeps the text, selection and undo history, which two separate
  states couldn't.
- Hidden markers are inline tokens, refreshed with `set_tokens` after every
  change and, in live preview, whenever the cursor moves to another line
  (there's no selection event, so the editor observes the state). A token
  renders as an empty element. GPUI Kit gives every token at least 1 px; that
  isn't visible in practice.
- Tokens also replace syntax with something better than nothing: `***` draws
  as a centered ⁂, `> ` as a quote bar, `[^1]` as a small `1`.
- The toolbar and shortcuts (italic, bold, scene break, quote) are pure
  functions in `longhand_core::format`, each returning one replacement, so
  each is one undo step in every view.

**What Textarea gives up** compared with `EditorState`: decoration
collections (it has a single `set_decorations` list), line decorations,
gutter icons, the overview ruler, folding and `Spacer`s. Spellcheck
(`SpellChecker`), `InputEditsEvent` and search work in every mode. M4
annotations can use `TextDecoration` backgrounds and underlines. The gutter,
overview ruler and spacers came in milestone 4, by enabling tokens in editor
mode in the vendored copy, not by splitting the buffer; see "Milestone 4"
below.

Still open:
- Paragraph spacing: see "Milestone 4" and "Milestone 7" below.
- Headings can only be bold (no font size in decorations, see §2).
- Typing at a hidden marker's edge: the cursor is either inside or outside the
  emphasis with no visual difference. Arrow keys step over the marker.

### Modal editing (milestone 2)

Helix and Vim modes run on the same `InputState`, with no fork of the editor:

- **Key dispatch.** On Linux, GPUI tries key bindings first, then
  `capture_key_down` listeners, then text input. Modal bindings are written
  as `SceneEditor && mode == normal > Input` so they beat the input's own
  bindings (`Input` is the deeper context). Unbound keys in normal mode are
  swallowed in `capture_key_down` with `stop_propagation`. `set_readonly`
  would also block typing, but it blocks undo and redo too
  (`replay_history` checks `is_editable`).
- **Selection.** The modal anchor and head are characters, with the
  selection covering both. That is projected onto the input's byte range
  (an empty range for a one-character cursor), and read back from it after
  any change, so mouse clicks and undo keep the modal state right.
- **Block caret.** GPUI Kit draws only a bar caret, so `gpui-base` is
  vendored with a `CursorShape::Block` that is as wide as the character
  under it and drawn translucent (`vendor/gpui-base/LONGHAND.md`).
- **Hidden markers.** Motions run on the visible text (`motion::Text`, which
  is the buffer minus the hidden token ranges), so `w` never stops on a
  marker that can't be seen.
- **Tests** use `simulate_keystrokes`. `simulate_input` bypasses key events,
  so it would type even in normal mode.

### Milestone 4: editor mode, gutter, overview ruler, spacing

**The prose editor now runs on `EditorState`** (the code-editor mode). The
time-boxed first attempt was enough, so the fallback (porting the features
to textarea mode) wasn't needed:

- **Tokens in editor mode** took two deleted checks (`check_token_mode`,
  `install_tokens`) and implementing the token API for `EditorMode`. The
  token layout path (`layout_token_lines`, `prepaint_tokens`) was already
  mode-agnostic: it handles soft wrap and spacers. With folding off, every
  existing test passed on the new state type unchanged, except those that
  read `state.decorations()` (editor mode keeps decoration *collections*;
  `restyle` fills one, and tests read `SceneEditor::decorations`).
- **The styled `Editor`** (gpui-component) has no `.token()` and installs the
  default chip renderer on every render. Rather than vendor gpui-component
  as well, the vendored `gpui-base` gained `set_token_renderer` on the
  state, which wins over the control's.
- **Prose set-up:** `line_number(false)`, `folding(false)`,
  `indent_guides(false)`, `auto_close(false)`, `smart_indent(false)`,
  `soft_wrap(true)`, `searchable(true)`, and a vendored `active_line(false)`
  (the band would light up the whole paragraph). The serif font and line
  height refine over the editor's monospace defaults.
- **Prose keys** (`editor/prose_keys.rs`). Two code-editor behaviours came
  with the move and were wrong for prose: Home/End went to the start and
  end of the *visual* row first (`start_of_line_at` / `end_of_line_at`
  check `soft_wrap && is_code_editor()`; the textarea went straight to the
  logical line's), and Enter copied the line's leading whitespace
  (`enter` adds `indent_of_next_line` whenever `is_code_editor()`, whatever
  `smart_indent` says). Tab indented, as it did in the textarea too, and
  four spaces or a tab at a line's start make a Markdown code block. No
  `EditorState` option turns these off, so the Standard keymap binds the
  keys in `SceneEditor > Input` to Longhand's own `prose::` actions: Home,
  End, Shift+Home and Shift+End go to the paragraph's start and end in one
  press (at every cursor); Enter and Shift+Enter type a plain `\n` through
  the input handler, like any character, so it coalesces in the undo
  history; Tab, Shift+Tab, Ctrl+] and Ctrl+[ do nothing. The handlers act
  only when the editor's own text has focus and otherwise propagate, so
  GPUI falls through to the next binding: the search panel's fields (which
  are inputs inside `SceneEditor` too) keep their keys. The modal line
  motions (`0`, `^`, `$`, `gh`, `gs`, `gl`, `I`, `A`) were never affected:
  they run on logical lines in `longhand_core::motion`; Home, End, Enter and
  Tab in insert mode (and Home/End in normal mode) reach the `prose::`
  actions. The other code-editor niceties are already off: auto-closing
  pairs, typing over a closer and deleting a pair with Backspace
  (`auto_close(false)`), extra indentation after an opener and splitting
  `{|}` on Enter (`smart_indent(false)`). There is no smart Backspace over
  indentation and no dedent on typing in GPUI Kit. Still open: Shift+Home
  in a paragraph taller than the window scrolls to the selection's anchor
  rather than its head (`set_selections` reveals the anchor), and macOS's
  own line keys (Cmd+Left/Right, Ctrl+A/E) still go by visual row, as
  native macOS text fields do.
- **Gutter.** The editor's own gutter icons (line decorations) are per
  buffer line, which is a whole paragraph, and only show with line numbers.
  So the gutter is Longhand's element (`editor/marks.rs`, `MarkGutter`): it
  prepaints after the editor in the same frame and places each icon from
  `range_to_bounds` of the mark's start, so icons follow wrapping and
  scrolling without lag. Icons outside GPUI Kit's default set need adding
  to the app's asset source (`crates/longhand/src/assets.rs`), or they draw
  blank.
- **Overview ruler.** The editor's own collection, on the scrollbar track.
  Its marks aren't clickable upstream; the vendored copy remembers where it
  painted them (`overview_ruler_marks`, `overview_ruler_mark_at`), and the
  editor catches a left click on one in a capture-phase mouse-down
  listener, before the scrollbar, and moves the cursor there.
- **Spacers** are whole rows. The engine's rows are all one height: scroll
  height is rows × line height, the visible range and `display_row_y` divide
  and multiply by it, and so do reveal-cursor scrolling and the overview
  ruler. A spacer can add rows the cursor never stands on, but a blank line
  can't be drawn shorter than a row without rows of different heights
  throughout the engine (laying them out is already per row,
  `LastLayout::row_extents`; it's the row ↔ y mapping that is uniform). So
  blank lines between paragraphs stay full rows, which keeps them reachable
  and editable, and spacers are used only to give a scene break a row of
  space where the Markdown has no blank line beside it. Real paragraph
  spacing would need that engine change (a per-row height in the display
  map and a prefix sum for row ↔ y): a candidate for later, or upstream.
  Done in milestone 7; see below.
- **Tests** (`editor/tests.rs`): marks and their gutter icons (also beside
  hidden markers), collapsing, clicks on an icon and on a ruler tick
  (`simulate_click`), tokens and one-step formatting in editor mode, and
  the cursor moving through spaced lines and typing on a blank line.
  `editor/prose_keys/tests.rs`: Home/End on a wrapped paragraph and with
  several cursors, Enter after an indented line, a block quote and inside
  a wrapped indented paragraph, Tab and the indent keys, and the search
  panel keeping its keys; `modal/tests.rs`: the Vim and Helix line motions
  and insert-mode keys on a wrapped paragraph.

### Milestone 7: paragraph spacing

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

## 4. Not verified yet

- **Typing latency on long scenes.** No input injection tool is available on
  KDE Wayland (no `ydotool` or `xdotool`), so the real window couldn't be
  typed into automatically. The headless tests cover behavior, not speed.
  **To check by hand:** open the 8,100-word sample scene and type at the end.
- **Modal editing (M2).** `readonly(true)` blocks edits but keeps cursor and
  selection, and the selection APIs are public. So normal and select modes
  can live outside the editor, as key bindings in a context such as
  `SceneEditor && helix_normal` that call those APIs. Still to check: that
  our context's bindings take precedence over the editor's own `Input`
  bindings, and that read-only also suppresses IME and text input.
- **Paragraph display.** In Source, the blank line between paragraphs shows
  as an empty row, which is correct for Markdown. Preview and Rendered show
  paragraph spacing since milestone 7 (see "Milestone 7").

## Gotchas

- `#[gpui::test]` expands to a plain `#[test]`. With `use gpui_kit::*` in
  scope, that `test` resolves back to GPUI's macro and recursion explodes.
  Test modules must import explicitly.
- The macro refers to a crate named `gpui`, so the app has a dev-dependency
  `gpui = { package = "gpui-pre", … }`, pinned to the version gpui-kit uses.
- `gpui_kit::open_window` returns a `Task`; `.detach()` it.
