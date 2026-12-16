# Where the story views live (milestone 14)

The timeline, knowledge matrix, thread graph and Progress have been
binder rows that expand when clicked, so a view opened only from the
binder's context menu, the palette or `Ctrl+Alt+V` and a letter. This
gathers them, and the new [Findings](findings.md), in one place with one
way in and a dropdown between them. Designed 2026-12-14, from the
[Backlog](../../backlog.md).

## One Story Tools document, a dropdown of views

- **The Story Tools document** opens in the editor area like any document (on
  the plain [page color](../page-and-panels.md), with no sheet). It shows
  one view at a time: **Timeline**, **Knowledge**, **Threads**,
  **Findings** or **Progress**.
- **The view dropdown** is at the left of its header: the view's name and
  a chevron ("Timeline ▾"). It lists the five views, each with its key and
  a count where one helps ("Findings · 4 open"). The view's own controls
  (the timeline's order and lanes, the knowledge scrubber, the thread
  graph's spacing and zoom) follow it in the same header row, so every
  view's header has the same shape.
- **Each view keeps its state** when the dropdown moves away from it and
  back (order, lanes, scroll, selection), as UI state already keeps it per
  view key; the Story Tools document remembers the view shown last.
- Progress stays among the story views: it is a view of the novel, if not
  of its story, and one place for all of them is the point.
- **The inspector** follows the item selected in the view shown, as it
  does today ([Views](README.md)).

## Ways in

- **The binder** replaces its Timeline, Knowledge, Threads and Progress
  rows with one top-level **Story Tools** row, after the Codex. Clicking the
  row's name opens the Story Tools document at the view shown last (Timeline the
  first time). Its tooltip lists the five views. Filtering the binder by
  a view name finds this row even in a new project. The chevron reveals
  **Events** (in story order), **Facts**, **Threads** and **Findings** (open
  first). Calendars were here too until milestone 15 moved them to the
  [Codex](../../sections/codex.md#calendars). Stale marks and counts stay
  as they are ("● 1 stale" on a collapsed group).
- **Rows that open and rows that expand.** Across the binder, a click on a
  folder row's chevron expands it, and a click on its name opens it if it
  has anything to open (Story Tools, the manuscript, a part or a chapter); otherwise the name
  expands it too. Enter opens, Right and Left expand and collapse, as now.
- **The rows under Story Tools** open the view that shows them (2026-12-15;
  before, a click on a group only expanded it, and one on an event, fact
  or thread opened its sheet). Events and an event open the Timeline, Facts
  the Knowledge matrix, Threads the thread graph, Findings the Findings
  view, with the record selected and scrolled to. Double-click or Enter
  opens the record's sheet. Moving through the rows with the arrow keys
  opens nothing.
- **Keys** stay: `Ctrl+Alt+V` then `T`, `K`, `G`, `P`, and `F` for
  Findings (`leader v t`… in Helix and Vim) open the Story Tools document at that
  view. `Ctrl+Alt+V V` (`leader v v`) opens the dropdown itself, focused,
  filtered as you type; Escape closes it.
- **Menus.** The Story Tools menu lists all five views.
  Open Story Tools View… opens the dropdown.
- **Startup.** `[startup] open = "timeline"` and `"progress"` open the
  Story Tools document at that view; `"findings"` joins them
  ([Startup](../README.md#startup)).
- **Recent items and the "Go to anything" picker** list each view by name
  ("Story Tools › Timeline"), so a view is still one step from the picker.

## New in the header

Beside the dropdown is **New ▾** (milestone 20), with what the view shows:
an event or a scene in the timeline, a fact or an event in Knowledge, a
thread or an event in Threads. Findings has one thing to make, so it is a
plain button, **New…**; Progress has none.

The header measures its controls in the space each pane has (milestone 22).
When the row is too wide, the key hints go first, then the group labels.
A summary that still doesn't fit moves to an icon's tooltip. Knowledge
keeps the step title as long as it fits and puts its chapter and date in
the tooltip first. A very narrow pane can scroll the controls sideways.

## Settled while building

- **One header** (`story::toolbar::header`) with the dropdown first, then
  the view's controls. The view's key context starts under the header, so
  the view's single-letter keys don't fire while typing in the dropdown.
- **Views are kept, not rebuilt**: leaving one stashes it in the workspace
  with its scroll and selection, and it is refreshed from the project when
  shown again. Between runs, each view's UI state is kept as before.
- **The dropdown** is the component library's searchable select, with a
  fix in the vendored copy so that it takes typing when opened by key
  before it was ever drawn (`vendor/gpui-component/LONGHAND.md`). Each view
  has its own, since two views can be [side by side](../side-by-side.md).
- The Story Tools row and the view share a selection: whichever view is open,
  the binder marks the record selected in it, or **Story Tools** when that is
  something else (a scene in the timeline) or nothing.

## What isn't in it

The corkboard and the outline are views of the manuscript rather than of the
story: they have the same dropdown in [a document of their
own](manuscript.md), opened from the binder's Manuscript row. A future
relationships graph joins the Story Tools dropdown.
