# The Manuscript document

Plan in **Corkboard** and **Outline**, follow a storyline in [Threads](thread-graph.md)
or edit consecutive scenes in **Draft**.

## Ways in

- **Pane header.** From a single document, Corkboard, Outline and Threads
  open in its immediate parent folder or at the root for a top-level document.
  Draft stays on the current document.
  Narrow panes group views under **Views** or the current
  view's name. [Split pane](../side-by-side.md) keeps the original open.
- **Binder.** **Manuscript** returns to the last view (initially Corkboard).
  Click the selected **Manuscript** tab for the combined view. Folders open
  in Draft. Filter by view name, “cards” or “read”.
- **Keys**. Press `Ctrl+Alt+V` (`leader v` in Helix and Vim), then `C`,
  `O`, `G` or `R`. Also available from View, the palette and Go to anything….
- **Startup**: `corkboard` and `outline` are among [what opens with a
  project](../README.md#startup).
- Each opens at the current scene.
- **Scope** carries across Draft, Corkboard and Outline. Use breadcrumbs
  or **↑** followed by the parent name. Choose → or double-click to enter a section.
  **Table** expands the outline.
  **Manuscript Corkboard** or **Manuscript Outline** opens the root and clears shared planning filters.
  In the palette “table” expands all folders and “cards” groups documents
  in columns by folder.

## Selection and editing

- **Selection** follows the binder, inspector and commands such as rename,
  delete, move and merge.
  Sections carry their own editable **synopsis** alongside custom fields.
  Blank entries delete immediately with Undo. Other deletions require confirmation.
- Card synopses update while typing. Outline cells keep a local draft.
  The workspace saves edits after the same pause as inspector edits.
  In a scene, **Edit scene synopsis** and **Change scene status…** take
  the writer directly to the corresponding inspector field.
- Views retain scroll, selection and sorting. UI state stores sorting.

## Filtering items

Corkboard, Outline and Threads in Scenes mode share a right-aligned group of searchable **Hint**, **POV**, **Thread**, **Status** menus and a **Missing synopsis** toggle. `F` focuses the first enabled filter. Only Hint stays open after selection. Show predicted counts, **Any** for radio groups and toggles for lone values.

The summary shows matches, removable filters (**×**) and **Clear**
(`Shift+F`) even with zero matches. **Legend** (`T`) pairs thread dots
with clickable names that toggle filtering by ID, including threads
inherited through events.

[Planning fields](../../improvements/planning-fields.md) add filters
on a scene or its enclosing sections. Require every condition, matching
any selected choice or reference within a field. Use case-insensitive
contains for text, inclusive bounds for dates and numbers, and distinguish
No and empty lists from Missing. If a definition disappears, name the
field so its filter can be cleared.

**Hint** matches any checked value, including **No hint**. List only values
used in scope before filtering. Disable unused **Hint** and **POV** filters.
**Missing synopsis** checks each item's synopsis. POV, status and thread
require document data. Search the subtree in binder order. Outline shows
ancestors for context and counts only matches.
**Show in folder** clears the shared filters and selects the item in its parent.

Both views share the filters while the project is open, including when
they are side by side. Draft and the binder keep the whole book. Headings
above a match keep their full word count. In manuscript order, between
two matching scenes, a line gives the number of scenes skipped and their
total words. Unplaced scenes have no distances. Sorting hides the gaps.

Selection and keyboard navigation follow the visible items. When no
item matches, the binder selects the scope’s root. A field being typed in
stays until editing ends, including a missing synopsis being filled in
on the card, in the outline or in the inspector. New scene and binder
undo clear the filters if needed to show the result. Moves use positions
in the full manuscript.

The layout choices below and each view’s legend are kept in UI state
([milestone 27](../../improvements/planning-a-long-novel.md)).

## Reading the plan

[Binder hierarchy](../../improvements/planning-hierarchy.md) defines both
views. Each starts with the current folder's immediate children in binder
order. Access unplaced documents through the command palette at root.

Switching from an expanded Outline row to Corkboard selects the direct child
containing it. Returning restores the row unless the writer changed selection.
The inspector stays open or closed as the writer switches views. **Synopses** (`V`)
toggles synopsis text on folder and document cards.

## The corkboard

Cards and Outline rows glow on hover. The preview shrinks under the
pointer, immediately with reduced motion. Rows and cards ease apart at
the [insertion line](../../../spec/planning.md#plan-014) over 120 ms.

Folders show their own synopsis, child count and draft words. Documents
can show opening prose. Both show their kind and exclusion status.
Structural columns start with interactive folder cards above their documents. Frame only populated folders. Direct documents sit side by side. Titles wrap above counts.

Metadata groups separate folders. Lane drops
update document metadata. **Structure** with **Use columns** off restores the board
or the current search results.

The tallest card sets row height. Size changes minimum width
and spacing. Cards show title, chosen text and word count. Blank scene synopses
can show the opening in italics. **Show scene metadata** adds health cues,
clickable POV, status and threads, and goal progress. Empty folders retain the parent link and **+**.

- **Display** sits to the right of the filters. It scrolls only if taller than the window. Use radio buttons for size (**Compact**, Medium, Large),
  stripe color (None, Status, POV, Thread), grouping (Structure, Status, POV,
  Thread). **Use columns** switches between rows and columns. Checkboxes control opening prose,
  metadata, numbers and legend. All persist. Press `D` to open **Display**.
  Press `C` for Compact, `=` or `-` to resize, `S` to cycle colors and `M` to switch layouts.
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
  under a filter. In grouped/Columns views, dragging into another Status, POV or Thread lane
  updates it. Arrows move across cards, `Backspace` steps up, and `Alt+Up`/`Alt+Down` or
  `Ctrl+Shift+Left`/`Right` reorder.

## The outline

The default outline reads down one column with numbered titles, full text,
word counts, child counts and a length bar relative to the longest visible
peer. **Titles only** drops the paragraph and bar. Left and right select the
title or synopsis. **Table** in the content menu restores the columns.
Column controls and sort shortcuts also enter the table.

The table shows editable folders and indented documents with columns for
metadata and text.

- **Navigation** — use a chevron or `Z` to expand or collapse a folder in
  place. Folding an ancestor selects it if it hides the active row and
  preserves nested expansion. **Collapse all** (`Shift+Z`) shows direct
  children. **Expand all** (`Alt+Z`) shows the subtree. Narrow panes put
  these controls under **More**. Expansion is remembered per scope for
  the session. Enter opens the selected item.
- **Moves** — drag before or after an actual sibling or use `Alt+Up` and
  `Alt+Down`. An insertion after an expanded folder follows its entire subtree.
  Filtered moves use the full sibling order. Sorting disables manual moves.
- **Columns** (`C`) opens a checkbox dropdown at its button. Each choice
  updates the table and leaves the list open. Type to search or use arrows
  and Space. Escape or a click outside dismisses it. **Compact
  outline** (default) shows Title, Status, POV, Words and Threads. **Show all columns**
  restores the full table, and **Show thread legend** toggles the thread key
  below the header. The arrow keys skip hidden columns. Hiding the
  sorted column restores manuscript order. Scene fields start hidden.
  Drag a heading’s right edge to resize.
  The heading arrow (`Shift+C`) opens move, resize and wrap commands.
  The Title column stays pinned when scrolling horizontally. The table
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
  manuscript's order again. It sorts siblings within each folder.
  The sort and **Restore manuscript order** stay visible above the rows.
  Blank values come last both ways. Sort scene fields by number, calendar time, choice order
  or display name. Break ties in manuscript order.
- A row keeps its place while one of its cells is edited, also when sorted by
  that column.

## Reading

**Draft** shows a document, section or novel on one editable page.
Printed levels show headings. Other files have quiet titles.
[Chapter and scene templates](../../improvements/chapter-and-scene-templates.md)
control headings and scene breaks. Empty files stay editable.

- Click **Manuscript** to clear scene selection and focus the whole draft.
- From planning views, Draft selects the chosen scene or the top scene
  for the inspector and keeps scrolling focus.
- In a combined Draft, a small dot at the right of the binder row follows
  the document about a third of the way down the active pane's page. Dots
  crossfade between rows and change immediately with reduced motion. The
  marks use reserved end space and leave collapsed branches closed.
- Views of up to 20 children mount all editors on open.
  Larger views mount them on click. Each child keeps its own file, undo
  history, annotations and inspector details. `Up` on the first line or
  `Down` on the last steps into the neighbouring child.
- Double-clicking a scene title opens it standalone; `Enter` opens the top
  scene. Arrows and `Space` scroll, and `[` and `]` go from scene to scene.
  The status bar shows the open scene or folder total. Narrow panes collapse the view switcher
  and show **New scene** as **+**.
- Folder pages open [side by side](../side-by-side.md) and appear in Go to recent….
- Empty folders offer to create their first child. A chapter's Draft header
  offers **New scene**. Scenes added from the chapter editor inherit its title.
  The button and palette say **New scene…** when choosing a template.
  Planning actions that ask for a title also take the ellipsis.

**Editing a transition** ([milestone 26](../../improvements/coming-back-tomorrow.md)).
The scene takes the middle of the page. Up to two lines each of the
previous scene's last paragraph and the next one's first paragraph stay
visible. Clicking either switches the editor to that end of the adjoining
scene, as do `Ctrl+K [` and `Ctrl+K ]`. **Return to Draft** (`Ctrl+K R`)
returns to the same page, bringing the edited paragraph into view if
needed. Back still works.

**[Reading mode](../../improvements/reading-mode.md)** opens from the glasses
icon just left of the Draft view switcher, View or the palette.
It displays the compiled book
on its own. Escape returns to the previous layout.

## How it works

`crates/longhand/src/manuscript/`: `model.rs` works out from the project what
the first two show, without GPUI. Only the rows in sight are drawn.
`workspace/manuscript_doc.rs` opens the views. `workspace/pane/render.rs`
draws the view buttons and the compact dropdown.
