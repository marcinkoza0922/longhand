# UI

- [Style guide](style-guide.md) covers visual and interaction patterns.
- [Filter controls](filter-controls.md) covers labeled dropdowns and responsive filters in Issues.
- [UI audit](style-audit.md) records fixes and how to check them.
- [UX review](ux-review/README.md) ranks open observations from the December 30 walkthrough and links to reproductions.
- [Views](views/README.md): corkboard, outline and the story views; the binder, inspector and Issues for story records and feedback.
- [Binder](binder.md) covers add buttons and drag and drop.
- [Side-by-side panes](side-by-side.md) covers splitting, focus and closing.
- [Back and Forward](back-and-forward.md) explains navigation history.
- [Keymaps](keymaps.md): the Standard, Helix and Vim presets, prose motions, pickers, the command palette, and the key binding editor (milestone 12, done).
- [Themes](themes.md): the theme format, bundled collections, licenses, the semantic palette, prose typography.
- [Help](help.md): the in-app manual, F1, tooltips, keywords for search.
- [Menus](menus.md): the menu bar, Open Recent, Close Project, the editor's context menu, the clickable status bar.
- [Settings](settings.md): the writer’s settings dialog (`config.toml`), with fuzzy search over names and keywords.
- [Project settings](novel-settings.md): the novel's settings (`longhand.toml`), a dialog opened from the gear beside its title.
- [Page and panels](page-and-panels.md): the writing area as a sheet on a desk, its theme colors, and collapsible sidebars with rails (milestone 13, done).

## Layout

An IDE-style dock layout (using GPUI Kit docks). Every panel can be toggled
from the keyboard. The writing area is a sheet on a desk, and the panels
have collapse buttons and rails ([Page and
panels](page-and-panels.md)). New projects start quiet: the inspector and
bottom panel closed, and Clean page on.

- **Left: Binder.** Switched between three tabs (**Manuscript**, **Codex**,
  **Notes**) so only one domain is shown at a time; typing in **Filter**
  searches across all three. Rows stay free of per-row word counts and
  stale text; they have a "+" and can be [dragged](binder.md). The fixed Editorial
  row opens Issues. See [story view destinations](views/story-switcher.md).
- **Center: The editor area.** Scenes, entity sheets, the
  [manuscript](views/manuscript.md) as a whole, and the timeline, knowledge
  and thread views, one at a time or [two side by
  side](side-by-side.md). [History](../version-control/milestone-9.md#history)
  opens here to compare versions of a document or browse the whole project.
  The Corkboard / Outline / Threads / Draft switcher
  appears in the manuscript pane header. Draft shows the current document.
  The other views open its parent folder.
- **Right: Inspector.** Context for the current item, toggled with
  `Ctrl+Alt+I`, focused with `Ctrl+3`, and [out of the
  way](page-and-panels.md#where-there-is-nothing-to-inspect) where there is
  nothing to inspect. For a scene, a single 36 px header combines the hide
  button and three tabs (switched with `Ctrl+PageUp`/`Ctrl+PageDown`):
  **Details** ([its form](#the-scenes-form) and collapsible custom
  **Fields**), **Story** (relevance-filtered Continuity, entities mentioned
  grouped by top-level type, ambiguous names, events shown, and derived
  items collapsed unless stale), and **Review** (orphaned annotations,
  issues, comments, suggestions and closed notes). For
  a Codex entry, Review shows its feedback. For an entry or story record, Details shows whether it is stale, the scenes that mention it
  in reading order, and what refers to it, capped per section/group with an
  inline filter when long. Section collapse choices are kept in `ui.toml`.
- **Issues** opens in the editor with a fixed button below the binder tree.
  Its count is labelled **feedback** and covers open saved feedback. See [Issues](../improvements/unified-review/issues-page.md).
  `Ctrl+Shift+R` opens Issues and `Ctrl+Shift+D` scopes it to the current
  document’s spelling and grammar. `F7` and `Shift+F7` step through open results.
- **Bottom: Search and Highlights.** Use `Ctrl+Alt+J` to toggle the panel,
  `Ctrl+4` to focus it and Left or Right to switch tabs. Search provides
  [project-wide search](../editor/find-replace.md). Highlights groups passages by color.

## The scene's form

Title and Collation hint come first. Scene details show Status, POV, Synopsis,
Location, Author, Time and Threads. Folder details show the level, word
count, Synopsis, Author and Threads. Opening, Show in contents and Include
in draft follow the metadata. The binder's Item settings dialog applies these
five settings together. The inspector applies one change at a time.

- Time validates while typing. Enter, Save and leaving the
  field apply a valid value to the scene being edited. Background saves
  leave the draft alone. Escape cancels. Leaving an invalid field
  restores the previous value with an explanation.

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
  writer can't fill directly (Issues) has only the link.
- **The timeline** shows guidance above the Undated list while nothing is
  dated. It points to **Time** in Details.
- Tests check that each button names a command and each link a section.

## One word per thing

The app, its messages and the manual say (milestone 19):

| Word | Instead of |
|---|---|
| entry | entity, sheet |
| type | entity type |
| event, fact, thread, by name | record |
| Approve agent item | Mark confirmed |
| Spelling and grammar | Diagnostics |
| Draft | Read |
| Review | Scene review in the inspector |
| Issue | Finding |
| Suggestion | Proposal |
| Issues | Project review and Findings |
| Start writing… | Quick start |
| Customize project… | New project… |

- Use **folder** and **document** for manuscript items in navigation and
  creation. A document is a prose file. A [collation hint](../sections/manuscript-levels.md#collation-hints)
  such as **Scene** describes a possible use, not the item's kind.
  **Go to manuscript item…** lists both kinds, including items without hints.
- **Draft** opens one document or a folder of consecutive documents on one page.
  **Reading mode** shows the collated book on its own, free of editorial marks.
- **Review** follows the selected scene or entry. **Issues** gathers
  feedback, stale records and spelling and grammar in the selected scope.
- **Style sheet** is the writer's [editorial document](../improvements/editorial-guidelines.md) for spellings and conventions. An item in the Codex is still an entry.
- For several possible kinds, use a name that fits the action (“The
  original was deleted” in a suggestion) or list the kinds.
- The old words are search keywords in the palette and the manual, so "new
  entity" still finds **New entry…**, and `:entity` still runs it.
- Command names (`workspace::NewEntity`), key contexts (`EntitySheet`), files
  on disk, provenance's `confirmed`, code, these documents and agents' tools
  keep theirs.
- Tests (`crates/longhand/src/wording.rs`) go through the palette, the menus,
  the settings, the places keys apply and the manual, and fail on an old
  word.

### Action verbs

| Action | Use | Notes |
|---|---|---|
| Move to a location or passage in text | **Jump to** | Cuts, reminders, rule results, passage previews. |
| Open a picker or named destination | **Go to …** | `Go to manuscript item…`, `Go to entry…`, `Go to anything…`. |
| Move keyboard focus to a panel or pane | **Focus** | `Focus binder`, `Focus editor`, `Focus other pane`. |
| Un-hide a filtered item | **Reveal** | Clearing the binder filter to show an item. |
| Open an item, document, or view | **Open** | Prefer `Open entry` to `Open sheet`. |
| Permanently delete an item | **Delete** / **Delete…** | Add `…` when a confirmation dialog opens. |
| Detach without deleting the underlying item | **Remove** | E.g. export cover, link override, thread link (`Remove from thread`). |
| Empty a filter, selection, or mark | **Clear** | `Clear filter`, `Clear mark`, `Clear selection`. |
| Drop unsaved edits or a draft | **Discard** | `Discard changes`. |
| Decide a suggestion | **Accept** / **Reject** | In Issues, Review and annotation cards. |
| Close out a comment or fixed issue | **Resolve** | Issues that aren't a problem use **Dismiss**. |
| Mark an agent-authored item as checked | **Approve agent item** | `workspace::MarkConfirmed` (`agent` → `confirmed`). |
| Clear staleness after checking changed scenes | **Mark up to date** | `workspace::MarkUpToDate` (distinct from **Approve agent item**). |
| Bring back a saved version or cut | **Restore** | `Restore passage`, `Restore version`, `Restore from History`. |
| Step back an edit, binder action, or agent task | **Undo** | `Undo binder change`, `Undo this agent task`. |
| Return defaults or sample novel to initial state | **Reset** | `Reset sample novel…`. |
| Create a binder item, view, finding, or entry | **New** / **New …** | Use **Create** for full projects (`Create project`) and **Add** for attaching to an existing container (`Add comment…`, `Add to dictionary`). |
| Search text across the project or open document | **Find** | `Find in project`, `Replace in project`. |
| Narrow a shown list or tree | **Filter** | `Filter binder`, `Filter commands`, `Filter mentions and references…`. |
| Search a picker or dropdown list | **Search** | `Search icons`, `Search the manual…`. |

### Formatting

- **Ellipsis (`…`)**: Unicode `…`, never ASCII `...`. Add `…` when a command
  or button opens a dialog, picker, or follow-up step; omit when it acts
  immediately.
- **Capitalization**: Menu bar items use Title Case; palette commands, buttons,
  tabs, tooltips, placeholders, and panel headers use sentence case.
- **Separators**: Use `›` for menu and settings paths (`File › Customize
  Project…`, `Project settings › Export`), never `→`. Use `:` for area-scoped
  command prefixes in the palette (`Editorial: style sheet`).
- **Conjunctions & spelling**: Write `and` instead of `&` (`Spelling and
  grammar`). Use US English (`capitalized`, not `capitalised`).

## Startup

When creating a project, **Start writing…** opens the first document. When
reopening, by default Longhand restores the last document you edited, with the
cursor and scroll position where you left them (from `~/.local/state`). This
is configurable:

```toml
# ~/.config/longhand/config.toml
[startup]
open = "last-position"   # last-position | progress | timeline | issues | corkboard | outline | none
launch = "welcome"       # welcome | last-project
```

The [Settings](settings.md#the-pages) choice applies across projects.
The [manuscript settings change](../improvements/manuscript-settings.md)
retired milestone 11's per-project override in `longhand.toml`.
`corkboard` and `outline` open [the Manuscript
document](views/manuscript.md) at that view (milestone 21). `launch` is what Longhand does when started without a project:
[the welcome screen](#the-welcome-screen) or the project open last.

## The welcome screen

Longhand shows the welcome screen until a project opens.

- **A heading**: an icon, "Welcome to Longhand", what it is, and the version.
- **New project** on the left leads with **Start writing…** to accept or change an unused title and the default save folder before creating a blank novel.
  Give this button initial focus so Enter opens the confirmation.
  **Customize project…** opens setup. **Import…** asks which format to import in a dialog.
  **Open** below it offers Open project, Open archive and
  [Open the sample novel](../sample-novel.md).
- **Recent projects**, in a box in the middle: each one's title, words, when
  it was open last ("today", "3 days ago", then the date) and folder. The
  words and the date are noted when a project opens and when it closes, so
  no project is read to show them. Clear list
  (`longhand::ClearRecentProjects`) forgets them all. An empty list says so.
- **Help**, on the right: the manual, its search, the keyboard reference,
  the command palette, Choose theme, Settings and About, each with its key in the active
  keymap.
  Settings and the manual use a left arrow beside the Back label.
- **Show this screen when Longhand starts**, a checkbox for
  `[startup] launch`.

In a window under 960 px wide the three columns are under each other.
Everything can be reached with Tab. It is drawn by `app/welcome.rs`.

In **Customize project**, each radio group takes one Tab stop. Arrows
choose a structure or genre. Space switches worlds. Changing genre or
world refreshes the [Codex suggestions](../../spec/project.md#project-003)
while keeping the writer's choices.
