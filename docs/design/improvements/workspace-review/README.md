# Working in the manuscript

**UX review · 17 December 2026 · baseline before the workspace changes**

This review records the original issues and design proposals. For the
current behavior see [binder actions](../../ui/binder.md),
[pane navigation](../../ui/side-by-side.md), [planning](../../ui/views/manuscript.md),
[editorial guidance](../editorial-guidelines.md), [project search](../../editor/find-replace.md)
and [datasets](../datasets.md).

Start with a writer halfway through *Arrival*. They want to check a spelling,
see how the next chapter fits together and return to the same sentence.
Today they can open a menu and lose the sentence, choose a column and lose
sight of the table, or press Delete on a group and lose the scene.

I tried these tasks on disposable copies of [Harbour](../../sample-novel.md)
and inspected the handlers. These are observations from the app and design
recommendations. How often writers encounter each problem still needs testing.

- [Evidence and reproduction steps](evidence.md) gives the keystrokes, file checks and code behind the findings.

## Proposed order

| When | Work | Reason |
|---|---|---|
| First | Guard binder commands, validate whole edits, protect unsaved guidance | These can change or discard work the writer meant to keep. |
| Next | Make views and splits visible, replace Columns, keep the active cell visible | A writer can plan beside a first scene without knowing a shortcut. These changes can ship independently. |
| Then | Open Editorial in panes, share planning controls, fix narrow layouts | Editorial needs the same navigation and save protections as other documents. Try the controls in Outline before reusing them. |
| Follow up | Clarify search scope, rule creation and export counts | Each can be tested with a concrete question about the book. |

## Protect the writer’s work

### 1. Delete can act on a scene the binder never selected

With *Arrival* open, select **Project** or expand **Editorial** and press
Delete. Longhand deletes *Arrival*. The same thing happens after filtering
the binder to zero results and pressing Enter, then Delete. The book falls
from 821 words to 297. Undo restored the scene and annotations, but the
empty filter still hid the restored scene.

**Give each command an explicit target.** In the tree, require a visible
row that supports the action. An empty result or a group with no Delete
action must leave the book alone. In a planning view, use the selected
card or row. In the editor, use the active document for supported commands.
Check again when running the action, including from menus and the palette.
Apply this to Rename, Move and Change ID too.

Keep [one-step Undo](../../ui/binder.md#undo) for intentional scene deletion.
If a filter hides the restored item, offer **Reveal Arrival**. With no
results, keep typing focus in the filter and show **No matches · Clear filter**.

### 2. An invalid goal can still change the saved goal

Replace 1,500 with `20x`, one key at a time. The outline reports an error
while the inspector already says **524 of 20 — goal reached**. The file
contains 20. The inspector has the same problem. In a title cell, Escape
keeps the new title. In the Status picker, opening **Draft** and pressing
Enter immediately changes it to **Idea**.

Keep a draft value for each cell edit. Apply a complete valid value on
Enter, Tab or leaving the cell. On invalid Enter, keep the error at the
cell. On invalid blur, retain the old value and explain what was kept.
Escape cancels the cell edit. Use the same rule for validated inspector
fields. Keep prose autosave. Open short lists such as Status at the current
value, anchored to the cell, as in the inspector.

### 3. Repeated Escape can throw away a style sheet

In the style sheet, Ctrl+S left the text unwritten. The first Escape
warned, the second discarded the changes. **Save** and Ctrl+Enter write
the file and close the dialog.

Give the focused document its own **Unsaved** or **Saved** indicator.
Save and Ctrl+S should write it in place. Keep Ctrl+Enter working.
When leaving with changes, offer **Save**, **Keep editing** and **Discard
changes**. Escape always chooses Keep editing. A failed save keeps the
draft available. Apply the same discard rule to unsaved Rules.

## Make the workspace visible

### 4. Where are the cards?

**Project** looks like a folder. Its name opens whichever view was used
last. Its arrow expands the tree. The **View** menu and shortcuts work,
but even typing “corkboard” in the binder returns a blank panel.

Try a compact row above the active document, visible from the first scene.
Use the existing view commands and show the current destination as selected.

```text
  ←  →    Arrival                     Corkboard    Outline    Read    Split pane ▾
```

Keep the name and arrow behavior in the binder. Include the three views
in filtered results, with “cards” as an alias. Carry the selected scene
and [book scope](../../ui/views/manuscript.md#ways-in) through a switch.
Back returns to the sentence. Use **Read** consistently for the editable
sequence and **Reading mode** for the compiled book.

In a narrow pane, fold the three choices into **Views ▾** labelled with the
current view when applicable. Keep Split accessible. Reuse this space for
the existing pane title and close control when split. Avoid a second copy
of the manuscript view switcher. Hide the row in focus and Reading modes.

### 5. A second pane should work on the first page

**Open to the Side** is in View as well as the binder menu. On the first
open scene it can report “there is nothing to put beside it.” Right-clicking
*The Lantern* and cancelling already replaces *Arrival* with *The Lantern*.

- **Split pane ▾** offers **Corkboard**, **Outline**, **Style sheet** and
  **Choose document…** with searchable scene, entry, note and view names.
  Open the choice on the right. Keep the original page and cursor on the
  left. No previous document is required.
- Right-click targets its row without navigating. Call the action **Open
  in right pane** or **Open in left pane** as appropriate. For the current
  document, offer the same choice of a companion. Keep Ctrl+Enter.
- Keep the [two-pane limit](../../ui/side-by-side.md). With two panes,
  identify the destination before replacing anything. Focus an already
  open document in its pane. Preserve unsaved edits, Back and close controls.
- At 940 × 640, opening a scene beside Outline shows only the scene. F6
  brings Outline back. Show both titles as switch buttons when only one
  fits, with **Show side by side** offering to collapse a sidebar
  temporarily. Restore the previous widths when space returns.

### 6. Editorial should behave like the rest of the binder

The five rows open dialogs. Right-clicking **Style sheet** offers **New
part**, **New chapter** and **New scene**. Looking up a convention blocks
the page where the writer wants to use it.

Open [Style sheet, Standing instructions and Agent instructions](../editorial-guidelines.md)
as named documents in the active pane. Give them **Open in right pane**,
Back, Recent, Go to anything and normal focus behavior. Keep Markdown
preview, Save a copy, external-edit checks and the read-only generated
block. Opening a blank document must create no files.

Open [Checks](../editorial-checks.md) and [Rules](../local-rules.md) as
working views with a named source scene. Keep a selected passage available
when focus moves, recheck it before adding a finding and show when it has
changed. Keep the scope explicit. A missing scene must never broaden a
check to the whole book.

## Keep the plan in sight

### 7. Columns should show what is visible

With eight built-in columns, the current 47 choices mix visibility,
presets, moves, widths and wrapping. “Status  Hide” describes the next
action. The writer has to infer the current state and reopen for each change.

Open **Columns ▾** directly below the button, with no dimming or transition.
For example, after hiding Goal and Time the list would look like this.

```text
  Columns ▾
  ┌──────────────────────────┐
  │ ☑ Scene    Always shown  │
  │ ☑ Status                 │
  │ ☑ POV                    │
  │ ☑ Synopsis               │
  │ ☐ Goal                   │
  │ ☑ Words                  │
  │ ☐ Time                   │
  │ ☑ Threads                │
  ├──────────────────────────┤
  │ Compact outline          │
  │ Show all columns         │
  └──────────────────────────┘
```

Use real labelled checkboxes. Disable Scene. Keep rows in place while
toggling, update the table immediately and leave the dropdown open.
Include custom fields, search for long lists, arrow navigation and Space.
**C** opens it. Escape returns to the table and preserves the changes.
Clicking outside dismisses it. Keep each column’s order and width when
hidden. Put move, width and wrap in a keyboard-accessible heading menu.

### 8. The active cell and even the sort can disappear

Move right to Threads and sort. At 1280 × 820 the rows change order, but
the selected cell and sort arrow are offscreen. Chapter and scene titles
compete for the same small space. Splitting the window also clips Legend.

Scroll horizontally to reveal the active cell, show a scrollbar when
needed and keep scene names visible. In sorted rows put the chapter below
the scene name. Show **Threads ↑ · Restore manuscript order** above the
table even when scrolled. Hiding the sort column should still clear sorting.
Move whole toolbar actions into **More ▾** before any label gets clipped.

### 9. Similar choices give different feedback

| Task | Current friction | Proposed behavior |
|---|---|---|
| Filter Mara’s drafts | The picker closes after Mara. Reopening puts Clear filters first. | Keep the filters open with live counts, one choice per POV or status, and removable filters above the results. Keep filters shared between cards and rows. |
| Choose card details | Show and Hide repeat the column picker pattern. | Reuse checkboxes with move controls. Name the regular or compact card layout being changed. |
| Choose dataset columns | After Show all, every check disappears. Picking POV leaves only POV and the source action. | Show the effective selection. Unchecking POV removes only POV. Respect grouping and the column limit. |

## Other places to check

| Observation | Proposed fix and check |
|---|---|
| Go to anything finds manual pages for “style sheet”. Find in Project › Everything misses a word saved in that sheet. | Rank exact document names first. Label search scopes with their contents. Add read-only Editorial search and keep bulk replacement away from managed text. |
| Checks shows *Arrival* checked twice while reporting one scene. Rules asks the writer to edit TOML. | Mark **Current** on one row in the tree. Give a phrase rule fields for the phrase and preferred spelling, with a preview and an advanced text editor. |
| At 940 × 640 Review has room for Accept but barely any of the change. History clips its comparison control at 1024 × 690. | Switch to a full-width detail page with Back to list when space runs out. Verify the complete change and both decisions are reachable with both sidebars open. |
| Export shows 799 words beside a workspace count of 821. At 1024 × 690 the explanation is below the preview and Options is cut off. | Put **Exported words**, selection and exclusions beside the total. Show where each column scrolls. A writer should be able to explain the difference before exporting. |

## Test the proposal with writers

Ask someone new to rearrange two scenes as cards, compare the outline
with the opening paragraph, hide three columns and look up the house
spelling while typing. Give no menu names or shortcuts. Record first clicks,
unexpected changes of document, repeated openings and requests for help.
Check that they return to the same passage with undo intact.

Repeat on a long draft and a two-book project, with the keyboard alone
and with a pointer. Check Standard, Helix and Vim, a narrow split, a dark
theme and long field names. Treat an unintended file change as a failure
even if the writer recovers it.
