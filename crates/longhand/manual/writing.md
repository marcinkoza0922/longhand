# Writing

A novel in Longhand is made of **scenes**. Each scene is an HTML file. You can write directly on the formatted page. This chapter covers the scene editor; arranging scenes into chapters is in [Structure and the binder](structure.md), and planning them as cards in [Planning and reading](planning.md).

## Scenes
<!-- keywords: metadata, properties, document -->

Open a scene by selecting it in the [binder](structure.md#the-binder) or with **Go to scene…** ({picker::Scenes}). Create one with {workspace::NewScene}: it goes after the selected scene, at the end of the selected chapter, or at the end of the manuscript. When a scene turns out to be two, put the cursor where the second begins and choose [**Split file**](planning.md#splitting-and-merging-scenes) from the **Edit** menu.

The chapter and scene title scroll with the page. Click the title to edit
it and press Enter to return to the prose. The title is optional. If you leave
it blank or clear it, the binder, scene pickers, corkboard and outline show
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
The app reports unsupported elements when it reads the scene.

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
  Hover to see where you’ll go. The binder and the **Previous scene**
  and **Next scene** commands resume where you left off. Once you’ve
  opened a scene at the beginning, Longhand remembers your new position.

Use **View › Navigation Controls** to show or hide the buttons in both
panes. Longhand remembers your choice for this project. Focus mode hides
them temporarily.

## The writing page
<!-- keywords: wysiwyg, toolbar, rich text, formatting -->

Write directly on the formatted page. Longhand saves scenes as HTML and
keeps the formatting marks hidden while you edit. Scenes and Continuous
draft have two toolbars. Use the [formatting toolbar](#draft-formatting)
to style the manuscript and the [editorial toolbar](annotations.md#highlights)
to comment, flag unfinished text or highlight a passage. Hover over a button
for its command and shortcut.

Press `Ctrl+Alt+1` to toggle the formatting toolbar or `Ctrl+Alt+2` to
toggle the editorial toolbar. Choose **View › Toolbars › Formatting Toolbar** or **Editorial Toolbar** to
show or hide each row. In the command palette, use **Toggle formatting
toolbar** or **Toggle editorial toolbar**. Longhand remembers your choices
for this project.
In narrow panes, open the alignment menu to change alignment and **+** for
a block quote, image or scene break.
[Focus mode](appearance.md#focus-mode) temporarily hides both.

Codex entries and Markdown notes have a shorter toolbar for emphasis,
quotes and scene breaks. Plain text notes keep all punctuation visible.

## Hide all marks
<!-- keywords: marks hidden, hide annotations, underlines, gutter, ruler -->

Press {workspace::ToggleCleanPage} or choose **View › Marks › Hide All Marks**
to hide or show entry links, web underlines, comments, suggestions, issues, previous edits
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

For export, use Pandoc conventions for centered blocks (`::: centered` … `:::`) and small caps (`[The End]{.smallcaps}`). Any other Markdown is kept exactly as written too.

Quotes and dashes are stored as the real characters (“ ” ’ —), which [autocorrect](#typographic-autocorrect) types for you.

### Formatting commands
<!-- keywords: shortcuts, emphasis, strong, toolbar -->

| Command | Key | What it does |
|---|---|---|
| **Italic** | {scene_editor::ToggleItalic} | Wraps the selection in `*`, or removes the italics the cursor is in. With no selection, inserts an empty pair to type into. |
| **Bold** | {scene_editor::ToggleBold} | The same with `**`. |
| **Block quote** | {scene_editor::ToggleQuote} | Quotes the paragraphs the selection touches, or unquotes them if they are all quoted. |
| **Insert scene break** | {scene_editor::InsertSceneBreak} | Puts `***` at the cursor as its own paragraph, with blank lines around it. |

Each is one step to undo.

## Draft formatting
<!-- keywords: styles, font family, color, highlight, paragraph, indents, line spacing -->

Select a passage and choose a style, font or point size from the toolbar.
The buttons beside them toggle bold, italic, underline, strikethrough and
small caps. With no selection, character formatting applies to what you
type next. Choose an alignment to change the paragraphs you touch. Each
choice takes effect immediately and undoes in one step.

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
  hex value beside **Automatic** show the current theme’s color. When you
  switch themes, automatic text and background colors change with the theme.
  A dashed bar
  means the selection contains several colors. For a background that belongs to the
  text, choose **Format › Characters › Text Background…**. **Format › Use
  Theme Colors on Screen** hides both colors until you choose it again.

  For a custom shade, choose **Text Color…** or **Text Background…**
  under **Format › Characters**. Drag the strip to choose a hue, then
  drag across the square for saturation and up for brightness. You can
  also paste six digits into **Hex**. Check the sample and choose **Apply**.
  A low contrast warning means the words may be hard to read on this page.
  The palette shows the novel’s colors and up to eight recent colors on
  this device. In **Character formatting**, open **Colors** to choose
  text and background together. **Use color** returns to the form.
  Choose **Apply** to commit both. When editing a style, **Inherit**
  removes the style’s own choice and **Automatic** uses the theme.

  Choose **Manage palette…** to edit the colors shared by all manuscripts
  in this project. Use **Add color…** or **Edit…**, enter a unique name
  and choose a shade. Click **Done**, then **Save**. To keep the shade
  already in the picker, choose **Add to palette…**. Saving the palette
  leaves the passage pending until you choose **Apply**.

  **Restore default palette** brings back Longhand’s eight colors.
  **Use project palette** brings back your saved list. Click **Save**
  to keep the switch. Existing formatting, highlights and recent colors
  keep their values.
- To mark a passage for yourself, click **Highlighter** on the editorial
  toolbar and drag over the words. Press `Escape` to stop. [Highlights](annotations.md#highlights)
  appear in scenes and Continuous draft.
- The spacing dropdown beside alignment offers common line spacings.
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
- [**Split file**](planning.md#splitting-and-merging-scenes), with text before and after the cursor.

Only what applies is listed: a Codex entry's prose takes no comments, and a word that isn't a name offers no **Go to entry**. Each item shows its key.

## Word counts
<!-- keywords: statistics, stats, length, how long, character count -->

The pane header shows the live word count beside the title in scenes and Continuous draft. To hide it, turn off **Word count in pane header** under **Settings › Editor**.

The status bar counts the words in the selection (when there is one), the open scene, its chapter and the whole manuscript, and the binder shows the count beside every scene, chapter and part. A word is any run of characters between spaces that contains a letter or a digit, so formatting marks, scene breaks and dashes standing alone don't count, and "well—maybe" counts once.

The inspector shows the scene's words against its goal, under **Goal**. For goals across the whole book and daily writing, see [Goals and progress](goals.md).

## Names and links
<!-- keywords: mentions, wiki links, tags, hover card -->

**Entry Links** also controls [web underlines](notes.md#web-addresses)
in editable Notes and Research bodies. Web addresses stay editable text
and leave Codex mentions and word counts unchanged.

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

Move directly between adjacent scenes in the current manuscript with **Previous scene** ({workspace::PreviousScene}) and **Next scene** ({workspace::NextScene}), or move between a scene's title and its first line with `Down` and `Up`. `Ctrl+click` an underlined Codex name in prose to open its entry right away (`Ctrl+Shift+click` opens it beside). Longhand remembers your window size and position, your cursor, and your exact scroll position across restarts.

It works on its own or together with [focus mode](appearance.md#focus-mode), which hides everything but the page.

## Find and replace in the project

**Find in Project** ({workspace::FindInProject}) searches the whole novel. It opens the **Search** tab of the bottom panel with the selection, or the word at the cursor, in its field. Results appear as you type, grouped by document: scenes in reading order under their chapters, each match on its own row with the words around it. **Replace in Project** ({workspace::ReplaceInProject}) opens the same tab with the keyboard in the replacement field.

Beside the field are the options:

- `Aa`, *Match case* ({search::ToggleMatchCase}): `Harbour` doesn't find `harbour`.
- `ab|`, *Whole word* ({search::ToggleWholeWord}): `Cal` doesn't find `Calder`, but `Calder` finds `Calder’s`.
- `.*`, *Regular expression* ({search::ToggleRegex}): the pattern is a regular expression, in [Rust's syntax](https://docs.rs/regex/latest/regex/#syntax). If it isn't a valid one, the line under the fields says why.

and where to search ({search::CycleScope} switches):

- **Manuscript**: the scenes, chapters first in reading order, then scenes in no chapter. The default.
- **Codex**: entries, and the story's events, facts and threads: their prose and the text in their fields.
- **Notes** and **Research** include page and folder names, page text and [bookmarks](notes.md). Select both to search both sections.

**Find** in a bookmark and **Find in Project** search the title, observations,
source details and each saved excerpt with its original source. Open a source
or excerpt match to see the selected text in the inspector. Excerpt numbers
follow capture order. Project search includes unsaved observations in both panes.

For example, press {workspace::FindInProject} and use {search::CycleScope}
to select the bookmark’s section under **Search in**. Type “harbor” and
press Enter. Use Down and Enter to open **Excerpt 2**. Its original address
appears below the quotation. Use **Edit › Find** on the page to search
for “old.example”, then choose **Excerpt 2 · Web address** with the
arrow keys and Enter. **Source · Web address** shows the current address.
Both results open locally. Escape from the results returns to your writing.

What is searched is what you wrote: a scene's text without its details, Markdown marks included (`*very*` is found by `very` and by `*very*`). Search skips draft formatting markers and finds phrases across a color or font change. Comments and suggestions are kept beside the scene, not in it, so they aren't searched; **Go to annotation…** ({picker::Annotations}) finds those. Search includes unsaved changes in the open document.

In the results, `Up` and `Down` (`j` and `k` in Helix and Vim) move, and `Enter` opens the document with the match selected, leaving the keyboard in the panel so you can go on to the next one. Clicking a row does the same. `Escape` returns to the editor. From anywhere, {workspace::NextSearchResult} and {workspace::PreviousSearchResult} go to the next and previous result. A match in a field opens the entry, event, fact or thread it is in.

### Replacing

Type the replacement in the second field. **Replace** (`Enter` in that field, or {search::Replace}) replaces the selected match and selects the next. **Replace all** ({search::ReplaceAll}) counts and replaces editable matches after asking ("Replace 42 matches in 17 scenes?").

For a project-wide replacement in Research, select **Research** under
**Search in** after opening Replace. The confirmation counts changes across
the whole selection, including matches beyond the displayed results. It
counts only documents with changes. History counts the changes made.

**Replace** and **Replace all** can change bookmark titles and observations.
They skip source details, excerpts and [damaged web reference blocks](notes.md).
If only protected matches remain, Longhand explains what it skipped without
asking for confirmation. Repair damaged blocks by hand.

- With `AB`, *Matching case* ({search::TogglePreserveCase}, on unless Match case is), the replacement follows the case of each match: replacing `harbour` with `port` makes `Harbour` into `Port` and `HARBOUR` into `PORT`.
- With a regular expression, `$1` or `${name}` in the replacement is what the group matched: `(\w+) Calder` replaced with `$1 Kader`.
- In the open document, a replacement is an edit like any other: **Undo** takes it back (Replace all in it is one step). In other documents, the file is changed directly. Either way, comments, suggestions and links stay on the text they were on.
- Replace all saves everything and makes one commit of it, such as "Replace “Calder” with “Kader”: 42 in 17 scenes", so [History](files.md#history) can show it and put it back as a whole.

## Images and spreads

Manuscript images live in the project's top-level `media/` folder, separate from `research/`. Importing an image copies it into `media/` without downscaling or re-encoding it, so print-resolution artwork and vector SVGs stay intact.

- Choose **Insert › Image…** (or the image button on the scene toolbar), or drag an image file onto an open scene editor. Dropping on the Research binder section still adds the file to `research/`.
- Placing an image inside a line of prose inserts an **inline image**. Placing it on a blank line inserts a **block figure**.
- Click an image (or press `Enter` on a concealed image card) to open the image popover. From there you can change its **Role**: **Inline**, **Figure**, **Plate** (a full-page image, with **Face chapter opening** to place it on the verso facing a recto chapter start), **Panoramic spread** (one wide image split across verso and recto pages), or **Paired spread** (two facing sides: image + image, or image + short text).
- Set **Alt text** and **Caption**, adjust width, alignment, fit (**Contain** / **Cover**), **Bleed**, or **Placement** (**Float to next spread** / **Break here**), and use **Remove** to take the reference out of the scene without deleting the file from `media/`.
