# Getting started

Longhand is a desktop application for writing a novel. You write scenes, arrange them into chapters, and keep a Codex of characters, places and everything else your book needs. AI agents can help maintain the Codex, but they never change your prose: they leave notes and suggestions that you accept or reject.

A few ideas run through the whole app:

- **Your project folder.** Longhand adds `.longhand` to the folder name. A book called *Harbour* lives in `Harbour.longhand`.
- **Your files are the book.** Scenes, Codex entries, events and notes are plain text files (HTML, Markdown and TOML) that any text editor can open. Nothing important lives only inside Longhand. See [Files and version control](files.md).
- **History is automatic.** Every project is a git repository, and Longhand commits your work for you. You don't need to know git is there.
- **Agents assist, you decide.** See [Agents](agents.md).
- **The keyboard comes first.** Everything you do often has a key, and you can choose Standard, Helix or Vim keys. See [Keyboard](keyboard.md).

## Creating or opening a project
<!-- keywords: new novel, new book, start a book, new project, quick start, start writing, customize project, import a manuscript, open folder, recent projects -->

On the welcome screen, choose how to start your project.

- On the welcome screen, press `Enter` or choose **Start writing…** to name your novel. Longhand selects an unused title. Click **Save folder** to choose another folder, or use the default from **Settings › Startup › Default project folder**. Choose **Create project** to open the first scene.
- **Customize project…** (**File › New Project…**, {longhand::NewProject}) lets you choose a name, folder and structure, from a short story to a series. You can also set up front and back matter, genre, world and Codex types. Choose **Create project** at any step. The preset adds starter folders and documents. You can change their [roles](structure.md#levels) and rearrange them in the binder.
- **Import…** opens a list of formats. Choose **Scrivener project (.scriv)** to [import a project](export.md#importing-a-scrivener-project), or choose Word, OpenDocument, Rich Text, Markdown or plain text to [preview a manuscript](export.md#importing-a-manuscript).
- **Choose theme…** previews colors as you move through the list. Press `Enter` to keep a theme or `Escape` to cancel.

In **Customize project…**, press `Tab` or `Shift+Tab` to move between
controls. Use the arrow keys to select a structure or genre and `Space`
to switch between **Real world** and **Another world**.

On the **Codex** step, check the categories you want to see in the
binder while empty and the subtypes you want to create. Changing the
genre or world updates the suggestions. Longhand keeps the subtypes
you added and remembers your checkbox choices if a suggestion returns.

Inside the project, start typing. Click **Manuscript** in the binder to open **Corkboard**, **Outline**, **Threads** or [Draft](planning.md#draft). To add details, click the strip on the right or press {workspace::FocusInspector}. To see comments, links and spelling marks, toggle [Hide all marks](writing.md#hide-all-marks) with {workspace::ToggleCleanPage}. You can edit your Codex types and fields at any time in **Project settings › Schemas**.

Under **Open** you can return to an existing novel or try the sample.

- **Open project…** ({longhand::OpenProject}) lets you choose the whole `.longhand` folder. If your file manager shows the files inside, you can also [set up Longhand](export.md#opening-archives-with-a-double-click) and double-click `longhand.toml`.
- **Open project archive…** ({longhand::OpenArchive}) asks for a `.longhand.zip` file, a whole project in one file, and unpacks it into a folder (see [Project archives](export.md#project-archives)).
- **Open the sample novel** ({longhand::OpenSampleNovel}) opens [a novel under way](#the-sample-novel), to look around in.

In the middle are the projects you opened last, most recent first, each with its title, its words, when you had it open last and where it is. Click one to open it, or reach it with `Tab` and press `Enter`. **Clear list** empties the list; the projects stay where they are. The same list is in **File › Open Recent**, and **Open recent project…** ({longhand::OpenRecent}) shows it in a picker. Longhand keeps the last ten, and forgets a folder that has been moved or deleted.

On the right are links to this manual, the keyboard reference, every command and Settings, with their keys. At the bottom, untick **Show this screen when Longhand starts** to have Longhand open your last project instead (the same as [**When Longhand starts**](settings.md#startup) in Settings).

Inside a project, **File › Import › Document…** adds material at the selected location in the manuscript, Notes or Research. To import into a new novel, choose **File › Close Project** ({longhand::CloseProject}) first. This saves your work and goes back to the welcome screen. The [command palette](keyboard.md#the-command-palette) works there too.

You can also start Longhand on a project from a terminal, giving the folder, its `longhand.toml` file or a `.longhand.zip` archive:

```
longhand path/to/MyNovel.longhand
```

When you return to a novel, Longhand opens the item you had open, with the cursor where you left it, unless you choose something else in [Startup](settings.md#startup).

## The sample novel
<!-- keywords: example, demo, tutorial, tour, try out, Harbour, reset sample -->

To see what a novel looks like in Longhand before you have one of your own, choose **Open the sample novel** on the welcome screen or in the **Help** menu. It opens "Harbour" with eight scenes in four chapters, characters and places, a timeline in a calendar of its own, threads, facts and issues, comments and suggestions, and some weeks of writing sessions.

Open *The Passenger List* and choose **Edit → Related notes or research…**. Press Enter on the register entry to see who guaranteed Mara’s fare. Turn to page two for a clue to *The Counterfoil*. Open *Ideas* under **Notes** for the register, a pilot’s guide, the ferry bells and a short view of the quay.

Try commands and edit the sample freely. Longhand keeps your changes between visits. To start over, run **Reset sample novel…** from the [command palette](keyboard.md#the-command-palette). Resetting permanently deletes your changes and the sample’s history. Your other projects are unaffected.

## The window
<!-- keywords: layout, panes, sidebar, interface -->

The project window has five parts:

- **The binder**, on the left, switched between three tabs: **Manuscript** (your parts, chapters and scenes), **Codex** (entries grouped by type, plus **Timeline**, **Knowledge Matrix** and **Calendars**), and **Notes** (your [notes](notes.md) and research). Typing in **Filter** searches across all three. Use **+** on a row to add to it, or **+** beside **Filter** on the **Manuscript** tab to [choose a folder](structure.md#adding-from-the-binder). Drag rows to rearrange them. See [the binder](structure.md#the-binder).
- **The editor area**, in the middle: the open scene, Codex entry, story view, event, fact or thread. What you write is on [a page](appearance.md#the-page), with the desk around it. See [Writing](writing.md).
- **The inspector** on the right shows details of the current scene or item. Open [Review](structure.md#the-inspector) there to see the scene’s comments, suggestions and issues.
- **Issues** under **Editorial** in the binder opens [feedback across the project](story.md#issues). The bottom panel holds **Search** and **Highlights**.
- **The status bar**, along the bottom. Choose [History](files.md#history) here to compare versions in the editor area.

Each panel can be shown, hidden and focused from the keyboard:

| Panel | Show or hide | Focus |
|---|---|---|
| Binder | {workspace::ToggleBinder} | {workspace::FocusBinder} |
| Editor | | {workspace::FocusEditor} |
| Inspector | {workspace::ToggleInspector} | {workspace::FocusInspector} |
| Bottom panel | {workspace::ToggleBottomPanel} | {workspace::FocusBottomPanel} |

To hide the binder or inspector, click the button at the top next to the editor, or drag the panel's edge until it closes. Click the narrow strip at the edge of the window to bring the panel back. See [Panels](appearance.md#panels).

Longhand remembers which panels were shown, and their sizes, the next time you open the project.

When you show or hide a sidebar, both panes and their controls move with
it. Search and Highlights span the two panes. With reduced motion the
layout changes immediately.

### Two documents side by side
<!-- keywords: split view, splits, two panes, second pane, beside, tabs, look up a character while writing -->

Choose **Split pane** above your first scene. Pick **Corkboard** or **Outline** to open it on the right, with the scene still on the left. **Choose document…** searches by name. You can also use **View › Split Pane…**.

On the corkboard, double-click a chapter to see its documents. Press
`Backspace` to return to the chapter card. Drag it to the left or right
half of another chapter card to place it before or after that chapter.
Choose **Project** in the breadcrumbs, then switch to Outline and choose
**Expand all** to see the whole tree.

You can open a particular item directly in the other pane.

- Right-click the item in the binder and choose **Open in right pane** or **Open in left pane**. Cancelling leaves the current page in place.
- Press {workspace::OpenToSide} on a binder row. If you're previewing the item with the arrow keys, the previous page comes back beside it. On the current document you can choose what to put beside it.
- Press {picker::PickToSide} instead of `Enter` in a [picker](keyboard.md#pickers), such as **Go to anything…**.
- With the cursor on a name in your prose, press {scene_editor::GoToEntityToSide}, or hold `Ctrl` as you click its card.

The pane you are in leads: the binder, the inspector and the status bar are about its document, and whatever you open next opens there. The title of the other one is muted. Go to the other pane with a click or {workspace::FocusOtherPane}, and drag the line between them to give one more room. {workspace::ClosePane}, or the **×** beside a title, closes a pane; its document stays as you left it.

A document is open in one pane at a time, so opening it again takes you to its pane. In a narrow window, click either title to switch. **Show side by side** temporarily folds the sidebars away when that makes room for both documents. Widen the window or click a sidebar to bring it back. [Focus mode](appearance.md#focus-mode) shows only the active document. Longhand remembers both documents when you reopen the project.

### Back and forward
<!-- keywords: go back, return, previous, history, navigation, mouse buttons, where was I -->

After following a name, a search result or an issue, use the left arrow above the page to go back to where you were, with the cursor at the same place. Use the right arrow to go forward again. Hover over either arrow to see its shortcut.

You can also use {workspace::Back} and {workspace::Forward}, the side buttons of a mouse, or **Back** and **Forward** in the **Go** menu. Each pane has its own history.

On the welcome screen, use the mouse’s side buttons to go back and forward through the manual. If you opened the manual from Settings, Back goes through the pages you visited before returning to Settings.

Only places you have been in count: those where you typed, clicked or moved the cursor. Scenes you only looked at while moving through the binder are skipped.

### The menu bar

Along the top of the window are the menus: **File**, **Edit**, **Format**, **View**, **Go**, **Story** and **Help** (on the welcome screen, only File, View and Help). Every item is a command you can also run from the [command palette](keyboard.md#the-command-palette), and each shows its key in your keymap, so the menus are a way to learn the keys too.

An item is greyed out when it can't apply where you were before you opened the menu: **Bold** with no scene open, **Undo** when no text has the keyboard. The item runs there, as its key would.

From the keyboard:

- {longhand::FocusMenuBar}, or `Alt` pressed and released on its own, opens the File menu (and closes the open menu); this works in every keymap.
- `Left` and `Right` move between menus, `Up` and `Down` through the items, `Enter` runs one, and `Escape` closes the menu and returns the keyboard where it was.
- In the Standard keymap, `Alt` and a menu's letter opens that menu: `Alt+F` for File, `Alt+O` for Format. The letters are underlined while you hold `Alt`, and while a menu you opened from the keyboard is open. The Helix and Vim keymaps leave `Alt` and a letter free for your own bindings, so the letters aren't underlined there.

### The status bar
<!-- keywords: bottom bar, footer, word count display -->

From left to right, the status bar shows:

- in the Helix and Vim keymaps, the editing mode (`NORMAL`, `INSERT`, `SELECT` or `VISUAL`) and any count or command you are typing;
- the word count of the open scene or folder (with selection count when highlighted; hover for the breakdown and reading time, click to open [Progress](goals.md#the-progress-view));
- today's words against your [daily goal](goals.md#writing-sessions) or your [review goal](goals.md#review-progress), and the session count;
- messages, such as why a command couldn't run;
- warnings: files in the project Longhand couldn't read, mistakes in `config.toml` or your keymap, and large files it didn't commit (click one for the list);
- the number of spelling and grammar results in the open scene (click to show them in Issues);
- the latest commit;
- the [zoom](appearance.md#zoom), when it isn't 100% (click to go back to 100%);
- whether your work is saved.

## Saving and history
<!-- keywords: autosave, backup, lost work, recover, crash -->

You never need to save. Longhand writes a scene to disk a moment after you stop typing, and when you open something else or quit. {workspace::Save} saves at once if you want to be sure.

Longhand also commits your work to the project's history after a few minutes without edits, when you quit, and whenever you ask with **Checkpoint…** ({workspace::Checkpoint}). See [version control](files.md#version-control).

If a file you are editing changes on disk while you have unsaved edits in Longhand (an agent or another editor changed it), the status bar says **Changed on disk** and offers **Reload from disk** or **Keep mine**. Saving waits until you choose.

If your edits can't be saved (you haven't chosen yet, the disk is full, a calendar has a mistake in it), Longhand asks before dropping them: when you open something else, delete the document, open or close a project, close the window or quit. **Discard edits** goes on without them; cancel to stay and keep them.

## Getting help
<!-- keywords: documentation, docs, how do i, search help, f1 -->

This manual is built into Longhand.

- **Help for the focused panel** ({workspace::Help}) opens the manual at the section about where you are: in the binder, the binder's section; in a scene, the chapter on writing; in the timeline, the timeline's section; in a picker, the section on pickers.
- **Search the manual…** ({picker::Manual}) lists every section of the manual as *chapter › heading*. Type to filter: it matches headings first, then other words a section is known by (search "typeface" or "preferences" and the right section turns up), then the text under them. Enter opens the manual there.
- **Open the manual**, from the [command palette](keyboard.md#the-command-palette), opens it where you last left it.
- **Keyboard reference** ({workspace::KeyboardReference}) opens the [Keyboard](keyboard.md) chapter, with every key in your keymap.
- **About Longhand** ({longhand::About}), in the Help menu, shows the version and the commit it was built from, the license, and links to this manual and the source code.

The **Help** menu has all of these.

The manual opens in the editor area, like a scene, with a search bar on the left side of the header and the list of chapters beside the page. In a narrow pane, use **Chapters** to choose a chapter or a section in the current chapter. Typing in **Search manual** searches every chapter by heading, keyword, and body text; press `Enter` or click a result to open it. On the welcome screen, before a project is open, it works the same and takes the place of the welcome screen; **Back to the welcome screen**, above it, or {longhand::CloseManual} returns. Opened from [Settings](settings.md) there, it returns to Settings instead. Click a chapter to read it. Links between chapters and to sections work as on a web page. Keys in the manual are shown as they are in the keymap you use, so if you change your keymap the manual changes with it; a command with no key says "not bound".

While the manual has the keyboard:

| To | Press |
|---|---|
| Scroll down or up | {manual::ScrollDown} / {manual::ScrollUp} |
| Scroll by a page | {manual::PageDown} / {manual::PageUp} |
| Go to the top or the bottom | {manual::Top} / {manual::Bottom} |
| Read the next or previous chapter | {manual::NextChapter} / {manual::PreviousChapter} |
| Go back after following a link, or forward again | {manual::Back} / {manual::Forward} |
| Search across the manual | {manual::Find} |
| Move to the next or previous search result | {manual::FindNext} / {manual::FindPrevious} |

`Escape` clears the search field and returns focus to the page; pressed again, it goes back to the binder (on the welcome screen, back to the welcome screen).

**Empty places.** Where there is nothing yet (a view with no events, an inspector section with no comments), Longhand says what the place is for, with buttons that start it. **Learn more** opens this manual at the section about it.

**Tooltips.** Hover over a button or control to see what it does. When it runs a command, the tooltip shows the command's key in your keymap. On a control that is greyed out, it says why.
