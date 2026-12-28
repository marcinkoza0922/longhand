# Keymaps

In Search results, Enter reveals a bookmark field or saved quotation
in the inspector and keeps focus in the list. Escape returns to the
page. Next and Previous search result from the editor focus the matched
field. See [Find and replace](../editor/find-replace.md).

**Open in browser…**, **Copy web address** and **Edit web address…** are bindable without default keys. Search for URL or
link in the palette. Use Menu or Shift+F10 in a Notes or Research link,
even with marks hidden. A selection must fit inside one link.

**Open bookmark source in browser…**, **Copy bookmark source address** and **Edit source…**
are bindable without default keys. They use the active bookmark even when
the caret is inside a link in its observations.

There are three keymap presets: **Standard** (CUA-style), **Helix** and
**Vim**. They are defined in TOML files and can be overridden per user.

```toml
# ~/.config/longhand/config.toml
[keymap]
preset = "helix"   # standard | helix | vim; also switchable from the palette
leader = "space"   # what `leader` means in keymap files
```

```toml
# ~/.config/longhand/keymap.toml: added after the preset, so it wins
[[section]]
context = "SceneEditor && mode == normal > Input"

[section.bindings]
"g w" = "workspace::Save"          # a command, by name
"ctrl-alt-q" = false               # unbind
"leader s" = ["picker::Scenes"]    # an action with an argument goes in the array
```

- Keymap files are layered: GPUI Kit's own bindings, then `standard.toml`,
  then `helix.toml` or `vim.toml` if chosen, then the user's file. A later
  binding wins in the same context; a deeper context always wins. Bad entries
  are reported and skipped, never fatal.
- In all three presets, `Ctrl+Alt+1` toggles the formatting toolbar and
  `Ctrl+Alt+2` toggles the editorial toolbar.
- Modal sections are written as `SceneEditor && mode == normal > Input`. The
  text field inside the editor is a deeper context than `SceneEditor`, and its
  own keys (`h`, `x`, …) would otherwise win. The mode (`normal`, `select`,
  `insert`, `operator`, `pending`) and a `count` are context keys.
- Modal editing applies in the prose editor and in list or tree panels:
  `j`/`k` to move, `/` to filter, and so on. In normal mode the caret is a
  block, keys that aren't bound do nothing (they never type), and the status
  bar shows the mode and any pending count or operator.
- Selection model: Helix-style motions select (`w` selects the word and the
  space after it); Vim-style motions move, and `v` starts a selection. Both
  treat the cursor as covering a character. `d`, `c`, `y` and `p` use the
  system clipboard. In Vim, a line deleted with `dd` or yanked with `yy`
  pastes as a line; Helix pastes after the selection, so lines selected with
  `x` paste as lines anyway.
- **Prose motions and text objects** live in `longhand-core` (`motion`), on
  the visible text: hidden Markdown markers are skipped, so `w` never lands on
  a `*`. Prose conventions:
  - An apostrophe between letters is part of the word (*didn't*, *Mara's*).
  - A sentence ends at `.`, `!`, `?` or `…` (with closing quotes) followed by
    a space, except after a common abbreviation (*Mr.*, *Dr.*, *St.*), or when
    the next word is lowercase: *“Is she here?” he asked* is one sentence.
  - A paragraph is a run of non-blank lines; `}`/`]p` go to paragraph starts.
  - Dialogue is a quoted span (curly or straight quotes); an unclosed quote
    runs to the end of its paragraph, as in multi-paragraph speech.
- **Text objects**: word (`w`), long word (`W`), sentence (`s`), paragraph
  (`p`), dialogue (`q` or `"`), line (`l`) and scene (`S`), inner or around.
  In Helix they follow `mi`/`ma` (`mis` selects a sentence); in Vim they
  follow an operator or `v` (`das`, `ciq`, `vip`).
- Vim departures, for prose: `V` selects the current line (like Helix `x`)
  rather than starting a line-wise visual mode; `o`/`O` open a new paragraph
  (a blank line between), since a single newline is not a paragraph break in
  Markdown.
- **Pickers** (Helix-style `space` leader; in Vim mode a configurable leader;
  in Standard mode Ctrl-chords):
  - scenes
  - entities
  - all objects
  - commands
  - annotations of the open scene (milestone 4)
  - recent items
- A **command palette** in every keymap (`Ctrl+Shift+P` in Standard, a leader
  key in Helix and Vim), plus a `:` command line in the modal keymaps. The
  `:` line is the palette itself, with exact aliases that win over fuzzy
  matches (`:w` saves, `:q` quits).
  - It lists **every command** in the app, with its keybinding in the active
    keymap and fuzzy matching on the name. With nothing typed it starts
    with [what fits](#what-the-palette-lists).
  - The palette lists every action in the app's command namespaces
    (`longhand`, `workspace`, `scene_editor`, `picker`). Modal
    editing primitives (`modal::NextWordStart`) and GPUI Kit's own actions
    can be bound but aren't listed. The palette, the keymap files and the menus all use
    the same command names.
  - Commands that need an argument (such as "Move to…") ask for
    it in the palette itself, with a second fuzzy list.
- The binder has a filter field (`Ctrl+F` or `/` in the tree): it narrows
  the tree to matching scenes and entities, keeping the chapters and types
  they're in; Enter moves to the results and Enter again opens the scene.
- In `Binder > Tree`, `Ctrl+V` on a Notes or Research root or folder reads
  one plain-text web address and opens **Add web page** there. The writer
  confirms the title before creation. `Binder > Input` keeps text paste.
- In an entity sheet, the form and the prose are two stops: `Ctrl+Alt+F` (or
  `g f` in normal mode) goes to the form, `Escape` or `Ctrl+Alt+P` back to
  the prose. Tab moves through the form's controls.
- Every frequent action is keyboard-reachable. Settings screens are allowed to
  be mouse-first.

## What the palette lists

The four [document scroll commands](../improvements/document-navigation.md)
are unbound by default. They move the viewport without changing the
selection. Page Up, Page Down, Home and End retain their existing bindings.
Use Tab and Shift+Tab to reach the buttons and Enter or Space to activate one.

With nothing typed, the list has three headed parts (milestone 20):

- **Recent**: the last five commands run, the latest first.
- **Suggested**, for where the keyboard was: a short table per key context
  (`commands/suggested.rs`). In a scene: Add comment…, New scene…, Find in
  project, Focus mode. One already under Recent isn't
  repeated.
- **All commands**, by name.

**Commands that can't run there are dimmed and come last**, also while
typing, except that an exact short name still wins. Recent and Suggested
leave them out. Picking one runs nothing and says in the status bar where it
works. Two things decide it:

- whether anything where the keyboard was handles the command;
- for the commands the workspace or the editor handle only to say that
  nothing is selected, a check of their own (`workspace/palette.rs`,
  `editor/lacks.rs`), which also has the words for what is missing.

## Pickers that create

A picker for something the writer can make ends with a row that makes it
(milestone 20): typing "Smugglers" where threads are listed offers **New
thread “Smugglers”**, unless one has exactly that name. Until something is
typed, a line under the list says so.

- It is in the pickers for POV, threads, participants, locations, events,
  a fact's characters and sources, reference fields, **Link to…**, **Move to
  group…**, **Move to folder…** and the type of a new entry.
- **The writer stays where they are**: what is made is picked, not opened. A
  form can't make anything itself, so it sends the workspace a
  `create::Create` with what to make, its name and what to do with its id.
- The type picker lists the type used last first (kept in the UI state as
  `last_type`). In New entry, **New type…** (`Ctrl+N` in the picker)
  opens a name prompt over the list. Cancel returns to the same query
  and row. Creating the type continues to the entry name.

## The key binding editor (milestone 12)

Built in milestone 12: changing single key bindings in the app, in
[Settings](settings.md) › Key bindings, instead of only in `keymap.toml`.

- **The list**: every command the palette lists, with its name, its
  description, and its bindings in the active preset, each with its context
  ("in the editor", "in the binder", "everywhere") and where it comes from
  (the preset, or yours). Filtered by the same fuzzy search as Settings,
  over names, descriptions and command keywords
  ([Help](help.md)).
- **Find by key**: a "press keys" toggle in the search field records a key
  or chord and lists the commands bound to it, in every context.
- **Changing a binding**: Add or Edit on a row records the keys (chords and
  modal sequences included: `Ctrl+K P`, `g f`, `leader w`), then offers the
  context, defaulting to the command's usual one. A key already bound in
  that context, or in one that contains it, is shown as a conflict before
  it is saved, with the command it would take the key from.
- **Removing** one of the preset's bindings writes `false` for it; removing
  one of yours deletes it. **Reset** on a row restores the preset's
  bindings for that command; "Reset all" empties the writer's keymap.
- **Written to `keymap.toml`** with `toml_edit`, in the format the file
  already uses (a `[[section]]` per context), keeping the writer's comments
  and order. Keymaps reload at once; menus, tooltips and the manual follow.
- **Each preset is edited on its own.** A selector above the list
  chooses the preset (the active one at first). Since Helix and Vim are
  applied on top of Standard, a change to Standard reaches them too unless
  they bind that key themselves, as the bundled files behave; a change to
  Helix or Vim stays in that preset.
- **In the file**, a section can name its preset: `preset = "vim"` on a
  `[[section]]` applies it only under Vim, after that preset's own file.
  Sections without one apply under every preset, last, as today, so
  existing `keymap.toml` files keep working. The editor writes each change
  to a section for the preset being edited.

### Settled while building it

- **A page of its own.** Key bindings is a page of Settings after
  Keyboard, not a group on it: the list (every palette command) is long
  and has its own filter. Settings' search names the commands it matches
  in one line under its results ("2 commands in Key bindings: …"), which
  opens the page filtered by the query, as the line for Novel settings
  does.
- **Where in code.** `keymap::layers` reads the preset files and the
  writer's file into entries in the order they apply, each with its origin
  (a preset, or the writer's sections for one preset or every one); the
  loader and the editor both use it. `keymap::table` works out, for any
  preset, each command's bindings and their state (active, removed, given
  to another command), what Remove and Reset change, and conflicts;
  `keymap::edit` writes `keymap.toml` with `toml_edit`; `keymap::describe`
  puts contexts in words. The page is `settings::bindings`.
- **Order of the writer's sections**: `standard.toml`, the menus'
  Alt-letters (Standard only), the writer's `preset = "standard"`
  sections, `helix.toml` or `vim.toml`, the writer's sections for that
  preset, then sections without a preset.
- **Conflicts are worked out by GPUI itself.** The keymap is built twice,
  without and with the new binding, and the keys resolved in a set of
  sample places (those `keys` uses for the manual's keys, and in Helix and
  Vim the editor in each mode). Where the new binding wins, the command the
  keys ran before is named ("Takes Ctrl+N from New scene in a project");
  where a deeper binding keeps them, that one ("Won't work in the editor:
  Bold has Ctrl+B there"). GPUI ranks a binding with no context as the
  deepest, so "everywhere" takes keys from every context. Conflicts don't
  block saving: the button reads "Save anyway".
- **Recording.** Every key is recorded, chords and sequences included,
  except plain Escape, which cancels (an Escape binding is still written by
  hand). Plain Enter after a key, or a pause of 1.5 s, ends the recording,
  so a sequence ending in Enter can't be recorded. In a sequence, a first
  key that is the leader is written `leader`; Shift and a letter is written
  as the capital (`G`), as the bundled files do.
- **Shown bindings.** A preset binding that a later preset file replaces
  isn't part of that preset and isn't listed. One the writer removed is
  listed struck through, as *removed*; one whose keys the writer gave to
  another command says which. The writer's bindings have an accent border.
- **Remove, Reset, Reset all.** Removing the preset's binding writes
  `false` in the edited preset's section, even for a binding inherited from
  Standard while editing Helix. Reset on a row removes the writer's
  bindings of the command and the writer's entries that removed or took
  its preset bindings, so the preset's keys work again; that can reach
  another command's row (its key comes back to this one). Both take
  sections without a preset too, which apply to every preset. Reset all
  removes the edited preset's sections and those without a preset, after a
  second click.
- **Following the file.** The configuration folder's watcher follows
  `keymap.toml` as well as `config.toml`, reloading the keymaps when it is
  saved elsewhere. While it doesn't parse, the page says so and changes
  nothing; the keymaps report it as Reload keymaps does.
