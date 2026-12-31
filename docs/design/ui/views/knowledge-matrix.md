# Knowledge matrix

**Knowledge matrix.** Facts are rows and characters (who have changes,
`@reader` last) columns; each cell shows the state at the current
position, as color *and* icon. The **scrubber** above it steps through
positions in reading or story order (`o` switches; `[`/`]` step, Home
and End jump), showing the current scene or event. Arrows (`hjkl`) move
between cells; the selected cell's history is listed below the grid.
Enter on a cell sets the character's state at the current position (a
change at that scene, or event), from a small menu; a fact's row opens
the fact. Where the reader knows something a character doesn't, the
cell is outlined (dramatic irony).

Settled while building it:

- **Layout.** Purely a visualizer of tracked facts (opened from the single
  **Knowledge Matrix** row under **Codex › World**), without creating new
  freeform facts. **Select fact…** reveals an existing fact. The same picker
  marks Codex fields and events with **Create fact…**. Confirm the statement
  before saving the linked fact, then select it. **Add character…**
  picks a character (or the reader) and opens the dialog to set
  what they know about the selected fact. Facts in id order, characters
  by name; the fact column and the header row stay put while the grid
  scrolls both ways, and the reader's column is pinned at the right
  edge while a full character cell and a fact label fit. Shrink the fact
  column first. Below three cell widths, let Reader scroll with the other
  columns. Move status labels to the selected fact's details in narrow
  panes. Only the cells in sight are drawn. A false fact is marked `False`; an orphaned
  fact whose subjects are all missing or empty is marked `Unlinked`. A
  column whose `who` names no entity shows the id with a warning. A
  legend under the grid explains the icons and marks.
- **Cells.** Icon and a short word ("mistaken" for `believes_false`,
  whose full label is in the menu, the tooltip and the history); an
  unaware cell shows only the icon. A character with no states for the
  fact is drawn faint. A cell whose change takes effect at this step is
  tinted more strongly and its word is bold. Unplaced changes: a warning
  icon in the corner, the count and the order in the tooltip, and why
  in the history ("the event has no story time", "no scene in the
  manuscript depicts the event", …).
- **Irony** is the reader's state outranking the character's (knows >
  suspects > unaware, believes otherwise and forgot), and only for
  characters the fact has states for. The outline is dashed, inside the
  cell, so it reads apart from the selection.
- **The scrubber** shows the step number, its kind (start, scene,
  event), the title, a placed scene's chapter and number, and the date
  (or the time's label; "undated" for a scene without one), over a
  track of one tick per step (scenes tall, events short; click to
  jump). A new view starts at the end of the story. Switching order
  stays at the same scene or event if the other order has it, else at
  the same index. The view state keeps the order, the step (`start`,
  `scene:<id>`, `event:<id>`), and the selected fact and character.
- **Setting a state** (Enter's menu, or `1`–`5` directly): the change
  that takes effect at this step gets the new state, keeping its anchor
  (an event's change stays at the event in reading order), source and
  note, and its belief only for suspects and believes otherwise;
  otherwise a change anchored to the step is added after the changes
  placed before it; the state already in effect changes nothing. A
  character new to the fact gets a `[[state]]` before the reader's. The
  menu, and Delete, also remove the change at this step (and the
  character's `[[state]]` with their last change).
- **Keys.** Left from the first column selects the fact itself (Enter
  opens it); Ctrl+Enter (`gf`) opens the fact from any cell, F12 (`gd`)
  the column's character; Ctrl+Home/End (`gg`, `G`/`ge`) go to the first
  and last fact. Escape closes the menu. Selecting a fact tells the
  inspector. Its knowledge states follow the scrubber's step and order.
