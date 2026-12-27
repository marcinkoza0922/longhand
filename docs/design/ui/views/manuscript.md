# The Manuscript document

Plan in **Corkboard** and **Outline**, follow a storyline in [Threads](thread-graph.md)
or edit consecutive scenes in **Continuous draft**.

## Ways in

- **Pane header.** Narrow panes group views under **Views** or the current
  view's name. [Split pane](../side-by-side.md) keeps the original open.
- **Binder.** **Manuscript** returns to the last view (initially Corkboard).
  Click the selected **Manuscript** tab for the combined view. Folders open
  in Continuous draft. Filter by view name, “cards” or “read”.
- **Keys**. Press `Ctrl+Alt+V` (`leader v` in Helix and Vim), then `C`,
  `O`, `G` or `R`. Also available from View, the palette and Go to anything….
- **Startup**: `corkboard` and `outline` are among [what opens with a
  project](../README.md#startup).
- Each opens at the scene the writer comes from.
- **Scope** stays on the same book, act, part or chapter across Continuous
  draft, Corkboard and Outline. In Corkboard or Outline, use breadcrumbs
  or ↑ to go up. Choose → or double-click a section to see its children.

## Selection and editing

- **Selection** follows the binder, inspector and commands such as rename,
  delete, move and merge.
  Sections carry their own editable **synopsis** alongside custom fields.
  Blank entries delete immediately with Undo. Other deletions require confirmation.
- Card synopses update while typing. Outline cells keep a local draft.
  The workspace saves edits after the same pause as inspector edits.
- Views retain scroll, selection and sorting. UI state stores sorting.

## Filtering scenes

On the corkboard, outline and Threads in Scenes mode, **Filter** (`F`) opens a searchable dropdown
of POVs and threads in use, statuses and **Missing synopsis**. Combine
one of each. Each new choice previews how many scenes would match.
The dropdown stays open while the writer makes multiple choices. Uncheck
a choice or remove it with **×** in the summary. The summary shows the
filters and how many scenes match, with **Clear** (`Shift+F`) even when
none match. **Legend** (`T`) pairs thread dots with names and a click
on a name toggles that thread. Matching uses IDs and includes threads
inherited through events.

[Planning fields](../../improvements/planning-fields.md) add filters
on a scene or its enclosing sections. Require every condition, matching
any selected choice or reference within a field. Use case-insensitive
contains for text, inclusive bounds for dates and numbers, and distinguish
No and empty lists from Missing. If a definition disappears, name the
field so its filter can be cleared.

Both views share the filters while the project is open, including when
they are side by side. Continuous draft and the binder keep the whole book. Headings
above a match keep their full word count. In manuscript order, between
two matching scenes, a line gives the number of scenes skipped and their
total words. Unplaced scenes have no distances. Sorting hides the gaps.

Selection and keyboard navigation follow the visible scenes. When no
scene matches, the binder selects the scope’s root. A field being typed in
stays until editing ends, including a missing synopsis being filled in
on the card, in the outline or in the inspector. New scene and binder
undo clear the filters if needed to show the result. Moves use positions
in the full manuscript.

The layout choices below and each view’s legend are kept in UI state
([milestone 27](../../improvements/planning-a-long-novel.md)).

## Reading the plan

Outline starts at the highest level with a synopsis, or scenes
if there are no section synopses. It remembers a level per scope.
The corkboard opens in **Contents** at each scope. The level switch uses the
project's plural names for explicit overviews. Opening a
section from its row or card steps down to its children. The parent link
returns to the enclosing selection. Changing layout carries the selection,
scope and reading choices across. Both planning views share an inspector
preference that starts closed, independent of the editor.

**Synopses** (`V`) offers **Titles only**, fields for this level and a
searchable list of levels and top-level sections. Remember the field independently for each level.
The synopsis wraps in full, with higher levels reduced to headings. Scene
references give the number of words and scenes strictly between endpoints
in manuscript order. Filters temporarily show scenes and gaps, preserving
the writer's earlier choice. Grouped boards and columns also show scenes.

## The corkboard

In **Structure** and **Rows**, **Contents** shows the current folder’s direct
children in binder order. Folder cards show their own synopsis, child count
and draft words. **Synopses** and **Titles only** apply to both kinds of card.
Choose **Scenes** to see all scenes, including **Unplaced** at the root.
**Show in folder** opens a card’s actual parent and selects it. Filters,
grouping and columns temporarily show scenes. Clearing the last override
restores the chosen overview. Folding applies to overview headings.

Each row on the desk takes the height of its tallest card. Size changes
the minimum width and spacing. A card contains the title, chosen text and
word count. Sections also show their child count. Blank scene synopses
can show the opening in italics. **Show scene metadata** adds health cues,
clickable POV, status and threads, and goal progress. Each heading has a
fold toggle, counts, drill-down, reading, add and delete actions. An empty
chapter remains a drop target.

- **Fold and unfold**: click a heading's chevron (`▸` / `▾`), press `Z` (or
  `Left` / `Right` on a selected heading), or use **Collapse** (`Shift+Z`)
  and **Expand all** (`Alt+Z`) to fold headings in place. Folded headings
  show a single-row preview of hidden scenes or child sections (status dots,
  finding cues, `+N more`); click to expand, or click a chip to expand and
  select that item.
- **Card level, sizes and Display**: pick **Parts**, **Chapters** or
  **Scenes** in the toolbar (or **Display**), press `C` for **Compact**, `=`
  and `-` to step **Compact / Medium / Large**, and open **Display** for
  card size, **Color cards by** (`S`: None, Status, POV, Thread — a 3 px left
  stripe), **Group by** (Structure, Status, POV, Thread), **Layout** (`M`:
  Rows or swimlane Columns), opening-prose fallback, scene numbers,
  **Show thread legend**, and **Card details…** (all saved in UI state).
- **Inline editing and menus**: click a selected title or press `E` to rename
  inline (`Tab` moves into the synopsis). Click a selected synopsis or press
  `Space` (`i` in Helix and Vim) to edit, then `Ctrl+Enter` or `Escape` to finish. Click Status, POV or thread dots on a card footer to change them
  in place, or right-click any card or section for a context menu (open, split,
  edit, status/POV/threads, insert before/after, move to chapter, duplicate,
  delete).
- **Multi-select**: `Shift+Click`, `Ctrl+Click` or `Ctrl+A` selects multiple
  scene cards and shows a batch bar (Status, POV, Move to chapter); dragging
  moves them together and `Escape` clears multi-selection first.
- **Dragging and keys**: drag a card to the left or right half
  of a sibling to insert it before or after. Open the parent
  to reorder deeper items. Keyboard moves use full sibling order even
  under a filter. In
  grouped/Columns views, dragging into another Status, POV or Thread lane
  updates it. Arrows move across cards, `[` / `]` jump between section
  headings, `Backspace` steps up, and `Alt+Up`/`Alt+Down` or
  `Ctrl+Shift+Left`/`Right` reorder.

**Display › Card details…** (`D`) orders fields by card size. Point for the
full value and click to edit. Narrow panes put folding under **More**.

## The outline

The default outline reads down one column with numbered titles, full text,
word counts, child counts and a length bar relative to the longest visible
peer. **Titles only** drops the paragraph and bar. Left and right select the
title or synopsis. **Table** in the content menu restores the columns.
Column controls and sort shortcuts also enter the table.

The table shows editable folders and indented scenes with Scene, Status,
POV, Synopsis, Goal, Words, Time and Threads.

- **Navigation** uses the same chevrons, breadcrumbs and drill-down actions
  as Corkboard. Sections offer Open in Continuous draft, add and delete.
  Scene rows offer delete on hover or selection.
- **Columns** (`C`) opens a checkbox dropdown at its button. Each choice
  updates the table and leaves the list open. Type to search or use arrows
  and Space. Escape or a click outside dismisses it. **Compact
  outline** keeps Scene, Status, POV, Words and Threads. **Show all columns**
  restores the full table, and **Show thread legend** toggles the thread key
  below the header. The arrow keys skip hidden columns. Hiding the
  sorted column restores manuscript order. Scene fields start hidden.
  The heading arrow (`Shift+C`) opens move, resize and wrap commands.
  The Scene column stays pinned when scrolling horizontally. The table
  scrolls to the active cell. Choices stay on the device for this project,
  including the position and width of hidden fields, keyed by the stable
  field key.
- **Cells are edited in place**: a click on the selected one, a double-click,
  or `Space` (`i`). Title and synopsis are editable on both sections and
  scenes; goal and [time](README.md#times-as-text) are typed on scenes;
  status, POV and threads come from lists, the inspector's own.
  Status opens on the current value in the cell. Enter, Tab and Save apply a
  complete value. Escape cancels. An invalid Enter leaves the draft for
  correction. Leaving an invalid cell restores the previous value with
  an explanation. The word count is read-only.
- **Sorting** is by a click on a column's title or `S`: up, down, then the
  manuscript's order again. It changes the view, never the manuscript.
  The sort and **Restore manuscript order** stay visible above the rows.
  While sorted, each row shows the chapter below the scene title. Scenes with
  nothing in the column come last both ways. The chapter name opens
  the section. Sort scene fields by number, calendar time, choice order
  or display name. Break ties in manuscript order.
- A row keeps its place while one of its cells is edited, also when sorted by
  that column.

## Reading

**Continuous draft** shows a section or the whole novel on one editable page.
Printed levels show headings. Other files have quiet titles.
[Chapter and scene templates](../../improvements/chapter-and-scene-templates.md)
control headings and scene breaks. Empty files stay editable.

- Click **Manuscript** to clear scene selection and focus the whole draft.
- Views of up to 20 children mount all editors on open.
  Larger views mount them on click. Each child keeps its own file, undo
  history, annotations and inspector details. `Up` on the first line or
  `Down` on the last steps into the neighbouring child.
- Double-clicking a scene title opens it standalone; `Enter` opens the top
  scene. Arrows and `Space` scroll; `[` and `]` go from scene to scene. The
  pane header shows the live word count beside the title in scenes and
  Continuous draft. Writers can hide it in Settings › Editor. Narrow panes collapse the view switcher
  and show **New scene** as **+**.
- A parent folder's page is a document of its own, so two can be [side by
  side](../side-by-side.md), and it is in Go to recent….
- An empty parent folder offers a button to create its first direct child item,
  and a chapter's Continuous draft header offers **New scene**. Adding a scene from the
  chapter text editor inherits the chapter's title. The button and palette
  say **New scene…** if a template needs choosing. Planning actions that
  ask for a title also take the ellipsis.

**Editing a transition** ([milestone 26](../../improvements/coming-back-tomorrow.md)).
The scene takes the middle of the page. Up to two lines each of the
previous scene's last paragraph and the next one's first paragraph stay
visible. Clicking either switches the editor to that end of the adjoining
scene, as do `Ctrl+K [` and `Ctrl+K ]`. **Return to continuous draft** (`Ctrl+K R`)
returns to the same page, bringing the edited paragraph into view if
needed. Back still works.

**[Reading mode](../../improvements/reading-mode.md)** opens from the glasses
icon just left of the Continuous draft view switcher, View or the palette.
It displays the compiled book
on its own. Escape returns to the previous layout.

## How it works

`crates/longhand/src/manuscript/`: `model.rs` works out from the project what
the first two show, without GPUI. Only the rows in sight are drawn.
`workspace/manuscript_doc.rs` opens the views. `workspace/pane/render.rs`
draws the view buttons and the compact dropdown.
