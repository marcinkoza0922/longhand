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
overview ruler and spacers are **planned** for milestone 4, by vendoring GPUI
Kit and enabling tokens in editor mode, not by splitting the buffer; see
`docs/design.md` §5, "Planned: editor-mode features in the prose editor".

Still open:
- Paragraph spacing: blank lines still show as blank rows in live preview and
  rendered (`Spacer` is editor-only).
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
  as an empty row, which is correct for Markdown. Preview and Rendered
  should show paragraph spacing instead (spacers, or the projection).

## Gotchas

- `#[gpui::test]` expands to a plain `#[test]`. With `use gpui_kit::*` in
  scope, that `test` resolves back to GPUI's macro and recursion explodes.
  Test modules must import explicitly.
- The macro refers to a crate named `gpui`, so the app has a dev-dependency
  `gpui = { package = "gpui-pre", … }`, pinned to the version gpui-kit uses.
- `gpui_kit::open_window` returns a `Task`; `.detach()` it.
