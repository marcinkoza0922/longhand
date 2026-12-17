# The Manuscript document

Views of the novel as a whole: a **Corkboard** and an **Outline** to plan
in, and **Read**, the scenes one after another. They are one document with a
dropdown between its views, like [Story](story-switcher.md), and show the
same scenes in the same order as the binder: planning first and writing
first use the same data.

## Ways in

- **The binder.** A click on the name of the Project row opens the view
  shown last (the corkboard at first). A click on a part's or a chapter's
  name opens that section to read. The chevron shows or hides what is in
  them, as on every row.
- **Keys**: `Ctrl+Alt+V` then `C`, `O` or `R`; `leader v` and the same
  letters in Helix and Vim. The View menu, the palette, and Go to anything….
- **Startup**: `corkboard` and `outline` are among [what opens with a
  project](../README.md#startup).
- Each opens at the scene the writer comes from.
- In a [series](../../improvements/multiple-manuscripts.md), a manuscript
  section opens Read and keeps its scope when switching to the corkboard
  or outline. The header names the scope in each pane.

## What the three have in common

- **The selected scene is selected everywhere**: in the binder, in the
  inspector, and for every command about a scene (rename, delete, move,
  merge). The binder doesn't open it: a click on its name there does.
- **They hold no edits.** A change is handed to the workspace at once
  (`StoryEvent::SceneMeta`), as from the inspector, and written after the
  same pause. The view and the inspector show it before it is written.
- A view that is left keeps its scroll, selection and sorting; the sorting
  is in the UI state too.
- Scenes in no section are at the end, under **Unplaced**.

## Filtering scenes

On the corkboard and outline, **Filter…** (`F`) opens a searchable list
of POVs and threads in use, statuses and **Missing synopsis**. Combine
one of each. Each new choice previews how many scenes would match.
Pick a checked choice to remove it. The summary shows the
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

A card per scene under its section's heading: title, synopsis, status, POV,
a dot per thread (also those it is in through its events), and words against
the goal.

- **Compact** (`C`) fits more cards across and shows one line of synopsis.
  An edited card expands. The POV has a line of its own in both sizes.
- **The synopsis is edited on the card**: a click on it once the card is
  selected, or `Space` (`i` in Helix and Vim). `Escape` goes back to the
  cards. A double-click anywhere on the card, or `Enter`, opens the scene.
- **Cards are dragged**, with the binder's own code for where they land: a
  line beside a card, or a chapter's heading lit for its end. Near the top
  or the bottom the board scrolls.
- **`Alt+Up` and `Alt+Down`** move a card earlier and later, the binder's
  Move up and Move down. The plan was `Alt` with all four arrows, but
  `Alt+Left` and `Alt+Right` are [Back and Forward](../back-and-forward.md).
- **New scene** goes after the selected card and stays on the board, with
  the keyboard in its synopsis: someone planning wants the next card, not
  the page.
- A click on a section's heading opens it to read.

**Card details…** (`D`) chooses and orders the scene fields on cards,
separately for compact and regular cards. Point for the full value and
click to edit. Both the corkboard and outline show section fields such
as a chapter synopsis under their heading. A click edits the field.

## The outline

A row per scene under its section's heading, with the columns Scene, Status,
POV, Synopsis, Goal, Words, Time and Threads.

- **Columns…** (`C`) hides or shows any column except Scene. **Compact
  outline** keeps Scene, Status, POV, Words and Threads. **Show all columns**
  restores the full table. The arrow keys skip hidden columns. Hiding the
  sorted column restores manuscript order. Scene fields start hidden.
  The picker can move, resize and wrap columns. Choices stay on the device
  for this project, keyed by the stable field key.
- **Cells are edited in place**: a click on the selected one, a double-click,
  or `Space` (`i`). Title, synopsis, goal and [time](README.md#times-as-text)
  are typed; status, POV and threads come from lists, the inspector's own.
  What doesn't parse isn't applied, and the cell says why. Words are counted,
  so they aren't edited.
- **Sorting** is by a click on a column's title or `S`: up, down, then the
  manuscript's order again. It changes the view, never the manuscript.
  Sorted, there are no headings, and each row names its chapter. Scenes with
  nothing in the column come last both ways. The chapter name opens
  the section. Sort scene fields by number, calendar time, choice order
  or display name. Break ties in manuscript order.
- A row keeps its place while one of its cells is edited, also when sorted by
  that column.

## Reading

The scenes of a chapter, a part or the whole novel on one page, as in
the scene editor, each under its title in small, quiet letters (parts and chapters
have proper ones).
[Chapter and scene templates](../../improvements/chapter-and-scene-templates.md)
control the heading and the marker before each subsequent written scene.
Read keeps empty scene labels available for editing.

- A double-click edits a scene at that word, `Enter` at the paragraph at the
  top of the page. Clicking a scene title edits from its beginning.
- Arrows and `Space` scroll; `[` and `]` go from scene to scene. The header
  has the words of what is on the page.
- A chapter's page is a document of its own, so two can be [side by
  side](../side-by-side.md), and it is in Go to recent….
- Comments, findings, spelling and revision marks appear only while editing.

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
`workspace/manuscript_doc.rs` opens the views, and `view_switcher.rs` is the
dropdown both documents use.
