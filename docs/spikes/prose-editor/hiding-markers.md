# 3. The gap: hiding markers (live preview, rendered view)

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

## Outcome (milestone 1)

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
mode in the vendored copy, not by splitting the buffer; see [Milestone 4](milestone-4.md).

Still open:
- Paragraph spacing: see [Milestone 4](milestone-4.md) and [Milestone 7](milestone-7.md).
- Headings can only be bold (no font size in decorations, see [§2](findings.md#2-problems-found)).
- Typing at a hidden marker's edge: the cursor is either inside or outside the
  emphasis with no visual difference. Arrow keys step over the marker.

## Modal editing (milestone 2)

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
