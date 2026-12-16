# Usability (milestone 21, planned)

The largest of the six: the editor area stops being one document at a time,
and the manuscript gets views of its own. In this order, and each step can
ship alone.

## 1. Side-by-side panes

**Today.** The [layout](../ui/README.md#layout) promises tabs and splits, but
the workspace has one open document, with one pending save and one save
state. Looking up a character means leaving the scene.

**Plan.**

- **Two panes at most**, side by side, with a divider that can be dragged.
  Each has its own document and [sheet](../ui/page-and-panels.md). What the
  workspace keeps for the open document moves into the pane.
- **Ways in**: **Open to the side** in the binder's menu and the editor's
  context menu on a name, and a modifier with Enter in the binder and the
  pickers. **Close pane** and **Focus other pane** are commands with keys.
- **The pane with the keyboard leads**: the binder's selection, the
  inspector, the status bar and the bottom panel follow it. What opens,
  opens there.
- Focus mode shows only that pane. Both panes are kept in UI state. A window
  too narrow for two shows the one with the keyboard.

**To settle.** Tabs (proposed: none; Go to recent… and Back do their work);
the same document in both panes (proposed: not at first, opening it goes to
the pane it is in).

## 2. Back and Forward

**Today.** Following a name, a search result or a finding has no way back
but Go to recent…. Only the manual has Back and Forward.

**Plan.** Each pane remembers the places visited, as document and cursor,
and **Back** and **Forward** go through them: `Alt+Left` and `Alt+Right` in
Standard, as in the manual, `Ctrl+O` and `Ctrl+I` in normal mode in Helix
and Vim, the mouse's side buttons, and the Go menu. Inside the manual they
stay the manual's. Looking through the binder with the arrow keys doesn't
count: a place is kept once the writer types, clicks or moves the cursor in
it.

## 3. The corkboard and the outline

**Today.** Designed in [Views](../ui/views/README.md), not built. Planning is
done in the binder, which shows titles and word counts only.

**Plan.**

- **The Manuscript document**, opened by clicking the name of the binder's
  Manuscript row, with a dropdown of views, as
  [settled for Story](../ui/views/story-switcher.md#settled-here-built-later).
- **Corkboard**: a card per scene, under its chapter's heading: title,
  synopsis (edited on the card), POV, status, thread colors, words against
  the goal. Cards are dragged, or moved with `Alt` and the arrows, through
  the same code as the [binder's](first-fixes.md#drag-and-drop-in-the-binder).
- **Outline**: a table of scenes with status, POV, synopsis, goal, words,
  time and threads, edited in place. Sorting by a column changes the view,
  never the manuscript.
- The inspector follows the selected scene. Both views join the choices of
  [what opens with a project](../ui/README.md#startup).

**To settle.** Whether chapters and parts get a synopsis, which
`structure.toml` has no place for today.

## 4. Splitting and merging scenes

**Today.** Splitting is cutting, making a scene and pasting. Comments and
revision marks on the moved text are orphaned.

**Plan.**

- **Split scene here**: the text after the cursor becomes a new scene right
  after this one, with its annotations, the status and the POV.
- **Merge with next scene…**: joins the two, with a scene break between them
  or not, and their annotations.
- What refers to a merged scene follows it: events shown in it, facts and
  findings anchored to it, times relative to it, threads.
- Each is one commit, after a snapshot. Words that only moved between scenes
  don't count as written or removed in the [session](../editor/writing-aids.md).

**To settle.** Which scene a finding's passage or an event belongs to after
a split, when its text doesn't say (proposed: the first).

## 5. Reading a chapter whole

**Today.** A chapter can only be read scene by scene, or exported.

**Plan.** Clicking a chapter's or a part's name in the binder opens it as one
page: its scenes one after the other, as in Rendered, with a quiet heading
for each. It is for reading: Enter or a double-click opens the scene at that
place, and Back returns. It is a third view of the Manuscript document, so
the whole novel can be read the same way.

**To settle.** Editing there (proposed: later; one page over several files,
each with its own undo and annotations, is a project of its own).

## 6. Help with dates

**Today.** Time is typed as `1182-01-14T18:00` or `after the-wedding + 2d`.
Under it is "14 Thaw 1182 AC, 18:00", a form that can't be typed.

**Plan.** The field also reads dates as the app writes them, with the
calendar's month names. A button beside it opens a small panel: **On a
date** (the calendar's own years, months and days, and an hour), **Between**,
or **After or before** an event or scene, picked by name. The panel writes
the same text, so files and typing don't change. It is in the scene form,
the event sheet and the Codex's date fields.
