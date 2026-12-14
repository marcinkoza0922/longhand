# Findings (milestone 0)

## 1. What works

| Need | Finding |
|---|---|
| Soft wrap, proportional font | Works. Wrapping also accounts for bold and italic runs (`sync_font_spans`), so styled text wraps where it's drawn. |
| Inline styling | `TextDecorationCollection` works like Monaco's API. Ranges follow edits, and overlapping decorations merge. Supports color, weight, italic, background, underline (including wavy), strikethrough and `fade_out`. |
| Long scenes | The 8,100-word scene opens and scrolls with no visible delay. Typing latency is **not measured yet** (see [§4](#4-not-verified-yet)). |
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
  paragraph spacing since milestone 7 (see [Milestone 7](milestone-7.md)).
