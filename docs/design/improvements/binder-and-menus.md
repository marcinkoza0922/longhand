# Binder and menus (milestone 30, planned)

Start with the View menu regression. Each change below can ship on its own.

## Reopen the binder

In a new project, focus the binder with `Ctrl+1`, click **View › Binder**
and open View again. The binder has collapsed, Binder and several other
commands are grey, and a second click cannot bring it back. The same
clicks work with the editor focused. The rail still works.

Reproduced with the Standard keymap at the default window size. Run once
with the initial `ctrl-1` and once without it.

```sh
cargo xtask shot --new --keys 'ctrl-1 click:168,15 click:190,44 click:168,15 click:190,44'
```

The [menu bar](../ui/menus.md#the-menu-bar) checks actions against the
focus it took over. Trace that focus through closing the menu and hiding
the panel. Return the keyboard to the active document, or the workspace
if nothing is open. A hidden panel must never be the target for the next
menu. Keep the existing rules for [layouts and focus mode](layouts.md).

**Check** with window tests that open the actual menu twice using clicks
and the keyboard. Start in the tree, its filter, a scene and an empty
workspace. Check enabled items, restored width and where typing goes.
Repeat for Inspector and Bottom Panel. Calling the toggle directly misses
the failure.

## Commands that need a selection

Today Comment and Suggestion can take the word under the cursor.
Require highlighted scene prose for both. A caret inside a word, a
selection in the other pane or text selected in a title field cannot
provide the passage.

- Grey out **Format › Comment** and **Suggestion** and the inspector’s
  Add comment button. Give disabled buttons a hint to select scene text.
  The context menu can omit unavailable commands as it does today.
- Use one check in the menu, [palette](../ui/keymaps.md#what-the-palette-lists),
  inspector and handlers. A shortcut with no selection explains what to
  select. Opening a menu must preserve the selection it acts on.
- Check other commands against their own requirements, including Move
  selection to cuts and Send selection to notes. Keep word actions such
  as Add to Codex, replies to existing comments and insertion of a scene
  break working at the cursor. Avoid changing the shared word lookup.

**Check** all three keymaps and editor views. Select one character,
select across emphasis, clear the selection, then switch panes. Verify
the dialog quotes exactly the highlighted passage and that no command
can use a stale selection.

## Add to the row in front of you

Remove the **+** beside the project title. It offers every kind of item
but the selection that determines the destination might be out of sight.
Keep the title, settings gear, collapse button and [row buttons](../ui/binder.md).
The row under the pointer supplies the destination even when a different
item was selected. Keep the menu bar, keys and palette available.

**Codex +** goes straight to **New entry…**. The Codex row’s context
menu uses the same single creation command. A type or group’s own **+**
still goes directly to the name field for that type and group.

- The searchable list shows every type, including hidden empty ones.
  Give **New type…** a visible button with keyboard access even before
  typing. Keep the current shortcut of typing a new type name. After
  defining a type, continue making the entry with that type selected.
  Cancelling an unfinished type leaves the picker as it was.
- Include **Calendar** as a choice that opens the calendar editor. Keep
  [calendar files and behavior](../sections/codex.md#calendars), including
  the Calendars group once populated. Entity reference pickers, note
  templates and Add to Codex from prose still offer only valid entity
  types. Keep the direct New type and New calendar commands bindable.

**Check** a blank Codex, a selected character group and an unrelated
open sheet. Add a hidden type’s first entry, define a new type, then
create a calendar. Check the destination and focus after each operation.

## A name for Story

Use **Story Tools** as the working name. The row leads to Timeline,
Knowledge, Threads, Findings and Progress. “Continuity” describes only
some of these and already names a section of the inspector. “Story Tools”
also leaves room for looking at a book’s progress.

Keep the [single row and view switcher](../ui/views/story-switcher.md).
Use the name in the binder, menu bar, view picker, recent items and help.
Keep “Story” searchable, existing bindings, IDs, saved views and agent
tools intact. Check whether a new writer can find both the timeline and
Progress without being told where to click.
