# Writing

Write on the formatted page of a manuscript **document**. Each document is an HTML file. Arrange documents and folders in the [binder](structure.md) or plan on the [corkboard](planning.md).

## Manuscript documents
<!-- keywords: metadata, properties, document -->

Choose **Go to manuscript item…** ({picker::Scenes}) or select an item in the [binder](structure.md#the-binder). To start a file, choose **New document…**. Use **New scene…** ({workspace::NewScene}) to create a document with the **Scene** collation hint. To divide a document, put the cursor where the second file should begin and choose [**Split file at cursor**](planning.md#splitting-and-merging-scenes) from the **Edit** menu.

The folder and document title scroll with the page. Click the title to edit
it and press Enter to return to the prose. The title is optional. If you leave
it blank or clear it, the binder, the manuscript picker, corkboard and outline show
up to six opening words after a save. The heading stays out of the
prose, word count and exports.

You can also edit the title and other details in the [inspector](structure.md#the-inspector).

| Detail | What it is |
|---|---|
| Title | Shown in the binder and the pickers. Renaming a scene doesn't change its ID. |
| Status | Idea, Outline, Draft (the default), Revised or Final. |
| POV | The point-of-view character, an entry in the [Codex](codex.md). |
| Synopsis | A line or two on what happens. |
| Location | The scene’s location in the Codex. |
| Author | The author for this scene. Leave blank to inherit the byline. |
| Time | When the scene happens in the story. See [Times](story.md#times). |
| Threads | The plotlines it belongs to. |

Longhand keeps the details and the prose together in `manuscript/scenes/<id>.html`.
The inspector edits the details in a YAML template in the file’s header.
The body holds the prose. For example, a paragraph with one italic word looks like this in the file.

```html
<p>The ship came in on the evening tide, and <em>nobody</em> was waiting.</p>
```

Longhand understands a small set of HTML elements. When editing a file
outside the app, keep tags balanced and write `&amp;` for an ampersand.
Open the file in a browser to see the prose and formatting. Longhand
generates the shared stylesheet in `manuscript/longhand.css`. If a scene
contains unsupported elements, attributes or CSS, repair the file and
reload it. Longhand keeps the external edit on disk.

### Tables and grids
<!-- keywords: cells, columns, rows, table, grid -->

Open **Insert** (the **+** on the formatting toolbar). Choose **Insert table…** for
tabular data or **Insert grid…** for independent cells. Choose 1–32 rows
and 1–6 columns. The block goes after the current paragraph.

Use Tab and Shift+Tab to move between cells. Each cell holds one
line of text. Reading and export follow the cells from left to right,
one row at a time.

### Going back to a scene
<!-- keywords: undo history, cursor position, switch scenes, return -->

Go to another scene and come back, and everything is as you left it: the cursor, the scroll position and the undo history, so `Undo` still takes back what you wrote before you left. This works for the last 20 scenes, Codex entries and notes you had open. If the text changed in the meantime, through **Replace all**, an agent or another program, the cursor is kept but the undo history starts anew. After you restart Longhand, the cursor is where you left it in each one.

### Document navigation

Use the six buttons at the lower right of the desk. In a narrow pane or on
a Codex entry, look in the pane header. If space is tight, open **Document navigation**.

- **Go to top** and **Go to bottom** show the first or last content.
  **Page up** and **Page down** keep two lines in view when there’s room.
  Your selection stays in place. Typing brings it back into view, even
  with **Typewriter Scrolling** on. **Go to bottom** stops at the end
  of the text, before the extra space for typewriter scrolling.
- **Previous document** and **Next document** open the neighbouring scene
  at its beginning, across chapters and parts in the same manuscript.
  Hover to see where you’ll go. The binder and the **Previous document**
  and **Next document** commands resume where you left off. Once you’ve
  opened a scene at the beginning, Longhand remembers your new position.

Use **View › Navigation Controls** to show or hide the buttons in both
panes. Longhand remembers your choice for this project. Focus mode hides
them temporarily.

## The writing page
<!-- keywords: wysiwyg, toolbar, rich text, formatting -->

Write directly on the formatted page. Longhand saves scenes as HTML and
keeps the formatting marks hidden while you edit. Scenes and Draft have two toolbars. Use the [formatting toolbar](#draft-formatting)
to style the manuscript and the [editorial toolbar](annotations.md#highlights)
to comment, flag unfinished text or highlight a passage. Hover over a button
for its command and shortcut.

Press `Ctrl+Alt+1` to toggle the formatting toolbar or `Ctrl+Alt+2` to
toggle the editorial toolbar. Choose **View › Toolbars › Formatting Toolbar** or **Editorial Toolbar** to
show or hide each row. In the command palette, use **Toggle formatting
toolbar** or **Toggle editorial toolbar**. Longhand remembers your choices
for this project.
In narrow panes, open the alignment menu to change alignment and **+** for
a block quote, image, table, grid or scene break.
[Focus mode](appearance.md#focus-mode) temporarily hides both.

Codex entries and Markdown notes have a shorter toolbar for emphasis,
quotes and scene breaks. Plain text notes keep all punctuation visible.

## Hide all marks
<!-- keywords: marks hidden, hide annotations, underlines, gutter, ruler -->

Press {workspace::ToggleCleanPage} or choose **View › Marks › Hide All Marks**
to hide or show entry links, comments, suggestions, issues
and spelling and grammar marks in both panes. New projects start with Clean
page on so you can write without distraction. The icons beside the text and
the ticks on the scrollbar disappear while it is on; marks still follow your
edits.

**View › Marks** also has a switch for each kind. Choosing a kind on a clean
page shows it and leaves Hide all marks.

## Markdown in scenes
<!-- keywords: markup, syntax, rich text, underline, emphasis -->

Press **Enter** to start a new paragraph or **Shift+Enter** to start a new line in the same paragraph. These keys also work in Vim and Helix insert mode.

You can type these Markdown shortcuts.

| You write | You get |
|---|---|
| A blank line between paragraphs | A new paragraph |
| `*word*` or `_word_` | *Italic* |
| `**word**` | **Bold** |
| `***` (or `---`, `* * *`) on a line by itself | A scene break, shown as a centered ornament |
| `> ` at the start of lines | A block quote, for epigraphs and letters |
| `## Heading` (or `###` and lower) | A heading inside a scene |
| `text[^1]` and, below, `[^1]: The note.` | A footnote |

Keep `#` headings for chapter titles.

For export, use Pandoc conventions for centered blocks (`::: centered` … `:::`) and small caps (`[The End]{.smallcaps}`). The page shows the words inside a small caps span and keeps the brackets and formatting instructions in the source.

Quotes and dashes are stored as the real characters (“ ” ’ —), which [autocorrect](#typographic-autocorrect) types for you.

### Formatting commands
<!-- keywords: shortcuts, emphasis, strong, toolbar -->

| Command | Key | What it does |
|---|---|---|
| **Italic** | {scene_editor::ToggleItalic} | Turns italics on or off for the selection or the text you type next. |
| **Bold** | {scene_editor::ToggleBold} | Turns bold on or off for the selection or the text you type next. |
| **Block quote** | {scene_editor::ToggleQuote} | Indents every line of the touched paragraphs, including wrapped lines. Toggle again to remove the quote. |
| **Insert scene break** | {scene_editor::InsertSceneBreak} | Inserts a centered ornament between paragraphs. |
| **Make scene break visible** | {scene_editor::ToggleVisibleBreak} | Put the caret on a scene break and toggle a visible separator. A blank edition separator becomes an asterisk. |

Each edit is one step to undo. In Vim and Helix, formatting a passage selected
with a motion includes the character under the block cursor.

## Draft formatting
<!-- keywords: styles, font family, color, highlight, paragraph, indents, line spacing -->

Select a passage and choose a style, font or point size from the toolbar.
The buttons beside them toggle bold, italic, underline, strikethrough and
small caps. With no selection, choose any combination of character settings
before you type. The toolbar shows your choices and the page stays unchanged
until you type. Paragraph settings such as alignment take effect immediately
and keep your character choices.

- The first dropdown shows the current style (marked with a ¶ icon).
  Longhand includes default paragraph styles (**Body**, **Heading**,
  **Subheading**, **Block quote**, **Epigraph**, **Centered**) and
  character styles (**Thought**, **Small caps**). **Body** returns the
  paragraphs to the default style. **Clear formatting** removes direct
  overrides. A mixed selection shows **Mixed** or a bar under the button.
- Choose **Find font…** to search by name. The sample identifies a missing
  font and its replacement. The draft keeps the requested name. Type a
  point size (6 to 144) directly into the font size box and press Enter,
  or use the arrow beside it to pick a preset or choose **Custom size…**.
- Open **Text color** (the **A** above a color bar) to pick a color, enter
  a custom color such as `#244989` or choose **Automatic**. Hover over a
  swatch to see its name and hex value. A checkmark shows the selected
  swatch or **Automatic**. The swatch and
  hex value beside **Automatic** show the default for your
  [page appearance](appearance.md#page-appearance). A dashed bar means
  the selection contains several colors. For a background that belongs
  to the text, choose **Format › Characters › Text Background…**.

  **Longhand colors** adapt to the page. For example, Ink becomes
  lighter on a dark page. Browsers and exports use the shades for white paper.
  Older versions may not recognize these adaptive colors. When sharing
  a project with someone using an older version, choose a custom shade.
  **Project colors** and colors you enter by hand keep their exact
  shades on every page. Check how they look against the page you use.

  For a custom shade, choose **Text Color…** or **Text Background…**
  under **Format › Characters**. Drag the strip to choose a hue, then
  drag across the square for saturation and up for brightness. You can
  also paste six digits into **Hex**. Check the sample and choose **Apply**.
  A low contrast warning means the words may be hard to read on this page.
  The palette shows the novel’s colors and up to eight recent colors on
  this device. In **Character formatting**, open **Colors** to choose
  text and background together. **Use color** returns to the form.
  Choose **Apply** to commit both. When editing a style, **Inherit**
  removes the style’s own choice and **Automatic** uses the page default.

  Choose **Manage palette…** to edit the colors shared by all manuscripts
  in this project. Use **Add color…** or **Edit…**, enter a unique name
  and choose a shade. Click **Done**, then **Save**. To keep the shade
  already in the picker, choose **Add to palette…**. Saving the palette
  leaves the passage pending until you choose **Apply**.

  You can edit, reorder or remove project colors. Longhand’s eight
  colors are always available. Changes to the list leave existing text,
  highlights and recent colors alone.
- To mark a passage for yourself, click **Highlighter** on the editorial
  toolbar and drag over the words. Press `Escape` to stop. [Highlights](annotations.md#highlights)
  appear in scenes and Draft.
- The spacing dropdown beside alignment offers common line spacings.
  It also highlights paragraphs with layout choices. Select paragraphs
  and choose **Keep together** to keep them on one page when they fit.
  **Preserve shape** keeps line endings, indentation and spaces. Long
  lines can wrap. **Reveal after page turn** starts the first selected
  paragraph on a later spread in a facing-page edition. Choose a
  checked option again to remove it.

  Standard manuscript layout omits these choices. Draft Word and
  OpenDocument files and EPUB request page breaks for reveals.
  The reader controls which pages face each other. Markdown carries
  the instructions with the paragraph. Check export preview for layout
  limitations.
  Choose **Indents…** for left, right and first-line indents, or
  **Paragraph spacing…** for space above and below. These are in points.
  A negative first-line indent gives a hanging indent. **Line spacing…**
  accepts a multiplier from 1 to 4.

The **Format** menu and command palette also offer these commands.
Use **Character formatting…** to preview several changes together
before choosing **Apply**. The preview uses the selected words, up to
two lines, or an example when nothing is selected.

To reuse a look, select the passage and choose **Create from selection…**
in the style dropdown. Name it and choose **Save character style** or
**Save paragraph style**. For example, save a paragraph style called
*Letter*, then pick it for each extract. Open **Manage styles…** and choose **Edit…**
beside *Letter* to see how many uses will change. Change its font and
choose **Save changes**. You can edit **Body** here too. Undoing the
first application of a new style keeps it available in the picker.

The first save of draft formatting upgrades the
[project format](files.md). Reader copies omit text backgrounds unless you
[include them](export.md#draft-formatting).

## Typing and editing
<!-- keywords: cut, copy, paste, clipboard, search in scene -->

Pressing Enter inside an italic or
bold phrase keeps the formatting on both sides of the paragraph break.
You can cut across a style boundary and undo the cut in one
step. The remaining words keep their formatting.

When you copy or cut from a scene, the plain text keeps line breaks
without adding backslashes. Paste into another Longhand scene to keep
the formatting too.

When you paste into a formatted scene, Longhand takes paragraphs, line
breaks, emphasis and supported fonts, colors and paragraph formatting
from the clipboard's HTML when available. Choose **Edit › Paste as plain text**
({scene_editor::PastePlain}) to leave out the formatting. With
plain text it treats separate lines of dialogue as separate paragraphs.

In the Standard keymap the editor behaves like a word processor:

- `Home` and `End` go to the start and end of the paragraph.
- In formatted scenes, `Enter` starts a paragraph and `Shift+Enter` starts a line. In notes and Codex entries, `Enter` starts a line.
- `Tab` does nothing, because indented lines would turn into a code block in Markdown.
- Undo and redo are `Ctrl+Z` and `Ctrl+Y`.
- `Ctrl+F` opens a find bar in the scene (`/` in normal mode in the Helix and Vim keymaps).
- {workspace::FindInProject} searches the whole novel: see [Find and replace in the project](#find-and-replace-in-the-project).

In the Helix and Vim keymaps the editor is modal: you move and act in normal mode and type in insert mode, with motions and text objects made for prose (words with apostrophes, sentences, paragraphs, dialogue). See [Keyboard](keyboard.md#modal-editing).

### The context menu
<!-- keywords: right click, popup menu, shift+f10 -->

Right-click in the text, or press the `Menu` key or {scene_editor::ShowContextMenu}, for a menu of what you can do where the cursor is (a right-click moves the cursor there first, unless you click inside the selection):

- the fixes for a [spelling or grammar issue](annotations.md#fixing-a-problem) under the cursor, and **Add “word” to dictionary** for a misspelling;
- **Add comment…** on the selection or the word;
- In the Codex section, **Add “name” to Codex…** and **Another name for…** on the selection or a word that isn't linked (see [From a name in your prose](codex.md#from-a-name-in-your-prose)), **Link to entry…**, **Don't link here**, **Go to entry** and **Open entry to the side** on a name (see [Link overrides](annotations.md#link-overrides)). Feedback commands (**Suggest change…**, **Report issue…**, **Add to issue…**) are in **More** on the editorial toolbar and in the **Story** menu.
- **Cut** and **Copy** when there is a selection, and **Paste**;
- [**Split file at cursor**](planning.md#splitting-and-merging-scenes), with text before and after the cursor.

Only what applies is listed: a Codex entry's prose takes no comments, and a word that isn't a name offers no **Go to entry**. Each item shows its key.

## Word counts
<!-- keywords: statistics, stats, length, how long, character count -->

The pane header shows the live word count beside the title in scenes and Draft. To hide it, turn off **Word count in pane header** under **Settings › Editor**.

The status bar counts the words in the selection (when there is one), the open scene, its chapter and the whole manuscript, and the binder shows the count beside every scene, chapter and part. A word is any run of characters between spaces that contains a letter or a digit, so formatting marks, scene breaks and dashes standing alone don't count, and "well—maybe" counts once.

The inspector shows the scene's words against its goal, under **Goal**. For goals across the whole book and daily writing, see [Goals and progress](goals.md).

## Names and links
<!-- keywords: mentions, wiki links, tags, hover card -->

Names of characters, places and every other Codex entry, and their aliases, are found in your prose and underlined. Hover over one to see a summary card; {scene_editor::GoToEntity} on a name opens its entry. A name that more than one entry uses is marked differently and isn't linked until you say which entry it is. See [The Codex](codex.md).

Spelling and grammar issues are underlined as you write, and comments and suggestions appear beside the text. See [Annotations, spelling and grammar](annotations.md).

<!-- m7: check against implementation -->
## Typographic autocorrect
<!-- keywords: smart quotes, smart punctuation, straight quotes, auto replace, typographer -->

As you type, Longhand turns typewriter punctuation into typographic punctuation:

- `"` and `'` become curly quotes. A quote opens after a space, at the start of a line, after an opening bracket or a dash, and closes everywhere else. An apostrophe in or after a word is `’`.
- `--` becomes an em dash, `—`.
- `...` becomes an ellipsis, `…`.
- Typing `"`, `'`, `(` or `[` while text is selected wraps the selection in a matching pair (`“…”`, `‘…’`, `(…)` or `[…]`) instead of replacing it, as a single undo step.

It does not run inside code or in the frontmatter. If you wanted what you typed, press `Backspace` (or undo) right after the replacement to put it back.

Autocorrect is on by default. To turn it off, set `autocorrect = false` under `[editor]` in `config.toml` (see [config.toml](configuration.md#configtoml)).

## Caret blink
<!-- keywords: cursor blink, steady cursor, solid caret -->

Choose **Settings › Editor › Caret blink** (or `caret_blink` under `[editor]` in `config.toml`) to switch between the default blink (`"blink"`), a slower cadence (`"slow"`), or a steady cursor (`"steady"`).

<!-- m7: check against implementation -->
## Paragraph spacing
<!-- keywords: space between paragraphs, gap, line spacing, block paragraphs -->

The blank line between two paragraphs is drawn shorter than a full line, so paragraphs are set apart the way a printed page sets them. It is still a real blank line: the cursor can stand on it and you can type there.

The default is half a line. Change it in **Settings › Appearance**. See [prose typography](appearance.md#prose-typography).

<!-- m7: check against implementation -->
## Typewriter scrolling
<!-- keywords: center cursor, centered line, keep line in the middle, smooth scroll -->

**Toggle typewriter scrolling** ({workspace::ToggleTypewriterScrolling}) keeps the line you are writing in the middle of the editor as the cursor moves, gliding smoothly into place with room after the last line so the end of a scene can reach the middle too. Outside typewriter mode, a small vertical margin keeps the active line clear of the viewport's edge. Longhand remembers the setting (`typewriter` under `[editor]` in `config.toml`).

Move directly between adjacent documents in the current manuscript with **Previous document** ({workspace::PreviousScene}) and **Next document** ({workspace::NextScene}), or move between a scene's title and its first line with `Down` and `Up`. `Ctrl+click` an underlined Codex name in prose to open its entry right away (`Ctrl+Shift+click` opens it beside). Longhand remembers your window size and position, your cursor, and your exact scroll position across restarts.

It works on its own or together with [focus mode](appearance.md#focus-mode), which hides everything but the page.

## Find and replace in the project

**Find** ({workspace::Find}) follows the current file. In a combined Draft it searches the scene you’re editing, or the scene at the top before you start editing. Open another file to search there instead.

**Find in Project** ({workspace::FindInProject}) searches the selected areas of the novel. It opens the **Search** tab of the bottom panel with the selection, or the word at the cursor, in its field. Results appear as you type, grouped by document: scenes in reading order under their chapters, each match on its own row with the words around it. **Replace in Project** ({workspace::ReplaceInProject}) opens the same tab with the keyboard in the replacement field.

Beside the field are the options:

- `Aa`, *Match case* ({search::ToggleMatchCase}): `Harbour` doesn't find `harbour`.
- `ab|`, *Whole word* ({search::ToggleWholeWord}): `Cal` doesn't find `Calder`, but `Calder` finds `Calder’s`.
- `.*`, *Regular expression* ({search::ToggleRegex}): the pattern is a regular expression, in [Rust's syntax](https://docs.rs/regex/latest/regex/#syntax). If it isn't a valid one, the line under the fields says why.

With **Entire project** checked, choose any combination of **Manuscript**, **Codex**, **Notes** and **Research**. {search::CycleScope} cycles through the individual areas and all four together. Opening **Find in Project** with only Manuscript selected also selects Research.

Search includes titles, folder names, prose and text fields, including unsaved prose in Draft. Markdown marks count as text (`*very*` is found by `very` and by `*very*`). Search skips draft formatting markers and finds phrases across a color or font change. For comments and suggestions, use **Go to annotation…** ({picker::Annotations}).

In the results, `Up` and `Down` (`j` and `k` in Helix and Vim) move, and `Enter` opens the document with the match selected, leaving the keyboard in the panel so you can go on to the next one. Clicking a row does the same. `Escape` returns to the editor. From anywhere, {workspace::NextSearchResult} and {workspace::PreviousSearchResult} go to the next and previous result. A match in a field opens the entry, event, fact or thread it is in.

### Replacing

Check **Replace** to show the second field and enable the replacement shortcuts. This clears **Research**. Select it again to include research pages. Type the replacement or leave the field empty to delete matches.

**Replace** (`Enter` in that field, or {search::Replace}) replaces the selected match and selects the next. **Replace all** ({search::ReplaceAll}) shows how many matches will change. It skips documents in Suggesting. If the matches change while you’re deciding, review the refreshed results and choose **Replace all** again.

- With `AB`, *Matching case* ({search::TogglePreserveCase}, on unless Match case is), the replacement follows the case of each match: replacing `harbour` with `port` makes `Harbour` into `Port` and `HARBOUR` into `PORT`.
- With a regular expression, `$1` or `${name}` in the replacement is what the group matched: `(\w+) Calder` replaced with `$1 Kader`.
- To undo prose changes, focus the editor where you want to undo them. **Replace all** takes one **Undo** in each open editor, including each scene you’re editing in a combined Draft.
- Use [History](files.md#history) to restore titles, names, other fields or changes across documents. **Replace all** saves the changes together so you can review and restore them as a group.

## Images and spreads

Manuscript images live in the project's top-level `media/` folder, separate from `research/`. Importing an image copies it into `media/` without downscaling or re-encoding it, so print-resolution artwork and vector SVGs stay intact.

- Choose **Insert › Image…** (or the image button on the scene toolbar), or drag an image file onto an open scene editor. Dropping on the Research binder section still adds the file to `research/`.
- Placing an image inside a line of prose inserts an **inline image**. Placing it on a blank line inserts a **block figure**.
- Click an image (or press `Enter` on a concealed image card) to open the image popover. From there you can change its **Role**: **Inline**, **Figure**, **Plate** (a full-page image, with **Face chapter opening** to place it on the verso facing a recto chapter start), **Panoramic spread** (one wide image split across verso and recto pages), or **Paired spread** (two facing sides: image + image, or image + short text).
- Set **Alt text** and **Caption**, adjust width, alignment, fit (**Contain** / **Cover**), **Bleed**, or **Placement** (**Float to next spread** / **Break here**), and use **Remove** to take the reference out of the scene without deleting the file from `media/`.
