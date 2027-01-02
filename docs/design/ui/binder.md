# The binder with the pointer

The binder's commands act on its selection, from a key, a menu or the
palette. Milestone 18 added two ways that need none of these to be known:
a **+** on what can hold something, and dragging. What the binder lists is
in [its sections](../sections/README.md).

Editing an item in the tree requires a visible row that supports the command. A group
or empty result cannot pass a move, rename or deletion to an
open document. A right-click menu resolves its own row by ID again when
the writer chooses a command. Opening the menu leaves navigation alone.
Right-click menus stay lean: every manuscript folder offers
**New document** and **New folder**, while Codex types offer **New …**
for their entries. Manuscript rows offer **Rename…**, **Item settings…**,
**Move to…**, **Convert to folder**
(on documents), item-specific actions and **Delete…** (omitting **Change
ID…**, **Move up/down** and **New type…** from rows).

**Manuscript fields…** opens the Folder and Document planning fields.
**Item settings…** groups the title, opening, contents visibility,
draft inclusion and optional non-enforcing
[hint](../sections/manuscript-levels.md#collation-hints) on a folder or
document. **Include in draft** toggles subtree exclusion without deleting
the item or clearing its hint. **Convert to folder** keeps the document as
its first child. **Manage schemas…** on Codex opens
[Schemas](novel-settings.md#the-pages). Enter on a Codex type opens the same
dialog above the current document. It keeps both panes in place.

Typing a filter highlights a match without previewing it. Enter takes
the keyboard to the results when there are any. Ctrl+Enter opens a
match in the other pane. With no matches, show **Clear filter** and
leave focus in the filter. If Undo restores a hidden row, offer to
reveal it by clearing the filter.

## "+"

- **Beside Filter** on the Manuscript tab, a permanent **+** offers
  **New document…** and **New folder…**. The creation dialog shows a
  searchable **Folder** tree in [manuscript order](../sections/manuscript-levels.md#folders-and-documents).
  Start inside the selected folder, beside the selected document or
  at **Top level** when neither applies. Include collapsed and filtered
  folders and show the chosen path. Recompute the suggested collation
  hint for that folder until the writer chooses one explicitly.
- **On a row** that can hold something: any manuscript folder, the
  Codex, its types and subtypes (including Events), Calendars, Notes and its
  folders, and [Research](../improvements/research-and-history.md) and its
  folders. It shows with the pointer on the row and on the selected row, at
  the right of the count.
- It adds to *that* row, whatever was selected: pressing it selects the row
  first, then runs the row's own "New…" command. A manuscript folder offers
  **New document** and **New folder**.
- **Codex** opens [New entry…](../sections/codex.md#types-with-no-entries)
  directly. The project header keeps the title, gear and collapse button.
  [Milestone 30](../improvements/binder-and-menus.md) removed its **+**
  because it could act on a selection scrolled out of sight.
- The tooltip names the command and its key. What each row offers is one
  list (`binder_panel/adding.rs`), which the right-click menus use too.

## Dragging

**What lands where** (`binder_panel/landing.rs`):

| Dragged | Lands |
|---|---|
| A document, also an unplaced one | Before or after any item, or into any folder |
| A folder | Before or after any item, or into any other folder (except its own descendants) |
| An entry | In a subtype of its type, or in none, on the type's row |
| A note or a folder | In a folder, or at the top of Notes |

- The middle half of a document or note accepts another of the same kind.
  A brief border fade marks the target. **Prepend** and **Append** show
  the two reading orders and preserve the target. **Create folder** puts
  the target first and keeps both files. The outer quarters retain the
  usual placement behavior. The center works with a filter on.
- **Consolidate folder…** appears only for nonempty flat folders of documents
  or notes. It previews the complete folder in binder order and replaces it
  with a file named after the folder. Notes include full file text. Manuscript
  combinations follow the [scene merge rules](../editor/split-and-merge.md).
  All three drop choices and consolidation are single binder undo steps.
- Entries and notes are sorted by name, so they go *into* something and
  never between two rows. An entry's row stands for its group there, and a
  note's for its folder.
- **A section over what another holds** goes after that other one: a
  chapter is mostly its scenes, so that is where the pointer is. A part
  dragged over a chapter goes by the part the chapter is in. On a row that
  could both hold it and stand beside it, the top quarter is before it and
  the rest is in it.
- **A line** shows where it would go, as deep in the tree as it would be,
  or the row is lit if it would go inside. Where the levels don't allow it,
  or nothing would change, nothing shows, and letting go does nothing.
- **With a filter on**, only dropping into a row works: the order isn't all
  in view.
- Resting on a collapsed row for 0.6 s opens it, and the list scrolls with
  the pointer within 24 px of its top or bottom. Escape cancels, as does
  letting go outside the list.
- A press becomes a drag after the pointer has moved 2 px (GPUI's own
  threshold), and a press that does isn't a click, so clicking never moves
  anything and dragging never opens anything.
- A move is the same one that Move to… or `Alt+Up` makes, in one step, and
  what moved is selected. If the move changes what the reader or a POV
  knows, [a preview](../improvements/story-continuity.md#before-moving)
  asks first. See [Undo](#undo).

One row at a time. Selecting several was left out: the binder's selection
is what every command acts on, and each would need to say what it does with
many.

The row under the pointer is worked out from the pointer's place in the
list, not by each row for itself, because the list also scrolls under a
pointer that rests. In the core, `Structure::move_section_beside` puts a
section before or after another; the rest was there.

At a valid insertion line, the neighboring rows ease apart over 120 ms.
The line follows the subtree boundary and the row positions used to
resolve the drop stay fixed. With reduced motion, show just the line.

## Undo

**Undo** in the status bar follows a move, a change of group or a deletion.
**Edit → Undo Binder Change** reaches back one step at a time until the
project closes. `Ctrl+Z` does the same in the tree, on the corkboard and
in the outline. In a text field the same key still undoes typing. Dragging,
the keyboard and the menus use the same stack.

- Every deletion asks for confirmation. If edits can't be saved, ask about
  those first. Identify a scene by its binder label, including its opening
  words when untitled. Cancelling keeps the item and adds no undo step.
- A deletion checks that the snapshot holds each file that will go.
  Undo reads those files from that commit, including a scene's annotations,
  and restores the original order. Empty note folders are
  remembered separately because Git doesn't store them.
- A reorder keeps the previous manuscript order, a group change the
  previous sheet. A move within Notes reverses the rename, including any
  number added to avoid a taken name. Moves between Notes and the Codex
  restore the original file and remove the new one.
- Undo checks all affected paths before writing. If a file has changed
  since or an old path has been taken, the whole undo stops and the status
  bar says why. Other files can change freely. Undo commits the result
  separately, then the next older change is available.
