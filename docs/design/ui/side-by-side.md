# Two panes side by side (milestone 21, done)

The editor area shows one document, or two beside each other, so that a
character can be looked up without leaving the scene. There are two panes at
most and no tabs: [Back and Forward](back-and-forward.md) and Go to recent…
do their work.

## What a pane is

- Each has its own document, save state, sheet, and places to go back to.
- **The pane with the keyboard leads.** The binder's selection, the
  inspector, the status bar, the bottom panel and the commands are about its
  document, and what opens, opens there. A click anywhere in the other pane
  makes that one lead before the click does anything.
- **A document is in one pane at a time.** Opening one that is in the other
  pane goes there. Moving through the binder with the arrows doesn't: what is
  in sight already stays where it is, until Enter.
- With two, each has a header: its document's title (muted in the pane that
  doesn't lead), "Not saved" if its edits couldn't be, and a button to close
  it. One pane has no header.

## Ways in and out

| | Standard | Helix and Vim |
|---|---|---|
| Open to the side, in the binder and the pickers | `Ctrl+Enter` | the same, or `Ctrl+W v` |
| Open the entry at the cursor to the side | `Shift+F12` | the same, or `Ctrl+W f` |
| Go to the other pane | `F6` | the same, or `Ctrl+W w` |
| Close pane | `Ctrl+W` | `Ctrl+W q` or `Ctrl+W c` |

- The binder's menu starts with Open to the side on every row that opens, and
  the editor's has it on a name. `Ctrl` with a click does it on a name's card
  and in a picker. Pickers of places to go say so under the list.
- **Open to the side on the open document** moves it there, and this pane goes
  back to where the writer was before. That is also what happens from the
  binder's menu, since a right-click selects the row first. With nowhere to go
  back to, a message says so.
- Closing a pane keeps its document as it was left, like going to another.

## Room for both

- The line between them can be dragged; the left one's share is kept.
- Two panes take 320 px each before the binder and the inspector get more than
  their least width. A window without room for that shows the pane that leads,
  and the other is back when there is room.
- Focus mode shows the pane that leads.
- Both panes are in the UI state (`beside`, `lead_right`, `pane_split`).

## How it works

`workspace/pane.rs`. The rest of the workspace deals with one pane, the one
that leads (`Workspace::pane`); going to the other swaps them. The document
beside is always saved, since the lead is saved before it is left, so it
needs no attention while the writer types. When the project changes it is
marked, and before the next frame it gets what changed around it (links,
cards, marks), or opens anew if its own text did.

The exception is a document that couldn't be saved. It keeps its edits in its
pane, whose header says so, and closing the project asks about it.

The Story Tools document's views can be side by side too, so each has its own
[switcher](views/story-switcher.md).
