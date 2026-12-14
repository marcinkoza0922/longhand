# Keymaps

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
    keymap and fuzzy matching on the name. Recently used commands come first.
  - Commands are registered in one place, so a new feature is in the palette
    as soon as it exists: every action in the app's command namespaces
    (`longhand`, `workspace`, `scene_editor`, `picker`) is listed. Modal
    editing primitives (`modal::NextWordStart`) and GPUI Kit's own actions
    can be bound but aren't listed. The palette, the keymap files and the menus all use
    the same command names.
  - Commands that need an argument (such as "Move scene to chapter…") ask for
    it in the palette itself, with a second fuzzy list.
- The binder has a filter field (`Ctrl+F` or `/` in the tree): it narrows
  the tree to matching scenes and entities, keeping the chapters and types
  they're in; Enter moves to the results and Enter again opens the scene.
- In an entity sheet, the form and the prose are two stops: `Ctrl+Alt+F` (or
  `g f` in normal mode) goes to the form, `Escape` or `Ctrl+Alt+P` back to
  the prose. Tab moves through the form's controls.
- Every frequent action is keyboard-reachable. Settings screens are allowed to
  be mouse-first.
