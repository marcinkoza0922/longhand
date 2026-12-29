# Keyboard

Everything you do often in Longhand has a key, and every command can be run from the command palette; most are in the [menus](getting-started.md#the-menu-bar) too, which show their keys. You can choose between three sets of keys and change any binding.

Keys in this manual are shown as they are in the keymap you use. A command with no key says "not bound"; you can still run it from the [command palette](#the-command-palette) or [give it a key](#keymap-files).

## Presets
<!-- keywords: key bindings, keybindings, shortcuts, vim mode, helix mode -->

Longhand has three keymap presets:

- **Standard**: Ctrl-chords, as in most desktop applications. No modes: what you type goes into the text.
- **Helix**: modal editing in the style of the Helix editor, where motions select the text they move over.
- **Vim**: modal editing in the style of Vim, where motions move the cursor and operators wait for a motion.

Switch with **Use the Standard keymap**, **Use the Helix keymap** or **Use the Vim keymap** from the [command palette](#the-command-palette). The change takes effect at once and is saved as `preset` under `[keymap]` in `config.toml` (see [config.toml](configuration.md#configtoml)).

The Helix and Vim presets are built on top of Standard: Standard's Ctrl-chords keep working unless the preset uses the key for something else. They add modal editing in the scene editor and single-letter keys in the panels: `j` and `k` to move in lists, `/` to filter, and so on.

Most Standard chords use `Ctrl+Alt` with a letter, because many plain `Ctrl` chords are already taken by the text fields and by desktops. Some keys are sequences: press the first chord, release, then the next key. The story views, for example, are {workspace::OpenTimeline}, {workspace::OpenKnowledge}, {workspace::OpenThreads} and {workspace::OpenIssues}.

### The leader key
<!-- keywords: space key, prefix key -->

In the Helix and Vim presets many commands start with the **leader** key, `Space` unless you choose another: `Space` then `f` to go to a scene, `Space` then `c` then `c` to add a comment. Leader keys work in the editor's normal mode and in the panels (binder, bottom panel, story views), not while you type in insert mode. To use another key, set `leader` under `[keymap]` in `config.toml`, for example `leader = ","`.

## Modal editing
<!-- keywords: vi, kakoune -->

In the Helix and Vim presets, the scene editor (and a Codex entry's prose) has modes. The status bar shows the current one.

- **Normal** mode is for moving and acting on text. The cursor is a block over a character. Keys that aren't bound do nothing; they never type. Scenes open in normal mode.
- **Insert** mode is ordinary typing, with a bar cursor. `Escape` returns to normal mode (also `Ctrl+[` in Vim).
- **Select** mode (`v`; called visual mode in Vim) extends the selection with every motion.

You can type a count before most motions and commands: `3w`, `2dd`.

### Selections and the clipboard
<!-- keywords: copy, cut, register -->

- In **Helix**, motions select: `w` selects the word and the space after it, and `d`, `c` and `y` act on the selection. `x` selects the line, `;` collapses the selection to the cursor, `%` selects the whole scene.
- In **Vim**, motions move the cursor, and `d`, `c` and `y` wait for a motion or a text object: `dw`, `cis`, `yap`. `dd`, `cc` and `yy` act on the line. `x` deletes the character under the cursor.
- Both treat the cursor as covering a character, and `d`, `c`, `y` and `p` use the system clipboard, so you can paste into and from other applications.
- In Vim, a line deleted with `dd` or yanked with `yy` pastes as a line of its own. Helix pastes after the selection, so lines selected with `x` paste as lines anyway.

A Markdown paragraph is a single line of the file, so "line" commands and the line text object act on a whole paragraph.

### Moving
<!-- keywords: motions, navigation, cursor movement, jump -->

Use Tab and Shift+Tab to reach the document navigation buttons. Press
Enter or Space to activate one. In **Go** and the command palette, look
for **Go to Top**, **Page Up**, **Page Down** and **Go to Bottom**.
These scroll the view and keep your selection. You can assign keys in
**Settings › Key bindings**. Search for “viewport” to find the scroll
commands. Page Up and Page Down still move the caret in the editor.
The scroll commands also work when **View › Navigation Controls** is off.

| Motion | Helix | Vim |
|---|---|---|
| Character left, down, up, right | `h` `j` `k` `l` | `h` `j` `k` `l` |
| Next word start, previous word start, word end | `w` `b` `e` | `w` `b` `e` |
| The same for long words (anything between spaces) | `W` `B` `E` | `W` `B` `E` |
| Next or previous sentence | `] s`, `[ s` | `)`, `(` |
| Next or previous paragraph | `] p`, `[ p` | `}`, `{` |
| Start of the line, first non-blank, end of the line | `g h`, `g s`, `g l` | `0`, `^`, `$` |
| Start or end of the scene | `g g`, `g e` | `g g`, `G` |
| To the next or previous given character | `f`, `F` (then the character) | `f`, `F` |
| Up to the next or previous given character | `t`, `T` | `t`, `T` |

`j` and `k` move by rows as they wrap on screen.

### Changing text
<!-- keywords: operators -->

| Action | Helix | Vim |
|---|---|---|
| Insert before or after the cursor | `i`, `a` | `i`, `a` |
| Insert at the start or end of the line | `I`, `A` | `I`, `A` |
| Open a new paragraph below or above | `o`, `O` | `o`, `O` |
| Delete, change, copy (yank) | `d`, `c`, `y` | `d`, `c`, `y` then a motion or object |
| Delete the character under the cursor | `d` | `x` |
| Replace the character under the cursor | `r` then the new character | `r` |
| Paste after or before | `p`, `P` | `p`, `P` |
| Undo, redo | `u`, `U` | `u`, `Ctrl+R` |
| Select mode | `v` | `v` |
| Select the line | `x` | `V` |
| Find in the scene | `/` | `/` |
| Command palette | `:` | `:` |

`o` and `O` open a new *paragraph*, with a blank line between, since a single line break isn't a paragraph break in Markdown. In Vim, `V` selects the current line rather than starting a line-wise visual mode.

### Text objects
<!-- keywords: select word, select sentence, select paragraph, inner -->

Text objects select a piece of prose around the cursor: in Helix after `m i` (inside) or `m a` (around), as in `m i s`; in Vim after an operator or `v`, with `i` or `a`, as in `das`, `ciq` or `vip`.

| Key | Object |
|---|---|
| `w` | word |
| `W` | long word (anything between spaces) |
| `s` | sentence |
| `p` | paragraph |
| `q` or `"` | dialogue: the text between quotation marks |
| `l` | line |
| `S` | the whole scene |

"Inside" takes just the object; "around" takes the space or quotation marks around it too.

### How Longhand reads prose

Motions and text objects follow prose conventions rather than a programmer's:

- An apostrophe between letters is part of the word: *didn't* and *Mara's* are one word each.
- A sentence ends at `.`, `!`, `?` or `…`, after any closing quotes or brackets, followed by a space. It doesn't end after a common abbreviation such as *Mr.* or *Dr.*, or when the next word starts with a lowercase letter, so *“Is she here?” he asked* is one sentence.
- A paragraph is a run of lines with no blank line between them; paragraph motions go to the start of the next or previous paragraph.
- Dialogue is a quoted span, in curly or straight quotes. A quote with no closing mark runs to the end of its paragraph, as speech that continues into the next paragraph does.
- Hidden formatting marks are skipped: `w` never lands on a `*`.

## The command palette
<!-- keywords: run command, all commands, actions, bookmark, web address -->

To save a [local bookmark](notes.md#web-reference-pages), choose **File › Add web page…** or press {picker::Commands}, type “bookmark” and press Enter on **Add web page…**. Press Enter for the suggested folder or type “Research” and press Enter even if Research is hidden. Type `https://example.test/harbor`, press Tab, type `Harbor map` and press Enter. You can Tab through optional **Author**, **Publication** and **Access date** first. Both the supplied address and the encoded browser URL must fit in 8,192 UTF-8 bytes each. You can save the same URL under another title or use **Rename…** later.

**Command palette** ({picker::Commands}) lists every command in Longhand by name. Type a few letters of the name to narrow the list; the letters you typed are highlighted in the names that match. `Up` and `Down` move, `Enter` runs the command and `Escape` closes the palette.

- Each command shows its key, as it applies where you were when you opened the palette.
- Before you type, the list starts with **Recent**, the last five commands you ran, and **Suggested**, a few that fit where you are: in a scene, for instance, **Add comment…** and **New scene…**. **All commands** follow, by name.
- Commands that can't run where you are are dimmed and come last. Choose one to see in the status bar where it works.
- A name ending in `…` asks for something before it acts, such as a title or a chapter, in the palette itself.
- Commands are also found by other words for them, after the names: "word count" finds **Open progress**, "spell check" the spelling commands, "backup" **Checkpoint…** and **Push**. The word that matched is shown beside the name.

In the Helix and Vim presets, `:` opens the palette too, like a command line. A few commands have exact short names there, which come first when typed exactly (with or without the `:`):

| Type | Runs |
|---|---|
| `w`, `write` | **Save** |
| `q`, `quit`, `wq`, `x`, `q!` | **Quit Longhand** |
| `commit` | **Checkpoint…** |
| `new` | **New scene…** |
| `rename` | **Rename…** |
| `entry`, `entity` | **New entry…** |
| `bookmark` | **Add web page…** |
| `comment` | **Add comment…** |
| `read` | **Continuous draft** |
| `history`, `log` | **Show history** |
| `timeline`, `knowledge`, `threads`, `issues`, `progress` | Open the timeline, the knowledge matrix, the thread graph, Issues, progress |
| `export` | **Export…** |
| `import` | **Import manuscript…** |

Saving is automatic, so `:w` only saves sooner, and `:q` saves before quitting.

## Pickers
<!-- keywords: jump to, quick open, fuzzy search -->

Pickers find something by name and take you there. They match the same way as the palette: type a few letters, in order, of what you're looking for.

| Picker | Key | Finds |
|---|---|---|
| **Go to scene…** | {picker::Scenes} | Scenes, with their chapter |
| **Go to entry…** | {picker::Entities} | Codex entries, by name or alias ("the Voss girl" finds Mara), with their type |
| **Go to anything…** | {picker::Everything} | Scenes, sections, Codex entries, notes, research, views, Editorial and manual pages |
| **Move to folder…** | {workspace::MoveNote} | Move the selected page, file or folder between Notes and Research |
| **Attach file…** | {workspace::AttachFile} | Add a file to the open page |
| **Go to recent…** | {picker::Recent} | What you opened recently, most recent first. The item that is open is left out, so pressing it twice goes back and forth between two |
| **Go to annotation…** | {picker::Annotations} | The open scene's comments and suggestions, open ones first; see [Annotations](annotations.md#comments-and-suggestions) |
| **Search the manual…** | {picker::Manual} | Every section of this manual, by heading and text; see [Getting help](getting-started.md#getting-help) |
| **Command palette** | {picker::Commands} | Every command; see [above](#the-command-palette) |

A chapter or part picked in **Go to anything…** opens in [Continuous draft](planning.md#continuous-draft). {picker::PickToSide} opens what is selected [in the other pane](getting-started.md#two-documents-side-by-side).

### Making what isn't listed
<!-- keywords: create from picker, new thread, new character, add missing -->

Where you choose something for a form (a scene's point of view or threads, an event's participants, the subtype of an entry, a note's folder), the picker can also make it. Type the name of something that isn't there, and the last row offers it: **New thread “Smugglers”**. Press `Enter`, and it is made and chosen, and you are still where you were. Open it later to fill in the rest.

If Longhand can't tell what type a new Codex entry should be, it asks after the name, with the type you used last on top.

## Find a saved quotation

Follow the [harbor example](notes.md#web-reference-pages), then press
{workspace::FindInProject}. Use {search::CycleScope} to select the
bookmark’s section, type “High tide” and press Enter. Move to
**Excerpt 2** with Down and press Enter to read the quotation and its
original address. To find the address itself, use **Edit › Find**, type
“harbor#map” and choose **Excerpt 2 · Web address**. Use
{workspace::NextSearchResult} and {workspace::PreviousSearchResult} to
step through matches. Escape from the results returns to the page.

## Changing keys
<!-- keywords: custom shortcuts, rebind keys, remap, key bindings, keybindings, change shortcut -->

**Settings › Key bindings** ({workspace::OpenSettings}, then the Key bindings page) lists every command the command palette has, with its keys: what they are, where they work ("in a project", "in the editor, normal mode", "everywhere"), and whether they are the keymap's or yours (yours have a coloured border; hover over keys to see). The filter on top finds commands by name, by what they do, or by other words for them, as the palette does.

- **Find by key**: click **Press keys** and press a key or a sequence. The list narrows to the commands bound to it, or to sequences it starts (`Ctrl+Alt+V` finds the views it opens), in any context. Escape lists everything again.
- **Add keys** on a command waits for new ones. Press them, chords and sequences included: `Ctrl+K P`, `g f`, or your leader key and a letter (saved as `leader w`, so it follows the leader key if you change it). Enter, or a pause, ends the recording; Escape cancels it.
- Then choose **where the keys work**: the command's usual place is chosen for you, and the button beside the keys offers the others. Before you save, Longhand says what the keys would take: "Takes Ctrl+N from “New document” in a project", or that a binding in a more specific place keeps them there. **Save** (or Enter) writes them; Escape doesn't.
- The pencil on a binding changes its keys; the × removes it. Removing one of the keymap's bindings unbinds it (it stays listed, struck through, as *removed*); removing one of yours deletes it. A binding whose keys you gave to another command says so.
- **Changed** marks commands you customized. **Reset** restores the command’s default bindings, including keys you gave to other commands. **Reset all** asks before removing custom bindings for this keymap and bindings shared by all keymaps.

**Each keymap is edited on its own.** The button on the left chooses which (the one in use, at first). Helix and Vim are built on Standard, so a change to Standard reaches them too, unless they bind those keys themselves; a change to Helix or Vim stays in that keymap. Changes apply at once: menus, tooltips and this manual show the new keys.

Your changes are saved to `keymap.toml` (below), in a section for the keymap you edited, keeping what you wrote there yourself. If the file has a mistake, the page says so and can't change it until the file is fixed. Changes made to the file in a text editor are picked up as soon as it is saved.

## Keymap files
<!-- keywords: custom shortcuts, rebind keys, remap, key bindings, keybindings -->

Settings › Key bindings writes this file for you; you can also edit it by hand. You can change any key in a file of your own, `keymap.toml` in Longhand's configuration folder (`~/.config/longhand/`). It is applied after the preset, so what you write there wins.

```toml
# ~/.config/longhand/keymap.toml

[[section]]
context = "SceneEditor && mode == normal > Input"

[section.bindings]
"g w" = "workspace::Save"          # a command, by name
"ctrl-alt-q" = false               # remove a binding
"leader s" = "picker::Scenes"      # leader is the leader key

[[section]]
context = "Workspace"
preset = "vim"

[section.bindings]
"ctrl-alt-h" = "workspace::ToggleInspector"
```

- A file is a list of `[[section]]`s. Each has a `context`, saying where its keys apply, and a table of `bindings`. A section without a context applies everywhere.
- A section can name a keymap, `preset = "standard"`, `"helix"` or `"vim"`, and then applies only in that one. Settings › Key bindings writes every change to such a section. A section without one applies in every keymap.
- A key is written like `ctrl-shift-p` (modifiers `ctrl`, `alt`, `shift`, joined with `-`). A sequence is keys separated by spaces: `"g w"`, `"ctrl-alt-v t"`. `leader` stands for your [leader key](#the-leader-key).
- A binding's value is a command's name, such as `workspace::Save`, or `false` to remove what an earlier file bound to that key in that context. A command that takes an argument is written as `["command", argument]`.
- The command names are the ones Longhand uses everywhere. To find one, look at the names in this manual's key tables, or at the preset files below.

Files apply in order: Longhand's own text-field keys, then the Standard preset and your sections for it, then the Helix or Vim preset if you use one and your sections for it, then your sections for every keymap. A later binding wins in the same context, and a more specific context wins over a broader one, whatever the order. A binding with no context counts as the most specific of all, so it wins everywhere.

Longhand reads the file again when you save it. **Reload keymaps** ({longhand::ReloadKeymaps}) does so too, and reads `config.toml` again. A line that can't be used (an unknown command, a key Longhand can't read, a broken context) is skipped and the rest of the file still applies. The status bar counts the skipped lines as "config problems"; click the count for the list, with each line and what is wrong with it.

### Contexts
<!-- keywords: scope, where keys apply -->

| Context | Where |
|---|---|
| `Longhand` | The whole window, including the welcome screen |
| `Workspace` | The project window |
| `Binder` | The binder; its tree is `Binder > Tree`, its filter field `Binder > Input` |
| `SceneEditor` | The prose editor, in scenes, entries and notes. In Helix and Vim it has a `mode` (`normal`, `select`, `insert`, `operator` while a Vim operator waits for a motion, `pending` while a command such as `f` waits for a character) and `count` while a count is typed |
| `EntitySheet` | A Codex entry; its form is `EntitySheetFields` |
| `TypeEditor` | A type's editor |
| `Inspector` | The inspector |
| `BottomPanel` | Search and Highlights, also used by History in the editor area |
| `Picker` | A picker's list; its field is `Picker > Input` |
| `Search` | The bottom panel's Search tab; its results are `SearchResults`, its fields `SearchQuery > Input` and `SearchReplace > Input` |
| `Corkboard`, `Outline`, `ReadingPage` | [Corkboard, Outline and Continuous draft](planning.md#manuscript-views) |
| `SceneField` | A synopsis on its card, or a cell of the outline, while you type in it |
| `TimelineView`, `KnowledgeView`, `ThreadGraph`, `IssuesView` | The story views |
| `RecordSheet` | An event, a fact or a thread |
| `CalendarEditor` | A calendar's text |
| `Manual` | This manual |
| `DatePanel` | The panel that [chooses a date](story.md#choosing-a-date) |
| `ExportDialog` | The Export and project archive dialogs |
| `ImportView` | Import manuscript's view; its pattern field is `ImportView > Input` |
| `ScrivenerPreview` | The Scrivener import's preview |
| `Welcome` | The welcome screen, before a project is open |

<!-- m7: check against implementation -->
The Progress view is `Progress`.

Contexts combine with `&&` (both), `||` (either), `!` (not) and `>` (inside): `EntitySheet > SceneEditor` is the prose editor of a Codex entry. Keys in the scene editor's modes need `> Input` at the end, as in the example above, because the text field inside the editor is a deeper context that has keys of its own.

The preset files are built into Longhand. Their text is in Longhand's source, in `crates/longhand/keymaps/` (`standard.toml`, `helix.toml`, `vim.toml`), and makes a good starting point for your own sections.

## Key reference
<!-- keywords: shortcuts, cheat sheet, hotkeys, all keys, key bindings -->

Every command, with its key in your keymap.

### The project window

| Command | Key |
|---|---|
| **Command palette** | {picker::Commands} |
| **Go to the menu bar** (or `Alt` alone) | {longhand::FocusMenuBar} |
| **Help for the focused panel** | {workspace::Help} |
| **Search the manual…** | {picker::Manual} |
| **Open the keyboard reference** | {workspace::KeyboardReference} |
| **Open the sample novel** | {longhand::OpenSampleNovel} |
| **Reset sample novel…** | {longhand::ResetSampleNovel} |
| **Start writing…** | {longhand::QuickStartProject} |
| **Customize project…** | {longhand::NewProject} |
| **Open project…** | {longhand::OpenProject} |
| **Open recent project…** | {longhand::OpenRecent} |
| **Close project** | {longhand::CloseProject} |
| **Import Scrivener project…** | {longhand::ImportScrivener} |
| **Import manuscript…** | {workspace::ImportManuscript} |
| **Quit Longhand** | {longhand::Quit} |
| **Open settings** | {workspace::OpenSettings} |
| **Open project settings** | {workspace::OpenNovelSettings} |
| **Save** | {workspace::Save} |
| **Checkpoint…** | {workspace::Checkpoint} |
| **New scene…** | {workspace::NewScene} |
| **Quick note…** | {workspace::QuickNote} |
| **Reminder** | {workspace::NextTime} |
| **Scene cuts…** | {workspace::ShowCuts} |
| **New chapter…** | {workspace::NewSection} |
| **New section…** | {workspace::NewSectionOfLevel} |
| **New entry…** | {workspace::NewEntity} |
| **Approve agent item** | {workspace::MarkConfirmed} |
| **Rename…** | {workspace::RenameItem} |
| **Change ID…** | {workspace::ChangeItemId} |
| **Move to…** | {workspace::MoveTo} |
| **Split file** | {workspace::SplitScene} |
| **Merge with previous file…** | {workspace::MergeWithPreviousFile} |
| **Merge with next file…** | {workspace::MergeWithNextScene} |
| **Combine folder into one file…** | {workspace::ConsolidateFolder} |
| **Open item in other pane** | {workspace::OpenToSide} |
| **Split pane…** | {workspace::SplitPane} |
| **Focus other pane** | {workspace::FocusOtherPane} |
| **Close pane** | {workspace::ClosePane} |
| **Back** | {workspace::Back} |
| **Forward** | {workspace::Forward} |
| **Previous scene** in this manuscript | {workspace::PreviousScene} |
| **Next scene** in this manuscript | {workspace::NextScene} |
| **Toggle binder** | {workspace::ToggleBinder} |
| **Toggle inspector** | {workspace::ToggleInspector} |
| **Toggle formatting toolbar** | {workspace::ToggleFormattingToolbar} |
| **Toggle editorial toolbar** | {workspace::ToggleEditorialToolbar} |
| **Toggle bottom panel** | {workspace::ToggleBottomPanel} |
| **Focus binder** | {workspace::FocusBinder} |
| **Focus editor** | {workspace::FocusEditor} |
| **Focus inspector** | {workspace::FocusInspector} |
| **Focus bottom panel** | {workspace::FocusBottomPanel} |
| **List spelling and grammar issues** | {workspace::ShowDiagnostics} |
| **Show history** | {workspace::ShowHistory} |
| **Next review item** | {workspace::NextReviewItem} |
| **Previous review item** | {workspace::PreviousReviewItem} |
| **Find in project** | {workspace::FindInProject} |
| **Replace in project** | {workspace::ReplaceInProject} |
| **Next search result** | {workspace::NextSearchResult} |
| **Previous search result** | {workspace::PreviousSearchResult} |
| **Open the corkboard** | {workspace::OpenCorkboard} |
| **Open the outline** | {workspace::OpenOutline} |
| **Continuous draft** | {workspace::OpenReading} |
| **Reading mode** | {workspace::ReadingMode} |
| **Open the timeline** | {workspace::OpenTimeline} |
| **Open the knowledge matrix** | {workspace::OpenKnowledge} |
| **Open the thread graph** | {workspace::OpenThreads} |
| **Open issues** | {workspace::OpenIssues} |
| **Choose story view…** | {workspace::OpenStoryView} |
| **Go to scene…** | {picker::Scenes} |
| **Go to entry…** | {picker::Entities} |
| **Go to anything…** | {picker::Everything} |
| **Go to recent…** | {picker::Recent} |
| **Go to annotation…** | {picker::Annotations} |

<!-- m7: check against implementation -->
| Command | Key |
|---|---|
| **Zoom in** | {workspace::ZoomIn} |
| **Zoom out** | {workspace::ZoomOut} |
| **Reset zoom** | {workspace::ResetZoom} |
| **Toggle focus mode** | {workspace::ToggleFocusMode} |
| **Hide all marks** | {workspace::ToggleCleanPage} |
| **Toggle typewriter scrolling** | {workspace::ToggleTypewriterScrolling} |
| **Choose theme…** | {picker::Themes} |
| **Import theme…** | {workspace::ImportTheme} |
| **Open progress** | {workspace::OpenProgress} |
| **Set session goal…** | {workspace::SetSessionGoal} |
| **Mark scene reviewed** | {workspace::FinishSceneReview} |
| **Reopen scene review** | {workspace::ReopenSceneReview} |
| **Next scene to review** | {workspace::NextSceneReview} |
| **Set daily review goal…** | {workspace::SetRevisionGoal} |

### The editor

| Command | Key |
|---|---|
| **Italic** | {scene_editor::ToggleItalic} |
| **Bold** | {scene_editor::ToggleBold} |
| **Block quote** | {scene_editor::ToggleQuote} |
| **Insert scene break** | {scene_editor::InsertSceneBreak} |
| **Go to entry under cursor** | {scene_editor::GoToEntity} |
| **Open entry under cursor to the side** | {scene_editor::GoToEntityToSide} |
| **Next spelling or grammar issue** | {scene_editor::NextDiagnostic} |
| **Previous spelling or grammar issue** | {scene_editor::PreviousDiagnostic} |
| **Fix spelling or grammar issue…** | {scene_editor::FixDiagnostic} |
| **Add word to dictionary** | {scene_editor::AddWordToDictionary} |
| **Add comment…** | {scene_editor::AddComment} |
| **Suggesting** | {workspace::Suggesting} |
| **Suggest change…** | {scene_editor::AddSuggestion} |
| **Reply to comment…** | {scene_editor::ReplyToComment} |
| **Resolve comment** | {scene_editor::ResolveComment} |
| **Accept suggestion** | {workspace::AcceptSuggestion} |
| **Reject suggestion** | {workspace::RejectSuggestion} |
| **Next comment or suggestion** | {scene_editor::NextAnnotation} |
| **Previous comment or suggestion** | {scene_editor::PreviousAnnotation} |
| **Add to Codex…** | {scene_editor::AddToCodex} |
| **Another name for…** | {scene_editor::AddAlias} |
| **Link selection to entry…** | {scene_editor::LinkSelectionToEntity} |
| **Don't link here** | {scene_editor::DontLinkHere} |
| **Remove link override** | {scene_editor::RemoveLinkOverride} |
| **Delete comment or suggestion** | {scene_editor::DeleteAnnotation} |
| **Show context menu** | {scene_editor::ShowContextMenu} |
| **Open in browser…** | {scene_editor::OpenInBrowser} |
| **Copy web address** | {scene_editor::CopyWebAddress} |
| **Edit web address…** | {scene_editor::EditWebAddress} |
| **Open bookmark source in browser…** | {workspace::OpenBookmarkSource} |
| **Copy bookmark source address** | {workspace::CopyBookmarkSource} |
| **Edit source…** | {workspace::EditBookmarkSource} |
| **Add excerpt…** | {workspace::AddExcerpt} |
| **Show excerpts** | {workspace::ShowExcerpts} |
| **Delete excerpt…** | {workspace::DeleteExcerpt} |

On a bookmark, search for “bookmark source” in the command palette or use **Edit** to open or copy the saved source even in focus mode. To follow a link in your observations instead, use **Edit › Web Links**. Check the host and browser address, then press Enter to send it to the default handler or Escape to cancel. Longhand receives no delivery confirmation. Offline, use **Copy bookmark source address** or choose **Copy web address** in the review to copy the original spelling.

In Notes or Research, put the cursor inside a web link or select part of
one link. Press Menu or Shift+F10 and choose **Copy web address**. You can
also search for “URL” in the palette. This copies the plain address, including
any private query string.

In `[Map][port]` with a definition for `port`, put the cursor in Map.
Press Shift+F10, choose **Edit web address…** and replace the prefilled
address with `https://example.test/map`. Press Enter to save this use
as an inline link. **Undo** restores the reference. To retry, reopen
the dialog. If an address is ambiguous, copy it, press Escape and
correct the link directly on the page.

Choose **Open in browser…** to review the host and full address. Press
Enter to send it to your default browser or Escape to return to the page.
Tab and Shift+Tab move between addresses and buttons. Enter activates
the focused button. Longhand never fetches titles or receives confirmation
of delivery. Offline, use **Copy web address** and paste the address later.
See [Web addresses](notes.md#web-addresses).

In a Codex entry, **Edit or view entry** ({entity_sheet::ToggleEditMode}) switches between View mode and Edit mode (`e` — and `i` in Helix and Vim — also enters Edit mode while viewing). **Go to the fields** ({entity_sheet::FocusFields}) moves to the form and **Go to the prose** ({entity_sheet::FocusProse}) to the notes; `Escape` in a field also goes back to the prose.

### The binder

| Command | Key |
|---|---|
| **Open item** | {workspace::OpenItem} |
| **Open item in other pane** | {workspace::OpenToSide} |
| **Filter binder** | {workspace::FilterBinder} |
| **Paste web address…** on a Notes or Research folder or section heading | {workspace::PasteWebAddress} |
| **Move item up** | {workspace::MoveItemUp} |
| **Move item down** | {workspace::MoveItemDown} |
| **Delete…** | {workspace::DeleteItem} |
| **Undo binder change** | {workspace::UndoBinder} |

`Up` and `Down` move (`j` and `k` in Helix and Vim), `Left` and `Right` collapse/expand or move to the parent/first child (`h` and `l`). In the filter field, `Escape` clears it and `Down` moves into the tree. See [the binder](structure.md#the-binder).

Select a Notes or Research folder in the tree and press {workspace::PasteWebAddress}. Longhand reads the clipboard on this keypress. If it contains one plain-text address, check it, type the title and press Enter to create the [web reference page](notes.md#web-reference-pages). Otherwise type the address, press Tab, type the title and press Enter. In the filter, paste inserts text.

### Corkboard, Outline and Continuous draft

**Corkboard and outline.** The arrow keys move between the cards or the cells (`h` `j` `k` `l` in Helix and Vim), `Home` and `End` go to the ends (`g g`, and `g e` or `G`), and `Page Up` and `Page Down` move by a page (also `Ctrl+U` and `Ctrl+D`). In both views, {workspace::MoveItemUp} and {workspace::MoveItemDown} move a folder or selected documents among siblings. `Delete` deletes the selection after asking. {workspace::UndoBinder} undoes the last binder change. In a text field it undoes typing. `Escape` leaves a field, and from the cards or the rows goes to the binder.

**Continuous draft.** The same keys scroll, and in the Standard keymap so does `Space`.

| Command | Key |
|---|---|
| **Open the selected card or row** | {manuscript_view::OpenSelected} |
| **Show in folder** | {manuscript_view::ShowInFolder} |
| **Show or hide unplaced documents** | {manuscript_view::ToggleUnplaced} |
| **Corkboard, outline: edit the synopsis or the cell** | {manuscript_view::EditSelected} |
| **Corkboard: edit the selected card's title** | {manuscript_view::EditTitle} |
| **Filter items on the corkboard and outline** | {manuscript_view::FilterScenes} |
| **Clear filters** | {manuscript_view::ClearFilters} |
| **Show or hide the thread legend** | {manuscript_view::ToggleThreadLegend} |
| **Toggle compact cards on the corkboard** | {manuscript_view::ToggleCompactCards} |
| **Corkboard: larger cards** | {manuscript_view::CardSizeUp} |
| **Corkboard: smaller cards** | {manuscript_view::CardSizeDown} |
| **Corkboard: cycle card color stripe** | {manuscript_view::CycleColorBy} |
| **Corkboard: switch between rows and columns** | {manuscript_view::ToggleColumnsMode} |
| **Corkboard: select all visible cards** | {manuscript_view::SelectAllCards} |
| **Outline: collapse or expand selected folder** | {manuscript_view::ToggleSectionCollapse} |
| **Outline: collapse all** | {manuscript_view::CollapseAll} |
| **Outline: expand all** | {manuscript_view::ExpandAll} |
| **Return to the parent folder** | {manuscript_view::GoToParent} |
| **Choose what to show…** | {manuscript_view::ChooseContent} |
| **Choose card details** | {manuscript_view::ChooseCardDetails} |
| **Outline columns…** | {manuscript_view::ChooseColumns} |
| **Column settings…** | {manuscript_view::ColumnOptions} |
| **Outline: sort by the selected column** | {manuscript_view::SortByColumn} |
| **Next scene in Continuous draft** | {manuscript_view::NextScene} |
| **Previous scene in Continuous draft** | {manuscript_view::PreviousScene} |
| **Edit previous scene in Continuous draft** | {workspace::EditPreviousScene} |
| **Edit next scene in Continuous draft** | {workspace::EditNextScene} |
| **Return to continuous draft** | {workspace::ContinueReading} |

See [Planning and reading](planning.md).

### The inspector

On a bookmark, press {picker::Commands}, type “add excerpt” and press Enter. Paste a passage into **Excerpt \*** or type “High tide”, press Enter and type “at noon”. Press Ctrl+Enter to save the two lines with the current source and read them in the inspector. Escape cancels before saving.

On a bookmark with saved quotations, press {picker::Commands}, type “show excerpts” and press Enter. Use Up and Down to select a passage and Enter to read it. Tab moves from the quotation to its original address. Press Escape to return to the list, then Escape again to return to your observations.

`Tab` and `Shift+Tab` move between its controls and rows, `Enter` or `Space` activates one, {inspector::PreviousTab} and {inspector::NextTab} switch scene tabs, and `Escape` returns to the editor. See [the inspector](structure.md#the-inspector).

### The bottom panel

| To | Press |
|---|---|
| Move through the list | `Up` and `Down` (`j` and `k` in Helix and Vim); `Home` and `End` (`g g`, and `g e` or `G`) |
| Open the selected row | `Enter` |
| Switch between Search and Highlights | `Left` and `Right` (`h` and `l`) |
| Back to the editor | `Escape` |

In the Search tab:

| To | Press |
|---|---|
| Move through the results | `Up` and `Down` (`j` and `k` in Helix and Vim), also in its fields |
| Open the selected match | `Enter` (in the results or the search field) |
| Replace the selected match | `Enter` in the replacement field, or {search::Replace} |
| Replace all… | {search::ReplaceAll} |
| Match case, whole word, regular expression | {search::ToggleMatchCase}, {search::ToggleWholeWord}, {search::ToggleRegex} |
| Matching case in replacements | {search::TogglePreserveCase} |
| Cycle through Manuscript, Codex, Notes, Research and all sections | {search::CycleScope} |
| Back to the editor | `Escape` |

See [Find and replace in the project](writing.md#find-and-replace-in-the-project).

### History

Press {workspace::ShowHistory} to open [History](files.md#history) in the editor area or return to the previous document.

| To | Press |
|---|---|
| Move through commits | `Up` and `Down` (`j` and `k` in Helix and Vim) |
| Switch between this document and the whole project | `s` |
| Switch between changes in the commit and comparison with now | `d` |
| Restore the selected version | {workspace::RestoreVersion} |
| Undo the selected agent task | {workspace::UndoAgentTask} |

### Events, facts, threads and views

**Timeline.** `Up` and `Down` select a row (`j` and `k`), `Home` and `End` go to the ends (`g g`, and `g e` or `G`), `Page Up` and `Page Down` move by a page (also `Ctrl+U` and `Ctrl+D` in Helix and Vim). In the Both layout, `Left` and `Right` choose the column. `Escape` goes to the binder.

| Command | Key |
|---|---|
| **Timeline: open the selected row** | {timeline_view::OpenSelected} |
| **Timeline: switch order (story, reading, both)** | {timeline_view::CycleOrder} |
| **Timeline: switch lanes (none, POV, thread)** | {timeline_view::CycleLanes} |

**Knowledge matrix.** The arrow keys move between cells (`h` `j` `k` `l` in Helix and Vim); `Left` from the first column selects the fact itself. `Ctrl+Home` and `Ctrl+End` go to the first and last fact (`g g`, and `g e` or `G`). `Escape` closes the menu.

| Command | Key |
|---|---|
| **Knowledge: set state here…** | {knowledge_view::Activate} |
| **Knowledge · Set to “Unaware”** | {knowledge_view::SetUnaware} |
| **Knowledge · Set to “Suspects”** | {knowledge_view::SetSuspects} |
| **Knowledge · Set to “Knows”** | {knowledge_view::SetKnows} |
| **Knowledge · Set to “Believes otherwise”** | {knowledge_view::SetBelievesFalse} |
| **Knowledge · Set to “Forgot”** | {knowledge_view::SetForgot} |
| **Knowledge: remove the change here** | {knowledge_view::RemoveChange} |
| **Knowledge: step back** | {knowledge_view::StepBack} |
| **Knowledge: step forward** | {knowledge_view::StepForward} |
| **Knowledge: go to the start** | {knowledge_view::FirstStep} |
| **Knowledge: go to the end** | {knowledge_view::LastStep} |
| **Knowledge: switch reading and story order** | {knowledge_view::SwitchOrder} |
| **Knowledge: open the selected fact** | {knowledge_view::OpenFact} |
| **Knowledge: open the selected character** | {knowledge_view::OpenCharacter} |

**Thread graph.** The arrow keys move between nodes (`h` `j` `k` `l` in Helix and Vim); `Home` and `End` go to the ends of the lane (`g h` and `g l` in Helix, `0` and `$` in Vim). In Scenes, zoom between Overview, Compact and Cards. In Events, choose To scale to zoom around the pointer with `Ctrl` and the wheel. `Escape` goes to the binder.

| Command | Key |
|---|---|
| **Switch between scenes and events** | {thread_graph::ToggleMode} |
| **Thread and lane actions…** | {thread_graph::LaneActions} |
| **Pin or unpin thread** | {thread_graph::PinThread} |
| **Show only this thread or show all** | {thread_graph::OnlyThread} |
| **Move thread lane up** | {thread_graph::MoveLaneUp} |
| **Move thread lane down** | {thread_graph::MoveLaneDown} |
| **Open the selected scene, event or thread** | {thread_graph::OpenSelected} |
| **Open the selected thread** | {thread_graph::OpenThread} |
| **Switch thread spacing** | {thread_graph::ToggleSpacing} |
| **Thread graph: zoom in** | {thread_graph::ZoomIn} |
| **Thread graph: zoom out** | {thread_graph::ZoomOut} |
| **Thread graph: fit to the view** | {thread_graph::ZoomFit} |

**Issues.** Use Up and Down to select feedback, or J and K in Helix and Vim.
Home and End select the first and last rows. Page Up and Page Down move eight rows.
Use {workspace::NextReviewItem} and {workspace::PreviousReviewItem} to visit open items in the last scope and order. Enter opens a source or shows details in a narrow pane. Backspace returns to the list. Delete asks before deleting an issue. Escape clears search or returns to the previous document.

| Command | Key |
|---|---|
| Accept the selected suggestion | Ctrl+Alt+A (Standard), A (Helix and Vim) |
| Reject the selected suggestion | Ctrl+Alt+X (Standard), X (Helix and Vim) |
| **Issues: open the selected item** | {issues_view::OpenSelected} |
| **Issues: switch status (open, closed, all)** | {issues_view::CycleStatus} |
| **Issues: filter by type…** | {issues_view::FilterKind} |
| **Issues: toggle the current document** | {issues_view::ToggleInScene} |

These have no key until you [give them one](#changing-keys): **Next issue passage**, **Previous issue passage**, **Report issue…**, **Add to issue…**, **Dismiss issue…**, **Resolve issue**, **Reopen issue** and **Show or hide issues in the prose**.

See [Events, facts, threads and views](story.md).

### Events, facts, threads and calendars

| Command | Key |
|---|---|
| **Go to the fields of an event, fact or thread** | {record_sheet::FocusForm} |
| **Move list item up** | {record_sheet::MoveItemUp} |
| **Move list item down** | {record_sheet::MoveItemDown} |
| **Remove list item** | {record_sheet::RemoveItem} |
| **Go to calendar error** | {calendar_editor::GoToProblem} |

In the form, `Tab` and `Shift+Tab` move between controls, `Escape` leaves a field for the form, and from the form goes to the binder. See [their forms](story.md#event-fact-and-thread-forms).

### Importing a manuscript

| Command | Key |
|---|---|
| **Import: add the chapters to the project** | {import_view::Import}, or `Enter` |
| **Import: cancel** | {import_view::Cancel} |
| **Import: go to the rules** | {import_view::FocusRules} |

`Tab` and `Shift+Tab` move between the rules and the buttons; on a focused checkbox, choice or button, `Enter` and `Space` work it, and `Up` and `Down` change the chapter rule. Otherwise `Up` and `Down` scroll the result (`j` and `k` in Helix and Vim), `Page Up` and `Page Down` by a screen (`Ctrl+D` and `Ctrl+U`), `Home` and `End` to the ends (`g g`, and `g e` or `G`). In the pattern, `Escape` leaves the field. See [Importing a manuscript](export.md#importing-a-manuscript).

### The manual

See [Getting help](getting-started.md#getting-help).

### Settings

See [Keys in Settings](settings.md#keys-in-settings). Project settings use the
same keys; Escape with no search closes them. On the Key bindings page,
Down goes from the filter to the commands, Up and Down move between them,
Enter asks for new keys for the selected one, and Escape clears the filter, then
goes back; while recorded keys wait, Enter saves them and Escape doesn't.
