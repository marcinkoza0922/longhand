# Writing and Reviewing layouts (milestone 29, superseded)

> **Superseded (UI simplification, Phase 1):** The dual Writing / Reviewing
> layout switcher and per-layout spacing overrides were removed to reduce
> mode complexity. New projects now start quiet by default (inspector closed,
> bottom panel closed, [Clean page](../editor/README.md#clean-page) on), and
> writers toggle panels and marks directly. Prose line length and spacing are
> configured in [Settings › Appearance](../ui/settings.md#the-pages).

In *Harbour*, open *Arrival*. Select a sentence by a comment, press
`Ctrl+K L` and keep writing. The binder stays and the marks disappear.
Press it again to review the comment. The comment still follows the passage,
including edits made while its mark was hidden. This answers
[Can the page stay quiet?](novelist-review.md#can-the-page-stay-quiet).

## Switching

**View › Layout** offers Writing, Reviewing, Switch Layout and Line Length
and Spacing. The current layout is checked. Clicking its name in the status
bar switches to the other. All four commands are in the palette and can
be bound separately. `Ctrl+K L` switches in all three keymaps.

- **Writing** starts with the binder and [Clean page](../editor/README.md#clean-page)
  on and the inspector and bottom panel closed. **Start writing** chooses it.
- **Reviewing** initially shows both side panels and every kind of mark.
  The bottom panel starts closed. Other starts use Reviewing, including
  opening an older project with its existing choices intact.
- Each remembers [panel sizes and visibility](../ui/page-and-panels.md#collapsible-sidebars),
  the bottom tab, Clean page and the individual marks. The inspector
  still steps aside on a page with nothing to inspect. If the panel with
  the keyboard disappears, the keyboard returns to the document.
- The [two panes](../ui/side-by-side.md) switch together. Their documents,
  split, navigation, selections, undo and zoom stay. The
  Review tab and the Reviewing layout can be used independently.
- [Focus mode](../editor/writing-aids.md) stays on across a switch. Leaving
  it reveals the selected layout. Temporary panel visibility and Clean page
  in focus mode don't replace the choices saved for either layout.

## Line length and spacing

The dialog changes the current layout in this novel. A blank field follows
[Settings › Appearance](../ui/settings.md#the-pages), including later changes.
The hint shows the inherited value. Use settings clears all three fields,
Cancel discards the changes and Apply checks them against the ranges used
in Settings. The choices affect prose in the editor and Read. Source keeps
its full blank lines. Focus mode uses at least the layout's line length.

## Keeping the place

Before switching or changing spacing, each open prose editor remembers the
cursor's byte offset, its side of a wrap and the row's height from the top
of the viewport. With the cursor out of sight, it follows a row near the
middle instead. The vendored editor resolves that position after wrapping
and measuring paragraph gaps, before painting. It keeps the row as close
to the old height as the new viewport and scroll range allow.

## Storage

The project's local `ui.toml` stores `layout`, keeps the active panel and
mark keys at the top level and adds a `spacing` table for overrides.
`other_layout` holds the inactive choices. Older files without `layout`
load as Reviewing. The project format stays at 4.

The window tests in `crates/longhand/src/workspace/tests/layout.rs` cover
old state, switching and reopening, focus mode, comments and undo, the
dialog and selection position in a long scene. The panel tests drag the
same edge to different widths in each layout.
