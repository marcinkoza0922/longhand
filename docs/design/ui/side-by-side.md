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
- Every pane has a header with its title and the three manuscript views.
  Show the enclosing sections, folders or Codex types before the title,
  omitting the binder root. In Continuous draft, use the active inline
  scene or the first scene at the top of the page. Shorten the path when
  it exceeds 24 rem or the available space. Drop it before truncating the
  title and keep the full path in the tooltip.
  The active pane has Back and Forward. With one pane, **Split pane** opens
  a menu. With two, each has a close button and the inactive title is muted.
  Unsaved work is marked in its pane.

In a single scene, **Previous scene** and **Next scene** stop at the
ends of the current manuscript. When editing with neighbouring excerpts,
the current Continuous draft scope also limits the available scenes.

Each document pane has [navigation controls](../improvements/document-navigation.md)
on the desk or in its header. In a narrow header, **Document navigation**
holds all six actions. View › Navigation Controls applies to both
panes. Focus mode hides the controls temporarily. The document buttons
open at the beginning, including when the destination is already beside
the source. The scene commands keep their usual position rules.

## Ways in and out

| | Standard | Helix and Vim |
|---|---|---|
| Open to the side, in the binder and the pickers | `Ctrl+Enter` | the same, or `Ctrl+W v` |
| Open the entry at the cursor to the side | `Shift+F12` | the same, or `Ctrl+W f` |
| Go to the other pane | `F6` | the same, or `Ctrl+W w` |
| Close pane | `Ctrl+W` | `Ctrl+W q` or `Ctrl+W c` |

- **Split pane** offers Corkboard, Outline, Style sheet and a searchable
  document list. The original document stays on the left. View › Split
  Pane and the palette open the list directly. When both panes are in use
  the list names the destination pane.
- Right-clicking in the binder leaves the current page alone. **Open in
  right pane** or **Open in left pane** acts on that row. On the current
  document, choose a companion. For a binder preview reached with arrow
  keys, Ctrl+Enter restores the previous page alongside the preview when
  available. Ctrl-click on a name's card or a picker item opens it beside
  the page too.
- Closing a pane keeps its document as it was left, like going to another.

## Room for both

- The line between them can be dragged; the left one's share is kept.
- Two panes take 320 px each before the binder and the inspector get more than
  their least width. A narrower window shows the pane that leads and both
  titles as switch buttons. **Show side by side** temporarily collapses
  sidebars if that lets both fit. The normal layout returns when the window
  widens, a pane closes or the writer brings back a sidebar.
- Focus mode shows the pane that leads.
- Both panes are in the UI state (`beside`, `lead_right`, `pane_split`).

## How it works

`workspace/pane.rs`. The rest of the workspace deals with one pane, the one
that leads (`Workspace::pane`). Going to the other swaps them. Draft prose
is saved on switching panes. Editorial drafts stay unsaved through F6 and
ask to Save, Keep editing or Discard before leaving the document.
When the project changes the other pane is
marked, and before the next frame it gets what changed around it (links,
cards, marks), or opens anew if its own text did.

The exception is a document that couldn't be saved. It keeps its edits in its
pane, whose header says so, and closing the project asks about it.

[Story views](views/story-switcher.md) can share the window. Each pane has its own controls.
