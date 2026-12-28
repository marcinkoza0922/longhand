# Menus

The menu bar (milestone 11) makes every command findable without knowing its
key first: each item shows its binding in the active keymap, so the menus
teach the keys.

[Milestone 30](../improvements/binder-and-menus.md) covers panel focus and commands
that require highlighted prose.

## The menu bar

- One definition, as GPUI menus (`cx.set_menus`). On Linux and Windows GPUI
  Kit's `AppMenuBar` draws it in the window, under the title; on macOS the
  same menus become the native ones.
- **Items are commands.** An item runs a command (a GPUI action), the same
  one the palette lists and a keymap binds. Nothing is reachable only from a
  menu.
- **Keys** come from `keys.rs`, the helper tooltips and the manual use, so
  they agree everywhere and follow the active keymap: chords
  (`Ctrl+Alt+V T`), modal keys (`Space v t` in Helix), "last binding wins".
  GPUI Kit's `PopupMenu` asks GPUI for the highest-precedence binding
  instead, which can disagree, so its key lookup gets a hook in a vendored
  `gpui-component` (see `AGENTS.md`). The menus are rebuilt when the preset
  changes or keymaps are reloaded.
- **Disabled items.** An item is greyed out when no handler for its command
  is on the dispatch path of whatever had the keyboard before the menu
  opened (Bold with no scene open). The menu dispatches there, not to
  itself. The popup restores focus once on dismissal. A command that hides
  a focused panel can then move focus to the document or empty workspace.
- **Selection.** Add Comment requires a passage in the active scene.
  Suggest Change also works at the caret. In a Codex entry, both commands
  can target selected text, a field or the whole entry. Move Selection to Cuts and Send Selection to Notes
  check for nonblank prose. The menu keeps the state it borrowed from
  the editor. The command checks the live passage again when it runs.
- **Keyboard.** `F10`, or Alt pressed and released alone, moves the keyboard
  to the menu bar in every preset. Left and Right move between menus, Up and
  Down through items, Enter runs one, Escape goes back. In the Standard
  preset only, `Alt+` a menu's underlined letter opens it (`Alt+F` for
  File), because Helix and Vim keymaps may bind Alt-letters. As on
  Windows, the letters are underlined only while Alt is held (without
  Ctrl or the platform key) or while a menu opened from the keyboard is
  open; at rest the menu bar is plain.
- **The welcome screen** has File (Customize New Project…, Open Project, Open Recent,
  Open Archive, Import Manuscript or Scrivener Project, Settings, Quit), View
  (Color Theme, Keymap) and Help.

## The menus

Seven top-level menus (`File`, `Edit`, `Format`, `View`, `Go`, `Story`, `Help`)
with no duplicate commands across menus. View-specific micro-toggles live in
their views and the command palette rather than the global menu bar. Keys
shown are Standard's.

**File.** Customize New Project… (`Ctrl+Shift+N`), Open Project… (`Ctrl+O`), Open
Recent ▸, Open Archive…, Close Project · New Scene (`Ctrl+N`), New Chapter
(`Ctrl+Alt+N`; named after the novel's lowest level), New Section…, New in
Notes ▸ Note…, Note from Template…, Folder… · Save (`Ctrl+S`), Version
Control ▸ Checkpoint… (`Ctrl+Alt+S`), History (`Ctrl+Shift+H`), Save
Snapshot…, Snapshots and Backups…, Restore Version…, Check for Changes,
Push, Large Files… · Import ▸ Manuscript…, Compare Returned Draft…,
Scrivener Project…, Theme… · Add Research… · Export ▸ Manuscript…
(`Ctrl+Shift+X`), Project Archive… · Settings… (`Ctrl+,`), Project
Settings… (`Ctrl+K ,`), Quit (`Ctrl+Q`).

**Edit › Web Links** offers **Open in browser…**, **Copy web address** and **Edit web address…** for a single caret or
selection inside a link in an editable Notes or Research body.
Opening requires confirmation of the serialized destination in a dialog.

**Edit** also offers **Open bookmark source in browser…** and **Copy
bookmark source address** for the active bookmark. **Edit source…** in
**Edit** and **More** opens the current source details. The source row and
**More** use the same destination review and original spelling for copy.

**Edit.** Undo, Redo, Undo Binder Change, Cut, Copy, Paste (`Ctrl+V`), Paste as
Plain Text (`Ctrl+Shift+V`), Select All · Find (`Ctrl+F`), Find in Project
(`Ctrl+Shift+F`), Replace in Project · Quick Note… (`Ctrl+Shift+J`), Next Time ▸
Leave a Reminder… (`Ctrl+K J`), Jump to Reminder, Dismiss Reminder · Send
Selection to Notes · Split File, Merge with Previous File…, Merge with Next File…, Move Selection
to Cuts, Scene Cuts… (`Ctrl+K C`, enabled when the scene has cuts) · Rename
(`F2`), Move to… (`Ctrl+Shift+M`), Delete….

**Format.** Text formatting only: Bold (`Ctrl+B`), Italic (`Ctrl+I`),
Underline, Strikethrough, Small caps, Style…, Characters ▸, Paragraph ▸,
Clear formatting, Use Theme Colors on Screen · Quote (`Ctrl+Alt+Q`), Scene Break (`Ctrl+Shift+Enter`).

**View.** Binder (`Ctrl+Alt+B`), Inspector (`Ctrl+Alt+I`), Bottom Panel
(`Ctrl+Alt+J`), Navigation Controls, Toolbars (Formatting Toolbar, Editorial Toolbar) · Split Pane…, Open Item in Other Pane, Close Pane
(`Ctrl+W`, enabled when two panes are shown) · Corkboard (`Ctrl+Alt+V C`), Outline (`Ctrl+Alt+V O`), Threads
(`Ctrl+Alt+V G`), Continuous Draft (`Ctrl+Alt+V R`) · Timeline
(`Ctrl+Alt+V T`), Knowledge Matrix (`Ctrl+Alt+V K`), Progress (`Ctrl+Alt+V P`), History (`Ctrl+Shift+H`) · Focus
Mode (`Ctrl+Alt+Z`),
Reading Mode, Typewriter Scrolling (panels, modes and typewriter scrolling
are checked while active), Marks ▸ Hide All Marks (`Ctrl+Alt+H`),
Entry Links, Comments, Suggestions, Issues, Previous Edits, Spelling and
Grammar, Zoom ▸ Zoom In (`Ctrl+=`), Zoom Out (`Ctrl+-`), Reset Zoom
(`Ctrl+0`) · Color Theme… (`Ctrl+K Ctrl+T`), Keymap ▸ Standard, Helix, Vim
(checked: the active one).

**Go.** Back (`Alt+Left`), Forward (`Alt+Right`), Previous Scene, Next Scene
· Go to Top, Page Up, Page Down, Go to Bottom
· Open Command Palette (`Ctrl+Shift+P`), Scene… (`Ctrl+P`), Entry…
(`Ctrl+Shift+E`), Anything… (`Ctrl+T`), Recent (`Ctrl+R`), Annotations…
(`Ctrl+Shift+O`) · Go to Codex Entry (`F12`, enabled when the cursor is on a
linked name), Next and Previous Review Item (`F7`, `Shift+F7`) · Focus Binder,
Editor, Other Pane (`F6`), Inspector, Bottom Panel (`Ctrl+1`–`Ctrl+4`).

**Navigation Controls** is checked by default and applies to both panes.
Focus mode hides the buttons temporarily. The four scroll commands in **Go**
remain available in document panes when the buttons are hidden.

**Story.** New Codex Entry… (`Ctrl+Alt+E`), Link to Entry…
(`Ctrl+Alt+K`), Unlink Entry (`Ctrl+Alt+Shift+K`, enabled when the cursor is
on a linked name) · Mark Up to Date ·
Highlight (`Ctrl+H`), Highlight Color…, Add Comment… (`Ctrl+Alt+M`),
Suggesting (checked in the active editor), Suggest Change…
(`Ctrl+Alt+Shift+M`) · Issues (`Ctrl+Shift+R`), Report Issue…, Add to Issue…,
Scene Review ▸ (Mark Scene Reviewed, Reopen Scene Review, Next Scene to Review) ·
Manuscript ▸ (Exclude / Include in Draft, Collation Hint…, Convert to Folder, Combine Folder into One File… ·
Explore Manuscript Datasets…), Agent ▸ (Approve Agent Item (`Ctrl+Alt+Enter`), Undo Agent Task…, Open Agent,
Choose Agent… · Agent Instructions…).

Decide issues and suggestions in **Issues** beside the selected feedback.
**Manuscript Fields…** and **Manage Schemas…** open the corresponding
sections of Manuscript Settings from the binder context menus. All these
commands remain in the palette.

**Help.** Manual (`F1`), Search Manual (`Shift+F1`), Keyboard Reference
(the manual's Keyboard chapter) · Open the Sample Novel · About Longhand.

Replace in Project opens the same Search tab as Find in Project, with the
replace field focused. It has no key of its own in Standard (`Ctrl+Shift+H`,
the usual one, is History's): in the tab, `Tab` reaches the replace field
([Find and replace](../editor/find-replace.md)).

Settings and Novel Settings are separate items on purpose: the writer's
own [Settings](settings.md) apply to every novel; [Novel settings](novel-settings.md)
are this novel's, and also open from the gear beside its title in the
binder. Version Control Settings… isn't in a menu: it is the Version
control page of Novel settings, and the command opens it there.

Revise had fifteen items on four subjects until milestone 19: revision
passes, the bottom panel's tabs, agents' proposals and git. Git went to File,
where Checkpoint already was, and what comes in sets (a pass's commands, a
proposal's, a finding's) into submenus.

Settled while building it:

- **The table** is `crates/longhand/src/menus/table.rs`: one line per item,
  naming its command (`cmd` for one that needs a project, `app` for one the
  welcome screen shows too). A test checks every name is a command the
  palette lists (or one of the text box's `input::` commands).
- **The hook** in the vendored `gpui-component` is
  `menu::set_key_labels`, used by every `PopupMenu`, so context menus show
  `keys.rs` keys too. The same vendoring greys out items when a menu-bar
  menu opens (`window.is_action_available_in` on the focus it took over),
  adds `AppMenuBar::open`/`close`, and underlines the letter after `&` in
  a menu's name (`&File`, `F&ormat`) while `AppMenuBar::set_alt_held` says
  Alt is held or a menu opened with `open` is open; the names carry the
  `&` only in the Standard preset, and never in the native macOS menus.
- **A menu is as tall as it needs to be** (milestone 18), up to the window's
  edge, and the menu bar's stay below the bar. One that doesn't fit scrolls,
  and fades at the edge where it goes on, with a chevron. Before, any menu
  of more than 20 items scrolled at half the window's height, and File was
  cut off after Export with nothing to say so. The keyboard's item is kept
  clear of the fade. A test opens every menu at the default window size and
  checks that none scrolls.
- **F10 and Alt alone open File** with its first item selected; Left and
  Right select the first item of the menu they move to. Pressed again,
  they close it. Mnemonics are `Alt+F`, `E`, `O` (Format), `V`, `G`, `S`,
  `R`, `H`, bound in the `Longhand` context after the Standard file, so a
  writer's `keymap.toml` can unbind them.
- **Help › Manual** runs `workspace::Help` (F1: the section for where the
  keyboard was). Keyboard Reference is a command of its own,
  `workspace::KeyboardReference`. The manual opens on the welcome screen
  too, in place of the welcome content ([Help](help.md)), so the welcome
  screen's Help menu has all its items, and its palette lists the
  manual's commands.
- **Open Recent** is also a palette command (`longhand::OpenRecent`), a
  picker over the same list; its items run `longhand::OpenRecentProject`,
  which takes the path and so isn't listed. The list is
  `~/.local/state/longhand/recent.toml`: each project's path, title, words
  and when it was open last.
- **The commit** in About comes from `build.rs` (`git rev-parse`), when
  built from a checkout.

## Smaller additions

- **Open agent** and its **Choose agent…** arrow sit just before Panel.
  Both are also in **Story › Agent** and the palette. See
  [Open an external agent](../agents/launch.md).

- **Open Recent and Close Project.** The app keeps the last ten projects
  opened, most recent first, in its state (`~/.local/state`), dropping
  folders that are gone. Open Recent lists them, and the welcome screen
  shows them too. Close Project saves, then shows the
  welcome screen in the same window.
- **About Longhand**: a small dialog with the version, the commit, the
  license and links to the manual and the source.
- **The welcome screen** links to the manual, every command and Settings,
  with the active keymap's keys ([UI](README.md#the-welcome-screen)).
- **The status bar is clickable.** The word count opens Progress.
  The **Spelling and grammar** count (`Ctrl+Shift+D`) opens **Issues**
  filtered to checks for the current scene or Codex entry.
  A keymap or config problem opens a list of the problems (a click on
  one opens Settings at the setting, for config problems).
  Built: keymap and `config.toml` problems, which only went to the
  terminal before, are counted ("2 config problems"); the count opens a
  Problems dialog listing each with its file, with Reload keymaps. The
  "file problems" count (project files that can't be read) opens the same
  dialog, so it no longer says "see terminal". Opening Settings at the
  setting waits for the Settings page.
- **A context menu in the editor**, on right-click and on the Menu key:
  the fixes for the diagnostic under the cursor, then annotations, followed by a separate Codex group with
  [Add to Codex and Another name for](../editor/entity-links.md#from-the-prose-to-the-codex)
  (milestone 20), Link to Entry, Don't Link Here, Go to Entry, then a separate web link group on page links, then Cut, Copy,
  Paste, and [Split File](../editor/split-and-merge.md) (milestone 21).
  Items that don't apply where the cursor is are left out.
  Built: `scene_editor::ShowContextMenu` (Menu and Shift+F10 in Standard)
  opens it below the cursor; a right-click goes through the text box's
  own custom-menu hook (`Editor::context_menu`), so nothing was vendored.
  A misspelling adds "Add “word” to dictionary" after its fixes; a fix
  is a `no_json` action that isn't a command. GPUI Kit's `NativeMenu` is
  the system menu on macOS and Windows, a drawn popup on Linux.
