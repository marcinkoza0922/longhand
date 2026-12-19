# UI

- [Views](views/README.md): corkboard, outline and the story views; the binder, inspector and Review for story records; findings.
- [The binder with the pointer](binder.md): "+" on what can hold something, and drag and drop (milestone 18, done).
- [Two panes side by side](side-by-side.md): what each has, the one that leads, ways in and out (milestone 21, done).
- [Back and Forward](back-and-forward.md): the places the writer was in (milestone 21, done).
- [Keymaps](keymaps.md): the Standard, Helix and Vim presets, prose motions, pickers, the command palette, and the key binding editor (milestone 12, done).
- [Themes](themes.md): the theme format, bundled collections, licenses, the semantic palette, prose typography.
- [Help](help.md): the in-app manual, F1, tooltips, keywords for search.
- [Menus](menus.md): the menu bar, Open Recent, Close Project, the editor's context menu, the clickable status bar.
- [Settings](settings.md): the writer's settings page (`config.toml`), with fuzzy search over names and keywords.
- [Project settings](novel-settings.md): the novel's settings (`longhand.toml`), a dialog opened from the gear beside its title.
- [Page and panels](page-and-panels.md): the writing area as a sheet on a desk, its theme colors, and collapsible sidebars with rails (milestone 13, done).

## Layout

An IDE-style dock layout (using GPUI Kit docks). Every panel can be toggled
from the keyboard. The writing area is a sheet on a desk, and the panels
have collapse buttons and rails ([Page and
panels](page-and-panels.md)). The [Writing and Reviewing layouts](../improvements/layouts.md)
remember different panels, marks, line length and spacing for each novel.

- **Left: Binder.** The structure tree (parts, chapters, scenes), the Codex
  grouped by type, notes and research. Filter-as-you-type. Rows have a
  "+" and can be [dragged](binder.md).
- **Center: The editor area.** Scenes, entity sheets, the
  [manuscript](views/manuscript.md) as a whole, and the timeline, knowledge
  and thread views, one at a time or [two side by
  side](side-by-side.md).
- **Right: Inspector.** Context for the current item, toggled with
  `Ctrl+Alt+I`, focused with `Ctrl+3`, and [out of the
  way](page-and-panels.md#where-there-is-nothing-to-inspect) where there is
  nothing to inspect. For a scene, three tabs separate its tasks (switched
  with `Ctrl+PageUp`/`Ctrl+PageDown` and remembered per layout): **Details**
  ([its form](#the-scenes-form) and collapsible custom **Fields**), **Story**
  (relevance-filtered Continuity, entities mentioned grouped by top-level
  type, ambiguous names, events shown, and derived items collapsed unless
  stale), and **Notes** (orphaned annotations, findings, comments and
  suggestions, revision marks and closed notes). For an entity or story
  record: whether it is stale, the scenes that mention it in reading order,
  and what refers to it, capped per section/group with an inline filter when
  long. Section collapse choices are kept in `ui.toml`.
- **Bottom: Review, Spelling and grammar, History and Search.** Proposals,
  suggestions, Harper diagnostics, agent activity, git history and Find in
  Project.
  In milestone 5 the bottom panel has two tabs. **Review** lists open
  proposals (author, record, note; the diff below the selected one; Accept,
  Reject), then open suggestions and comments not written by the writer,
  across all scenes in reading order. Opening the passage offers Reply and
  Resolve for comments, Apply and Reject for suggestions. **Spelling and
  grammar** lists the open scene's diagnostics; activating one moves the cursor
  there. The status bar counts open proposals. Milestone 9 adds a third
  tab, **History** ([Version control in the app](../version-control/milestone-9.md#history)),
  and milestone 11 a fourth, **Search** ([Find and replace](../editor/find-replace.md)).
  - The panel sits under the editor (between binder and inspector),
    resizable, hidden at first; whether it's shown and its tab are kept
    in UI state. A proposal row shows the record, its type, the author
    and note, and "changed since" or "deleted"; the selected one's
    details and diff are beside the list, with Accept and Reject. Notes
    include Harper's suggestions. Activating a proposal opens its record
    and keeps the keyboard in the panel.
  - Accepting saves the record first if it's open with unsaved edits (and
    refuses, saying why, if it can't be saved), then asks if the record
    differs from the proposal's base. The open sheet or type is reloaded.
  - The diff (`longhand_core::diff`): fields in the new file's order (the
    removed ones last), values written on one line (lists as `a, b`),
    compared as values, so reformatting isn't a change; `provenance` is
    left out, since accepting keeps it. Lines with two of context, the
    rest counted ("7 unchanged lines"); words inside a changed line are
    marked when the old and new line share at least 30% of their words.
    Removed and added text have red and green backgrounds and `−`/`+`/`~`
    markers; changed words are underlined too.
  - Keys: `Ctrl+Alt+J` toggles the panel, `Ctrl+4` focuses it,
    `Ctrl+Shift+R` opens Review and `Ctrl+Shift+D` Spelling and grammar (`leader r`
    and `leader d` in Helix and Vim), `F7`/`Shift+F7` (`]r`/`[r`) go to the
    next and previous item to review (a note opens in its scene; a
    proposal is selected in the panel). In the panel: Up/Down (`j`/`k`),
    Enter, Left/Right (`h`/`l`) switch tabs, Escape back to the editor;
    Accept and Reject are `Ctrl+Alt+A`/`Ctrl+Alt+X` (as Apply and Reject
    for a suggestion), `a`/`x` in Helix and Vim.

## The scene's form

Title, Status, POV and Synopsis are always shown. Goal, Time and Threads are
behind **More** (milestone 19).

- **Each is shown without More once any scene of the novel uses it**, so a
  writer who dates their scenes has Time on the new ones too. A scene also
  uses Time and Threads through the events it shows. With all three in use
  there is no More.
- A field that is shown stays while its scene does, even when emptied.
- Goal and Time validate while typing. Enter, Save and leaving the
  field apply a valid value to the scene being edited. Background saves
  leave the draft alone. Escape cancels. Leaving an invalid field
  restores the previous value with an explanation.
- More stays open from scene to scene until **Less**, and is kept in the UI
  state (`show_more_fields`).
- The scene's words against its goal are under Goal ("1,200 of 2,500
  (48%)", over a bar), when it has one.

## Empty places

An empty view gives the next useful step or says what is missing. Keep
the message to a sentence or two and let the heading supply the context.
Offer up to two relevant actions and **Learn more**, which opens the
manual. Keep filenames out of these messages.

- It is one component, `crates/longhand/src/empty_state.rs`, with every
  text in one table. The story views, the bottom panel's tabs, the
  inspector's sections, Progress's list of sessions and the editor area with nothing
  open use it, at three sizes.
- A button runs a command, so its tooltip teaches the key. A place the
  writer can't fill (Review, which agents do) has only the link.
- **The timeline** shows guidance above the Undated list while nothing is
  dated. It points to **Time** in the inspector and **More** if the field is hidden.
- Tests check that each button names a command and each link a section.

## One word per thing

The app, its messages and the manual say (milestone 19):

| Word | Instead of |
|---|---|
| entry | entity, sheet |
| type | entity type |
| event, fact, thread, by name | record |
| Mark reviewed | Mark confirmed |
| Spelling and grammar | Diagnostics |

- **Style sheet** is the writer's [editorial document](../improvements/editorial-guidelines.md) for spellings and conventions. An item in the Codex is still an entry.
- For several possible kinds, use a name that fits the action (“The
  original was deleted” in a proposal) or list the kinds.
- The old words are search keywords in the palette and the manual, so "new
  entity" still finds **New entry…**, and `:entity` still runs it.
- Command names (`workspace::NewEntity`), key contexts (`EntitySheet`), files
  on disk, provenance's `confirmed`, code, these documents and agents' tools
  keep theirs.
- Tests (`crates/longhand/src/wording.rs`) go through the palette, the menus,
  the settings, the places keys apply and the manual, and fail on an old
  word.

## Startup

When creating a project, **Start writing** opens the first document. When
reopening, by default Longhand restores the last document you edited, with the
cursor and scroll position where you left them (from `~/.local/state`). This
is configurable:

```toml
# ~/.config/longhand/config.toml
[startup]
open = "last-position"   # last-position | progress | timeline | findings | corkboard | outline | none
launch = "welcome"       # welcome | last-project
```

It can also be overridden per project in `longhand.toml` (`[startup] open`).
Built in milestone 11, with its control in [Settings](settings.md#the-pages).
`corkboard` and `outline` open [the Manuscript
document](views/manuscript.md) at that view (milestone 21). `launch` is what Longhand does when started without a project:
[the welcome screen](#the-welcome-screen) or the project open last.

## The welcome screen

What Longhand shows until a project is open. It was four buttons over a
list of folder names; since 2026-12-15 it follows the welcome pages of
editors such as Kate, and says more:

- **A heading**: an icon, "Welcome to Longhand", what it is, and the version.
- **New project** on the left offers Start writing, Import a manuscript and
  Import from Scrivener. **Open** below it offers Open project, Open archive and
  [Open the sample novel](../sample-novel.md).
- **Recent projects**, in a box in the middle: each one's title, words, when
  it was open last ("today", "3 days ago", then the date) and folder. The
  words and the date are noted when a project opens and when it closes, so
  no project is read to show them. Clear list
  (`longhand::ClearRecentProjects`) forgets them all. An empty list says so.
- **Help**, on the right: the manual, its search, the keyboard reference,
  the command palette, Settings and About, each with its key in the active
  keymap.
- **Show this screen when Longhand starts**, a checkbox for
  `[startup] launch`.

In a window under 960 px wide the three columns are under each other.
Everything can be reached with Tab. It is drawn by `app/welcome.rs`.
