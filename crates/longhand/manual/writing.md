# Writing

A novel in Longhand is made of **scenes**. Each scene is an HTML file. You can write directly on the formatted page. This chapter covers the scene editor; arranging scenes into chapters is in [Structure and the binder](structure.md), and planning them as cards in [Planning and reading](planning.md).

## Scenes
<!-- keywords: metadata, properties, document -->

Open a scene by selecting it in the [binder](structure.md#the-binder) or with **Go to scene…** ({picker::Scenes}). Create one with {workspace::NewScene}: it goes after the selected scene, at the end of the selected chapter, or at the end of the manuscript. When a scene turns out to be two, put the cursor where the second begins and choose [**Split scene here**](planning.md#splitting-and-merging-scenes) from the **Edit** menu.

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
| Goal | A word goal for the scene. This and the next two are under **More** until a scene of the novel uses them. |
| Time | When the scene happens in the story. See [Story Tools](story.md). |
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

## The three views
<!-- keywords: wysiwyg, hide markup, reading mode, markdown preview -->

The editor can show a scene in three ways. All three edit the same text, with the same undo history and selection, so you can switch at any moment with {workspace::CycleEditorView} or the view button in the status bar:

- **Source** shows Markdown editing marks (`*`, `**`, `>`) for the formatting in the HTML. You never need to type HTML tags.
- **Live preview** hides the formatting marks except in the paragraph you are editing, so the page reads cleanly while the marks stay easy to edit.
- **Rendered** hides Markdown formatting marks. Hover over the **Italic**, **Bold**, **Scene break** and **Quote** icons above the page to see their commands and keys.

A new novel starts in **Rendered**. **Settings › Editor › View for new novels** changes that. The view applies to every scene, Codex entry and note, except `.txt` notes, which always open in Source. Each novel remembers the view you chose for it. In live preview and rendered, motions in the Helix and Vim keymaps skip hidden marks, so a word motion never lands on a `*`.

## Clean page
<!-- keywords: marks hidden, hide annotations, underlines, gutter, ruler -->

Press {workspace::ToggleCleanPage} or choose **View › Marks › Clean Page**
to hide entry links, comments, suggestions, findings, revision marks and
spelling and grammar marks in both panes. The icons beside the text and the
ticks on the scrollbar disappear too. Marks still follow your edits, and
an active revision pass keeps marking them.

Click **Marks hidden** in the status bar or press the key again to restore
the marks you had visible. **View › Marks** also has a switch for each kind.
Choosing a kind on a clean page shows it and leaves Clean page. The
[Writing and Reviewing layouts](appearance.md#writing-and-reviewing-layouts)
remember your choices separately. Writing starts with Clean page on.

## Markdown in scenes
<!-- keywords: markup, syntax, rich text, underline, emphasis -->

In **Rendered** and **Live preview**, press **Enter** to start a new paragraph or **Shift+Enter** to start a new line in the same paragraph. These keys also work in Vim and Helix insert mode.

You can type these Markdown shortcuts in any view.

| You write | You get |
|---|---|
| A blank line between paragraphs | A new paragraph |
| `*word*` or `_word_` | *Italic* |
| `**word**` | **Bold** |
| `***` (or `---`, `* * *`) on a line by itself | A scene break, shown as a centered ornament |
| `> ` at the start of lines | A block quote, for epigraphs and letters |
| `## Heading` (or `###` and lower) | A heading inside a scene |
| `text[^1]` and, below, `[^1]: The note.` | A footnote |

In **Source**, leave a blank line between paragraphs. For a line break within a paragraph, type a backslash at the end of the line before pressing Enter. Keep `#` headings for chapter titles.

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

Select a passage in a scene and open **Format › Format…**. In Rendered
you can also choose **Format…** above the page. The command palette
offers the same commands in all three views. With no selection, character
formatting applies to what you type next. Paragraph choices apply to
every paragraph you touch.

- Start typing a font name to narrow the list. The sample identifies a
  missing font and shows its replacement. The draft keeps the requested
  name. Size is in points, from 6 to 144.
- Choose a swatch, enter a color such as `#244989` or choose **Automatic**.
  **Format › Use theme colors on screen** hides your draft colors until
  you choose it again. Zoom and the editor font are also personal.
- Indents and space above and below are in points. A negative first-line
  indent gives a hanging indent. Enter a line spacing multiplier from 1
  to 4. **Mixed** or **±** means the selection has several values.
- **Apply** changes the fields you edited. **Clear formatting** removes
  direct formatting. **Body** returns the current paragraphs to the
  default paragraph style.

To reuse a look, select the passage, choose **Create style from
selection…**, give it a name and choose **Save character style** or
**Save paragraph style**. For example, save a paragraph style called
*Letter*, then use **Format › Style…** on each extract. Choose **Edit…**
beside *Letter* to see how many uses will change. Change its font and
choose **Save changes**. You can edit **Body** here too. Undoing the
first application of a new style keeps it available in the picker.

In Source, `[]{.para style=letter}` starts a styled paragraph and
`[Mára]{.run color=#244989}` colors one name. A font name uses `+` for
a space. The first save of draft formatting upgrades the
[project format](files.md). Reader copies omit highlights unless you
[include them](export.md#draft-formatting).

## Typing and editing
<!-- keywords: cut, copy, paste, clipboard, search in scene -->

In **Rendered** and **Live preview**, pressing Enter inside an italic or
bold phrase keeps the formatting on both sides of the paragraph break.
In Rendered you can cut across a style boundary and undo the cut in one
step. The remaining words keep their formatting.

When you paste into a formatted scene, Longhand takes paragraphs, line
breaks, emphasis and supported fonts, colors and paragraph formatting
from the clipboard's HTML when available. Choose **Paste as plain text**
to leave out the formatting. With
plain text it treats separate lines of dialogue as separate paragraphs.
Use **Source** to paste Markdown with its original line breaks.

In the Standard keymap the editor behaves like a word processor:

- `Home` and `End` go to the start and end of the paragraph.
- In formatted scenes, `Enter` starts a paragraph and `Shift+Enter` starts a line. In Source, notes and Codex entries, `Enter` starts a line.
- `Tab` does nothing, because indented lines would turn into a code block in Markdown.
- Undo and redo are `Ctrl+Z` and `Ctrl+Y`.
- `Ctrl+F` opens a find bar in the scene (`/` in normal mode in the Helix and Vim keymaps).
- {workspace::FindInProject} searches the whole novel: see [Find and replace in the project](#find-and-replace-in-the-project).

In the Helix and Vim keymaps the editor is modal: you move and act in normal mode and type in insert mode, with motions and text objects made for prose (words with apostrophes, sentences, paragraphs, dialogue). See [Keyboard](keyboard.md#modal-editing).

### The context menu
<!-- keywords: right click, popup menu, shift+f10 -->

Right-click in the text, or press the `Menu` key or {scene_editor::ShowContextMenu}, for a menu of what you can do where the cursor is (a right-click moves the cursor there first, unless you click inside the selection):

- the fixes for a [spelling or grammar issue](annotations.md#fixing-a-problem) under the cursor, and **Add “word” to dictionary** for a misspelling;
- **Add comment…** and **Suggest a replacement…** on the selection or the word, **Add “name” to Codex…** and **Another name for…** on the selection or a word that isn't linked (see [From a name in your prose](codex.md#from-a-name-in-your-prose)), **Link to entry…**, **Don't link here**, **Go to entry** and **Open entry to the side** on a name (see [Link overrides](annotations.md#link-overrides));
- **Cut** and **Copy** when there is a selection, and **Paste**;
- [**Split scene here**](planning.md#splitting-and-merging-scenes), with text before and after the cursor.

Only what applies is listed: a Codex entry's prose takes no comments, and a word that isn't a name offers no **Go to entry**. Each item shows its key.

## Word counts
<!-- keywords: statistics, stats, length, how long, character count -->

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

It works in every view, but not inside code or in the frontmatter. If you wanted what you typed, press `Backspace` (or undo) right after the replacement to put it back.

Autocorrect is on by default. To turn it off, set `autocorrect = false` under `[editor]` in `config.toml` (see [config.toml](configuration.md#configtoml)).

<!-- m7: check against implementation -->
## Paragraph spacing
<!-- keywords: space between paragraphs, gap, line spacing, block paragraphs -->

In live preview and rendered, the blank line between two paragraphs is drawn shorter than a full line, so paragraphs are set apart the way a printed page sets them. It is still a real blank line: the cursor can stand on it and you can type there. In Source it shows as a full line.

The default is half a line. Change it in **Settings › Appearance** for all novels or **View › Layout › Line Length and Spacing…** for [one layout](appearance.md#writing-and-reviewing-layouts). See [prose typography](appearance.md#prose-typography).

<!-- m7: check against implementation -->
## Typewriter scrolling
<!-- keywords: center cursor, centered line, keep line in the middle -->

**Toggle typewriter scrolling** ({workspace::ToggleTypewriterScrolling}) keeps the line you are writing in the middle of the editor as the cursor moves, with room after the last line so the end of a scene can reach the middle too. Longhand remembers the setting (`typewriter` under `[editor]` in `config.toml`).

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
- **Everything**: both, and your [notes](notes.md).

What is searched is what you wrote: a scene's text without its details, Markdown marks included (`*very*` is found by `very` and by `*very*`). Search skips draft formatting markers and finds phrases across a color or font change. Comments and suggestions are kept beside the scene, not in it, so they aren't searched; **Go to annotation…** ({picker::Annotations}) finds those. Unsaved changes in the open document are searched as they are.

In the results, `Up` and `Down` (`j` and `k` in Helix and Vim) move, and `Enter` opens the document with the match selected, leaving the keyboard in the panel so you can go on to the next one. Clicking a row does the same. `Escape` returns to the editor. From anywhere, {workspace::NextSearchResult} and {workspace::PreviousSearchResult} go to the next and previous result. A match in a field opens the entry, event, fact or thread it is in.

### Replacing

Type the replacement in the second field. **Replace** (`Enter` in that field, or {search::Replace}) replaces the selected match and selects the next. **Replace all** ({search::ReplaceAll}) replaces every match, after asking ("Replace 42 matches in 17 scenes?").

- With `AB`, *Matching case* ({search::TogglePreserveCase}, on unless Match case is), the replacement follows the case of each match: replacing `harbour` with `port` makes `Harbour` into `Port` and `HARBOUR` into `PORT`.
- With a regular expression, `$1` or `${name}` in the replacement is what the group matched: `(\w+) Calder` replaced with `$1 Kader`.
- In the open document, a replacement is an edit like any other: **Undo** takes it back (Replace all in it is one step). In other documents, the file is changed directly. Either way, comments, suggestions and links stay on the text they were on, and in a [revision pass](revision.md) replacements are marked like any edit.
- Replace all saves everything and makes one commit of it, such as "Replace “Calder” with “Kader”: 42 in 17 scenes", so [History](files.md#history) can show it and put it back as a whole.
