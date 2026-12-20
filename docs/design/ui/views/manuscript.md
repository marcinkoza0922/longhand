# The Manuscript document

Views of the novel as a whole: a **Corkboard** and an **Outline** to plan
in, and **Read**, the scenes one after another. They show the same scenes
as the binder. The three views share a control in each pane header.

## Ways in

- **From the page.** Prominent icon buttons for **Corkboard** and **Outline**
  sit beside **Read** in the pane header. The selected view stays marked with
  primary styling. In a narrow pane the same choices appear with their icons in
  **Views** or the current view's dropdown. [Split pane](../side-by-side.md)
  opens a companion while keeping the original document in place.

- **The binder.** A click on the name of the Project row opens the view
  shown last (the corkboard at first). A click on a part's or a chapter's
  name opens that section to read. The chevron shows or hides what is in
  them, as on every row. Filtering finds individual views by name and
  “cards” finds the corkboard.
- **Keys**: `Ctrl+Alt+V` then `C`, `O` or `R`; `leader v` and the same
  letters in Helix and Vim. The View menu, the palette, and Go to anything….
- **Startup**: `corkboard` and `outline` are among [what opens with a
  project](../README.md#startup).
- Each opens at the scene the writer comes from.
- **Any container section** (book, act, part, chapter) keeps its scope when
  switching between Read, Corkboard and Outline. Inside the corkboard or
  outline, breadcrumbs and a **parent nav link** (`↑`) step up a level, while
  **drill-down links** (`→`, or double-clicking a section) zoom into that
  container so its children become the top level shown.

## What the three have in common

- **The selected scene or section is selected everywhere**: in the binder, in
  the inspector, and for every command about it (rename, delete, move, merge).
  Sections carry their own editable **synopsis** alongside custom fields.
  Deleting a completely blank entry removes it immediately (with Undo in the
  status bar); anything with content or children asks for confirmation first.
- **Completed edits** go to the workspace (`StoryEvent::SceneMeta`) and
  are written after the same pause as inspector edits. A card synopsis
  updates as the writer types. Outline cells keep a local draft.
- A view that is left keeps its scroll, selection and sorting; the sorting
  is in the UI state too.
- Scenes in no section are at the end, under **Unplaced**.

## Filtering scenes

On the corkboard and outline, **Filter** (`F`) opens a searchable dropdown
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
they are side by side. Read and the binder keep the whole book. Headings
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

## The corkboard

A multi-level index-card board drawn on the `desk` surface with cards on
`page`. Sections above the active card level wrap their children in rounded
foldable containers (with a local fold toggle, level tag for top-level
divisions, summary, drill-down `→`, Read, **+** and delete controls). Clicking
a container's toggle (`▾` / `▸`) folds its cards or child sections in place
into a single-row preview strip inside the same aligned container.
A segmented **card-level switch** in the toolbar (e.g. **Parts · Chapters ·
Scenes**, matching the novel's levels) explicitly switches the whole board
to stacked section cards for that level, where cards can be edited inline,
dragged to reorder, or double-clicked (`→`) to drill down a level. Each
scene card shows its number, ruled title header, quiet health cues (open
findings, notes, stale details), synopsis (or opening prose in muted italics
when blank), clickable POV, colored Status pill, thread dots, words against
goal and a flush bottom progress bar when a goal is set. Unwritten scenes
use a dashed border, and each expanded chapter ends with a dashed **+ New
scene** ghost card.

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
  inline (`Tab` moves into the synopsis); each card and section heading frames
  its synopsis in a subtle bordered field with a pencil icon (dashed when
  blank) that highlights on hover so it reads as editable before clicking—click
  it or press `Space` (`i` in Helix and Vim; `Ctrl+Enter` or `Escape`
  finishes). Click Status, POV or thread dots on a card footer to change them
  in place, or right-click any card or section for a context menu (open, split,
  edit, status/POV/threads, insert before/after, move to chapter, duplicate,
  delete).
- **Multi-select**: `Shift+Click`, `Ctrl+Click` or `Ctrl+A` selects multiple
  scene cards and shows a batch bar (Status, POV, Move to chapter); dragging
  moves them together and `Escape` clears multi-selection first.
- **Dragging and keys**: drag scenes or collapsed sections to reorder; in
  grouped/Columns views, dragging into another Status, POV or Thread lane
  updates it. Arrows move across cards, `[` / `]` jump between section
  headings, `Backspace` steps up, and `Alt+Up`/`Alt+Down` or
  `Ctrl+Shift+Left`/`Right` reorder.

**Display › Card details…** (`D`) shows checked fields, their order and move
controls for the current card size. **More** holds collapse/new controls when
a pane is narrow. Point for the full value and click to edit. Both the corkboard
and outline show section fields below their row or heading. A click edits
the field.

## The outline

A multi-level tree table with selectable, editable container rows (acts, parts,
chapters) and indented scene rows underneath, with the columns Scene, Status,
POV, Synopsis, Goal, Words, Time and Threads.

- **Multi-level navigation and expansion**: click a section's chevron (`▸` /
  `▾`) to expand or collapse its children, or use **Expand all** / **Collapse**
  in the header. Use a section's drill-down link (`→`, or double-click /
  `Enter`) to zoom into it, and the parent nav link or breadcrumbs in the
  header to step back up. Each section also offers Read, **+** add-child and
  delete buttons; scene rows offer a delete button on hover or selection.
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

The text files of a chapter, a part, any parent folder, or the whole novel on
one continuous editable page, each under its quiet title (or proper heading for
levels printed in the book).
[Chapter and scene templates](../../improvements/chapter-and-scene-templates.md)
control the heading and the marker before each subsequent written scene.
Read keeps empty child text files available for editing.

- Clicking into any child text file edits it directly in place (views up to 20
  children mount inline editors for every child on open; larger views mount
  them on click without leaving the page). Each child saves back to its own
  file with its own undo history, annotations and inspector details. Pressing
  `Up` on the first line or `Down` on the last line steps into the neighbouring
  child.
- Double-clicking a scene title opens it standalone; `Enter` opens the top
  scene. Arrows and `Space` scroll; `[` and `]` go from scene to scene. The
  header has the live word count of what is on the page.
- A parent folder's page is a document of its own, so two can be [side by
  side](../side-by-side.md), and it is in Go to recent….
- An empty parent folder offers a button to create its first direct child item,
  and a chapter's Read header offers **New scene**. Adding a scene from the
  chapter text editor inherits the chapter's title without prompting.

**Editing a transition** ([milestone 26](../../improvements/coming-back-tomorrow.md)).
The scene takes the middle of the page. Up to two lines each of the
previous scene's last paragraph and the next one's first paragraph stay
visible. Clicking either switches the editor to that end of the adjoining
scene, as do `Ctrl+K [` and `Ctrl+K ]`. **Continue reading** (`Ctrl+K R`)
returns to the same page, bringing the edited paragraph into view if
needed. Back still works.

**[Reader mode](../../improvements/reader-mode.md)** opens from the Read
header, View and the palette. The compiled book temporarily fills the window.
Escape restores the workspace. Its type, status filter and place are
device settings stored per book. The page and continuous layouts share
the same shaped lines and source mappings.

## How it works

`crates/longhand/src/manuscript/`: `model.rs` works out from the project what
the first two show, without GPUI. Only the rows in sight are drawn.
`workspace/manuscript_doc.rs` opens the views. `workspace/pane/render.rs`
draws the view buttons and the compact dropdown.
