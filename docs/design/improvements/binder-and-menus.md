# Binder and menus (milestone 30, done)

[Unified review](unified-review/README.md) supersedes the feedback workflow, vocabulary and tool names in this historical description.

## Reopen the binder

In a new project, focus the binder with `Ctrl+1`, click **View › Binder**
and open View again. Previously Binder and several other commands were
grey. The same clicks worked with the editor focused.

Repeat the original check with the Standard keymap at the default window
size, once with the initial `ctrl-1` and once without it. Both runs should
end with the binder open and the scene ready for typing.

```sh
cargo xtask shot --new --keys 'ctrl-1 click:168,15 click:190,44 click:168,15 click:190,44'
```

The [menu bar](../ui/menus.md#the-menu-bar) checks actions against the
focus it took over. On a click, the popup restored focus and the command
moved it out of the hidden panel. The bar then restored focus a second
time, back to that panel. The popup now handles restoration alone.
Hiding a focused panel leaves the keyboard in the active document, or
in the workspace if nothing is open. The rules for
[layouts and focus mode](layouts.md) stay the same.

Window tests open the actual menu twice with clicks and with keys. They
start in the tree, its filter, a scene and an empty workspace, check
enabled items, panel dimensions and where typing goes, and cover Inspector
and Bottom Panel too.

## Commands that need a selection

**Format › Comment** and **Suggestion** require highlighted prose in the
active scene. The caret alone, the other pane and the title field cannot
supply the passage. In Helix and Vim, entering Select mode explicitly
selects even a single character.

- The menus, [palette](../ui/keymaps.md#what-the-palette-lists), inspector
  and commands use the same selection rules. The context menu omits
  unavailable actions. The inspector disables Add comment with a hint.
  A shortcut without a selection explains what to select.
- Opening a menu preserves the passage. The prompt quotes all of it,
  omitting markup hidden in the current view. The anchor and editable
  replacement keep the original source. Before attaching a comment or
  suggestion, check the editor, range and source again.
- Move Selection to Cuts needs nonblank scene prose. Send Selection to
  Notes needs nonblank prose. Add to Codex and findings retain word
  lookup. Replies and scene breaks still work at the cursor.

Window tests cover the three keymaps, a single
character, emphasis, clearing the selection and switching panes.

## Add to the row in front of you

The project header keeps the title, settings and collapse buttons.
[Row buttons](../ui/binder.md) use the row under the pointer as the
destination even when another item was selected. The menu bar, keys and
palette remain available.

**Codex +** and **New entry…** on its context menu open the same
searchable picker. A type or group’s own **+** goes straight to the name
field for that destination.

- Every type appears, including hidden empty ones. Choose **New type…**
  (`Ctrl+N` in the picker) or type a new type name. Defining the type
  continues to its first entry. Canceling returns to the same search.
- **Calendar** opens the calendar editor. [Calendar files and the Calendars
  group](../sections/codex.md#calendars) stay as before. Entity references,
  note templates and Add to Codex from prose offer only entity types.
  New type and New calendar remain separate bindable commands.

Tests use the row controls, context menu and keyboard with an empty Codex,
a selected character group and another sheet open.

## A name for Story

**Story Tools** names the [single row and view switcher](../ui/views/story-switcher.md).
The row’s tooltip lists Timeline, Knowledge, Threads, Findings and Progress.
Filtering the binder by a view name finds the row even in a blank project.
The menu lists each view directly. Recent and Go to Anything use names
such as **Story Tools › Timeline**.

“Story” remains searchable. Bindings, IDs, saved views and agent tools
stay the same. Tests check search and navigation. In a usability session,
ask a new writer to find the timeline and Progress without prompting.
