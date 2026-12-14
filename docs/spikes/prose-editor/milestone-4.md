# Milestone 4: editor mode, gutter, overview ruler, spacing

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
  Done in milestone 7; see [Milestone 7](milestone-7.md).
- **Tests** (`editor/tests.rs`): marks and their gutter icons (also beside
  hidden markers), collapsing, clicks on an icon and on a ruler tick
  (`simulate_click`), tokens and one-step formatting in editor mode, and
  the cursor moving through spaced lines and typing on a blank line.
  `editor/prose_keys/tests.rs`: Home/End on a wrapped paragraph and with
  several cursors, Enter after an indented line, a block quote and inside
  a wrapped indented paragraph, Tab and the indent keys, and the search
  panel keeping its keys; `modal/tests.rs`: the Vim and Helix line motions
  and insert-mode keys on a wrapped paragraph.
