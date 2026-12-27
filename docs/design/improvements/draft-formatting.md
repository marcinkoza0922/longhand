# Draft formatting (milestone 33, done)

[Unified review](unified-review/README.md) supersedes the feedback workflow, vocabulary and tool names in this historical description.

Mara reads a letter printed in blue ink. Later chapters quote the same
letter. The writer should be able to change the typeface once for every
extract, italicize one word and highlight a sentence to check tomorrow.
The extracts should still look like letters when a beta reader opens the
draft. The private highlight should stay home.

## Implementation

The [scene format](../file-formats/scenes.md#draft-formatting) keeps
character runs and paragraph properties in the same Markdown buffer as
emphasis. A text projection skips just these markers and maps matches
back to source offsets. Formatting edits replace the markers in one undo
step. This lets annotations follow the words. Creating a style moves
matching direct properties into its definition. Undoing its application
leaves the new style available to the rest of the project.

The editor measures and paints the same runs. Wrapped rows of a source
line share the height required by its largest type. The paragraph gap
includes the space requested on either side. The theme color switch,
recent fonts and recent colors are personal UI state. The
[export copy](../import-export/export.md#draft-formatting) resolves the
style definitions before handing the book to a writer.

## Format while writing

Show the active style, font, size, emphasis and alignment on a toolbar
above each scene. Apply buttons and dropdown choices immediately to the
selection in that pane, then return the keyboard to the prose. Wrap whole
groups in narrow panes. Use focused dialogs for custom values, paragraph
measurements and creating or editing a style. Keep the Format menu and
command palette available with the toolbar hidden in Focus mode.

| Applies to | Controls |
|---|---|
| Characters | Font family, size in points, bold, italic, underline, strikethrough, small caps, text color and text background |
| Paragraphs | Left, center, right or justified alignment, left and right indents, first-line or hanging indent, line spacing and space above and below |
| Repeated passages | Named character and paragraph styles, with a preview and an option to create a style from the current formatting |

Apply character formatting to the selection or the next words typed at
the caret. Show the current choice and indicate mixed values across a
selection. Paragraph changes affect the touched paragraphs, including
the one containing a lone caret. **Clear formatting** removes direct
overrides. **Body** returns a paragraph to its base style. Keep links,
footnotes, comments and revision marks intact. Each action undoes in one
step. [Comment and Suggestion](binder-and-menus.md#commands-that-need-a-selection)
still require a selection.

Give writers a short list of recent fonts and colors, searchable font
names, color swatches with readable labels, custom colors and **Automatic**
for the theme’s text color. On the formatting toolbar, show an **A** above
a bar in the current text color. Dash the bar for mixed colors.
The [project palette](custom-colors/README.md) supplies names and choices
for draft formatting and private highlights. Runs and styles store RGB
values independently of palette edits. Keep eight recent colors locally.
Show missing fonts and the fallback actually
used. Preserve the requested face on disk. Never silently copy installed
font files into projects or exports.

## What belongs to the draft

- The writer’s [screen preferences](../ui/themes.md) and zoom still
  control the ordinary writing page. Choosing a more comfortable reading
  size leaves every manuscript file alone.
- Project styles have stable IDs and readable names such as *Letter*,
  *Text message* or *Ship’s log*. Resolve the paragraph style, then the
  character style, then direct overrides. An edited style updates all its
  uses. Preview the count before changing or replacing an in-use style.
  A project may set Body once for the whole draft.
- Keep [private highlights](../file-formats/annotations.md#highlights) in annotations.
  The existing `highlight` style property is **Text background** and keeps
  its opt-in export behavior. In dark and high-contrast themes give the writer
  a way to use theme colors on screen without changing the saved colors.
  A screen preview must identify any substitutions. Keep story links,
  findings and editor marks distinguishable from author formatting.
- [Templates](chapter-and-scene-templates.md) can draw on named styles.
  [Publishing](book-layout.md) handles page size, margins, page breaks,
  running heads and pagination. The draft stays a continuous page.

## Preserve the text

1. Extend the [scene format](../file-formats/scenes.md) and the common
   editor buffer together. Store style definitions in the project and
   references and allowed overrides on HTML paragraphs and spans. Use
   reversible Markdown spans and blocks internally. The editor and Continuous draft
   show the result. Keep a single copy of the words. Preserve
   plain scenes unchanged and check format compatibility before the first
   write that an older reader would reject.
2. Measure runs with their actual fonts and sizes. Test wrapping, line
   heights, mouse selection, vertical movement, scrolling and the caret
   on mixed-size lines. Keep formatting syntax out of word counts,
   spelling and entity matching. Verify annotation anchors, search
   replacements and agent passage references across style changes.
3. Extend formatted paste, add **Paste as plain text**, and carry styles
   through undo, cuts, split, merge and reopen. Import only supported
   formatting from clipboard HTML and Office files. Report unsupported
   styles in the manuscript import preview.
4. Extend the shared [export model](../import-export/export.md). Allow
   styling in DOCX, ODT, EPUB and book PDF where supported. Keep a
   readable Markdown representation. Standard Manuscript Format keeps
   its conventional typography and emphasis. Show what each format
   changes or drops before writing. An export never alters the source.

**Check** the letter example across Standard, Vim and Helix. Paste from
Writer, split a styled paragraph, delete across a color boundary, undo,
change *Letter* once and reopen on a machine missing its font. Compare
the words, emphasis, styles and private highlights in each output.
Extend the [reliability checks](reliability.md) and fuzz styled scene
round trips, including nested spans, Unicode and malformed markup.
