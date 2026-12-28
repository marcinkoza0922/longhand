# Editor

- [Automatic entity links](entity-links.md): matching entity names in the prose, hover cards, overrides.
- [Language tools](language-tools.md): spelling and grammar with Harper, and the project dictionary.
- [Writing aids](writing-aids.md): word counts, goals, sessions and Progress, focus mode, typewriter scrolling, autocorrect.
- [Splitting and merging scenes](split-and-merge.md): two scenes of one and one of two, with their annotations and what refers to them (milestone 21, done).
- [Find and replace](find-replace.md) covers searching and replacing across the novel and reviewing mentions after a Codex rename.

## The formatted page

A scene opens from [HTML](../file-formats/scenes.md) into one formatted
editor. The reversible Markdown representation stays internal. Keep markers
hidden during editing and count visible characters in motions. Old UI state
and `[editor] view` settings no longer change the page.

Scenes and Continuous draft have two rows above the page. The
[formatting toolbar](../improvements/draft-formatting.md) changes the
manuscript. The editorial toolbar groups Comment, TODO, Provisional and
Highlighter with its color swatch. Comment needs a selection. TODO and
Provisional mark the selection or insert text at the caret. Use the gutter
icons with labels. As the pane narrows, group alignment under its current
icon, quote and inserts under **+**, and draft marks under **Mark**.
Keep the active highlighter visible.
The [navigation controls](../improvements/document-navigation.md) scroll
the viewport independently of the caret. Paging uses the actual wrapped
rows, including paragraphs outside inline editors in Continuous draft.
The end excludes the space reserved for typewriter scrolling. Typing
reveals the editing position again.

**View › Toolbars** toggles each row independently for both panes. Both
start visible and their settings persist per project.

Codex entries and Markdown notes have the shorter emphasis,
quote and break toolbar. Plain text notes keep punctuation visible and have
no toolbar. Focus mode temporarily hides all toolbars.

In a scene Enter inserts a paragraph boundary and Shift+Enter inserts an
explicit line break. In notes and Codex sheets Enter inserts a single
newline. The same keys work in insert mode with Vim and Helix.

### Editing across formatting

Replacing or cutting a selection balances the bold and
italic delimiters of the surviving words. Copy and Cut put the selected
text on the clipboard without hidden formatting markers, including the
backslash before a hard break. Clipboard metadata keeps the balanced
fragment for pasting back into a scene. Enter closes and reopens
emphasis across a paragraph. The adjustments belong to the edit's own
undo step. The interactive edit hook in `vendor/gpui-base` runs before
history and annotations see the edit.

Pasting at a single cursor in a formatted scene uses clipboard HTML
when its words agree with the plain text. The Office inline renderer
handles bold, italics, escaped punctuation and line breaks. A plain text
paste separates consecutive lines into paragraphs and keeps explicit
hard breaks. Notes, Codex entries and multiple cursors keep their
usual text behavior. A delayed clipboard response requires the same text,
focus, selection and mode.

### Going back to a document

Going to another document and back finds the editor as it was left: undo
history, selection and scroll (milestone 18). It is for scenes, entity
sheets and notes; the story views keep their own place.

- **20 editors are kept**, the ones left longest ago going first. A novel's
  scenes are small, so the number only bounds what a long session holds.
- **Changes made meanwhile** (Replace all, a restored version, an agent, an
  edit on disk) don't need to know about kept editors. A document is saved
  before another replaces it, so a kept editor holds what the project did;
  one whose text or fields differ when it is shown again is dropped, and the
  document opens anew at the cursor it was left at. So **a change from
  outside clears the undo history**: undoing into a text that was replaced
  would bring back what an agent or another program changed, unseen.
- Links, annotations and spelling are brought up to date when it is shown.
- **After a restart** only the cursor is there, one for each document, in
  the UI state. The view scrolls to it.
- Renaming, moving or changing the ID of a document takes its editor along.

### Gutter, overview ruler and spacing

Milestone 1 built all three views on GPUI Kit's `TextareaState`, then the
only mode with inline tokens (used to hide markers). Milestone 4 moved the
prose editor to the code-editor mode (`EditorState`), for its overview
ruler and spacers: `gpui-base` is vendored (see `AGENTS.md`) with inline
tokens allowed in that mode, plus a few small hooks
(`vendor/gpui-base/LONGHAND.md`). The editor is set up for prose (soft wrap,
serif font, no line numbers, folding, indent guides, auto-closing or
active-line band) and still keeps one buffer, selection and undo history.

The editor takes **marks** in layers (annotations, diagnostics), each set
whole by its owner: a mark is a range and a kind (comment, suggestion,
closed annotation, spelling, grammar).

- **Gutter**: a narrow column left of the text, outside the measure, so
  the prose doesn't move when marks come and go. An icon sits beside the
  *visual* row where a mark starts; the kind shows by icon and color.
  Marks starting on one row share one icon, of the most important kind
  (open comment, suggestion, grammar, spelling, closed), with a count badge
  and a tooltip listing them. It is Longhand's own element, laid out from
  the editor's text positions in the same frame: the editor's own gutter
  icons are per buffer line, which here is a whole paragraph.
- **Overview ruler**. In an editor with visible marks, a faint
  line stays on the scrollbar track even when the thumb fades. Short ticks
  extend left for annotations, revisions and findings and right for spelling
  and grammar. The scrollbar renderer maps the start of each passage to
  its wrapped row in the whole document, using the thumb's content height.
  Marks whose pointer targets overlap share a tick and a count by kind.
  An inline editor in Read or a Codex entry maps just its own text.
- Hovering a tick highlights the previewed passage. Its tooltip shows
  the icon, kind, excerpt and detail of the highest priority mark, with
  ties broken in text order and counts for a group. Clicking jumps to
  that passage. When only one mark of the icon's kind starts on the row,
  hovering the icon shows its usual card and highlights its passage and tick.
  When several of that kind start there, hovering highlights the row's marks
  and lists them in text order. Clicking goes to the start of the first highlighted
  passage in text order. Both jumps
  focus the editor. Hovering leaves the cursor and scroll position alone.
- **Spacing**: a scene break always has a
  row of space above and below it: the blank lines beside it stay full
  rows, and spacers add the row where the Markdown has no blank line.
  Blank lines between paragraphs are shorter (below).
- **Paragraph spacing** (milestone 7): a
  blank line between paragraphs uses the [layout's](../improvements/layouts.md)
  paragraph spacing or `[prose] paragraph_spacing` (default 0.5 rows).
  It stays
  a real row of the buffer that the cursor can stand on and type in. The
  vendored engine gets rows of different heights: a height per display row
  (the line height unless the editor's spacing hook says otherwise) and a
  prefix sum for row ↔ y, used by scrolling, the visible range, revealing
  the cursor, mouse hits and the overview ruler. Scene-break spacers stay
  whole rows. *Done:* the heights come from the editor's spacer provider
  (`LineHeight`), per buffer line; a run of blank lines with a paragraph
  (or heading) on both sides is short, every line of it, while blank lines
  at the start or end of the scene and beside a scene break stay full
  rows. The caret on a short row is as short as the row. The setting is
  read on each change and when it differs at render, and kept from 0.1 to
  3 rows. See `docs/spikes/prose-editor/milestone-7.md`.

## Scene heading

The scene's immediate section appears in small type
above its title. Unplaced scenes have just the title. A separate input
edits the same metadata as the inspector. Enter returns to the prose.
The placeholder for “Untitled scene” is **Title** and an empty body
shows **Start writing…**. Neither
the heading nor the placeholders enter the buffer, word counts or exports.

Clearing the title here, in the inspector, in the outline or with Rename
returns the scene to “Untitled scene” on disk. The field is empty again.
The binder, Go to scene, Go to anything, Go to recent, the corkboard and
the outline show up to six opening words (60 characters), falling back to
“Untitled scene” until there is text. The binder label follows saves.
The excerpt stays out of the title field and the scene ID never changes.

The spacer provider reserves whole rows above line zero, allowing for the
current size, zoom and line height. The input follows the first row's
position in the frame being drawn, like the gutter. It sits outside the
prose key context so Helix and Vim keys type normally there. Focus mode
omits both heading and spacer. The toolbar uses icons with
each command's name and shortcut in the tooltip.

## Clean page

**View › Marks › Entry Links** also controls web underlines in editable
Notes and Research bodies. Analyze the current text in the background,
discard stale results and keep only the latest pending edit. Preserve
selection, undo, formatting, spelling and Codex matching.

**View › Marks › Hide All Marks** (`Ctrl+Alt+H`) temporarily hides entry links,
comments, suggestions, findings, revision marks and spelling and grammar.
This covers the text decorations, hover targets, empty revision carets,
gutter icons and ruler ticks. The status bar says **Marks hidden**. A click
or the same key restores the previous choices. Markdown styling, the
underlying ranges, checking and marking new revisions continue.

Each kind has a separate switch in the same menu. Checking a kind on a
clean page leaves Clean page and shows that kind. Both panes use the
current [layout's](../improvements/layouts.md) choices, kept in UI state, including the existing
`hide_findings` and `hide_revision_marks` keys.
