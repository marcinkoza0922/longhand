# First fixes (milestone 18, done)

The five that writers meet every day, and the groundwork for later ones.
What was decided is in the part of the design each belongs to; this is why
they were made, and what was settled on the way.

## Undo and the cursor are kept

**Before.** Each scene opened in a new editor, so after going to another
scene and back the cursor was at the start and `Ctrl+Z` did nothing. The UI
state had one cursor, for the document open last.

**Now.** [Going back to a document](../editor/README.md#going-back-to-a-document).

**Settled.** 20 editors are kept. A change made from outside clears the
history rather than becoming a step to undo. Only the cursor survives a
restart, not the scroll position: the view scrolls to the cursor anyway.

## Menus that fit

**Before.** A menu of more than 20 items scrolled, at half the window's
height and at most 450 px. Settings, Novel Settings and Quit were out of
sight in File, with nothing to say so.

**Now.** A menu is as tall as it needs to be, and one that doesn't fit the
window shows that it goes on ([Menus](../ui/menus.md#the-menus)).

## Live preview by default

**Before.** A novel with no UI state opened in Source, so the first thing a
writer saw was `*marks*`.

**Now.** It opens in live preview, with a setting for the writer who wants
another view ([Three views of one
buffer](../editor/README.md#three-views-of-one-buffer)). A novel whose view
was chosen keeps it.

## "+" in the binder

**Before.** Everything was made from a right-click, a menu or a key.
Nothing in the binder showed that it could be added to.

**Now.** [A "+" on each row that can hold something](../ui/binder.md), and
one in the header.

## Drag and drop in the binder

**Before.** Order changed with `Alt+Up`, `Alt+Down` and **Move to…** only.

**Now.** [Scenes, sections, entries, notes and folders are
dragged](../ui/binder.md#dragging). The keyboard's commands stay.

**Settled.** One row at a time; selecting several is left for when there is
a need for it.

## Along the way

`cargo xtask shot` draws the app without a window, so checking a change by
eye doesn't take over the desktop. `--window` opens a real one.
