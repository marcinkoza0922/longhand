# Settings

Two places to configure Longhand (milestone 11), kept apart on purpose:

- **Settings** (this doc): the writer's own settings, for every novel, in
  `~/.config/longhand/config.toml`. A page in the editor area.
- **[Novel settings](novel-settings.md)**: this novel's settings, in its
  `longhand.toml`, committed with the book. A dialog, opened from the gear
  beside the novel's title in the binder.

The files stay canonical and can still be edited by hand (principle 4), but
the app never sends the writer to them: every setting has a control in one
of the two, and that is how the app presents them.

## The page

- **Settings…** (`workspace::OpenSettings`, `Ctrl+,` in every preset; File
  menu) opens it as a page in the editor area, like the manual. In the
  binder's terms it is one item, `settings:`, and it reopens where it was
  left (`views.settings.page` in the UI state). On the welcome screen it
  takes the place of the welcome content, with a Back button.
- **Layout**: the search field on top; on the left, the list of pages; on
  the right, the selected page's settings in groups. The title is
  "Settings".
- **A setting** has a name, a control and a manual link (with an up-right
  arrow icon). Include a short description when it adds information beyond
  the label and control. A setting that differs from its default is marked,
  with a reset button that removes it from the file. There is no file-and-key
  tooltip on rows; instead, the default generated `config.toml` lists every
  setting commented out at its default value with a short description.
- **Overridden by the novel.** Where the open novel overrides a setting
  (Startup, Images), the row says so ("This novel uses Corkboard"), with a
  link to that setting in Novel settings.
- **Changes apply at once and are written at once**, through `toml_edit`
  (`config::save_setting`), which keeps the file's comments, order and
  formatting. There is no Save button. Number fields write on Enter or when
  they lose focus, and refuse values out of range, saying the range.
- **Built in Longhand**, with GPUI Kit's controls, not with GPUI Kit's
  `setting::Settings`: its search is a substring filter within each page,
  and Longhand wants ranked fuzzy results across every page. Novel settings
  reuse the same rows, search and registry.

## Search

- Typing in the search field replaces the page with one list of matching
  settings from every page, best first, each with its page's name.
  Clearing the field brings the page back.
- Matching is fuzzy, with `fuzzy.rs` (nucleo, as in the pickers), over each
  setting's name, its page and group, its TOML key, and **keywords**: words
  a writer might look for that appear in none of those. Line height has
  "leading, spacing, line spacing"; Autocorrect has "smart quotes, curly
  quotes, em dash, ellipsis"; Prose font has "typeface, serif, text size".
  A match on the name ranks above one on a keyword, which ranks above one
  on the description.
- **Novel settings are not mixed in.** When the query also matches novel
  settings, one line under the results says so ("2 matches in Novel
  settings: Dictionary, Grammar rules"); Enter on it opens Novel settings
  with the same search. Novel settings do the same the other way.
- With no match: "No setting matches. Search the manual for “…”" (Enter
  opens Search the manual with the query).
- **Keyboard**: the search field has the keyboard when the page opens. Down
  moves into the results; Up and Down move between settings; Tab moves
  through a row's controls; Enter on a switch flips it; Escape clears the
  search, and again goes back to the editor.

## The registry

Every setting is one entry in a Rust table (`crates/longhand/src/settings/`,
new): the file and key, page and group, name, description, keywords,
control, default and range, and the manual section that explains it.
Both places, their search and the reset buttons are built from it.

- **A test checks it against the files**: every key `config.toml` and
  `longhand.toml` accept (from their serde types) has an entry, and every
  entry's key is accepted. A new config field without a settings entry
  fails the build's tests.
- **The manual's Configuration chapter** says, for each key, where it is
  (Settings › Appearance › Line height; Novel settings › Language ›
  Dictionary), and a test checks it names every registry entry.
- **Live config errors.** If `config.toml` doesn't parse, the page shows
  the problem at the top, and its settings are read-only until it's fixed,
  so a write can't destroy what the writer typed. One button, "Start
  over", renames the file to `config.toml.broken` and starts from the
  defaults.
- **Changes from outside** (the writer's editor, a sync tool) are picked
  up: the config file is watched as the project folder is, and the page
  and the app reload.

## The pages

- **Appearance**: Theme (one theme, or follow the system with a Light and a
  Dark theme; drop-downs list installed themes, previewing as the theme
  picker does) · Prose font (Source Serif 4 by default, then The system's
  serif and installed families), Size, Line height, Line length (`measure`), Paragraph spacing.
- **Editor**: Autocorrect, Typewriter scrolling · Focus mode: Fullscreen,
  Hide all marks in focus mode (`clean_page`), Undimmed text (`dim` controls paragraph, sentence or all text), Line length in
  focus mode (`measure`). Both line length fields show Auto when blank.
  Clearing either field restores [automatic width](page-and-panels.md#the-page).
- **Keyboard**: Keymap (Standard, Helix, Vim), Leader key (a key field:
  press the key).
- **Key bindings** (milestone 12): every command and its keys, to change;
  a page of its own, not built from the registry
  ([Keymaps](keymaps.md#the-key-binding-editor-milestone-12)).
- **Startup** has three settings. **Startup view** (`[startup] open`) offers
  Resume, Progress, Timeline, Findings, Corkboard, Outline or Nothing.
  **When Longhand starts** (`[startup] launch`) offers Welcome screen
  (the default) or Last project when [starting without a project](README.md#startup).
  **Default project folder** (`[startup] projects_dir`) sets the parent folder for new projects and the starting folder for Open project.
- **Agents** holds the [external agent](../agents/launch.md) default, status
  button visibility, terminal, executable overrides, OpenCode version and
  custom command. Only the writer's settings can select an executable.
- **Export**: Legal name, Contact lines (a list), Page size (Letter, A4,
  from the locale), Font (Times, Courier).
- **Images**: what to do with images added to research (format, quality,
  downscaling), as in the Add research dialog.

## Settled while building it

- **Choices are drop-downs.** A choice, a source's options, a theme or a
  font is a drop-down (GPUI Kit's `Select`) showing the current value; a
  click or Enter on its row opens it in place. (They first opened the
  fuzzy picker, a modal for what is usually three values; that read as
  out of proportion.) Theme and font lists, and any list over a dozen
  values, have a search field. Themes and fonts preview as the keyboard
  moves through them (Escape puts the old one back), through a highlight
  event added to the vendored `Select`. A value not among the installed
  ones (a theme since removed) is listed at the end, so it still shows.
  Closed, the dropdown gives the keyboard back to its row.
- **Rows are focusable.** Up and Down move the keyboard from row to row,
  so Tab goes on to the row's controls in order; Enter on a row works its
  control (flips a switch, opens the drop-down, goes into a field, starts
  recording a key); Escape in a field goes back to its row. Clicking a
  page in the list doesn't take the keyboard: the search field keeps it,
  rather than losing it to the view and getting it back (a flash). Escape with no
  search goes back to the item open before Settings (the binder if none).
- **Ranking.** Name, then page, group or key, then keywords (each fuzzy,
  with nucleo), then the description, where every word of the query must
  appear: fuzzy matching finds almost any query in a sentence.
- **Writing the default removes the key**, as the reset button does, so
  the file holds only what the writer changed. Text and lists are written
  as they change, numbers on Enter or leaving the field.
- **A file broken while the app runs** keeps the settings it had (not the
  defaults, which only apply at startup), and the page is read-only until
  it parses again or Start over renames it (`config.toml.broken`, or
  `.broken-2` if that is taken).
- **On the welcome screen** Settings are the same view, in place of the
  welcome content, with Back. Rows link to the manual and no match offers
  to search it there too: the manual shows over Settings, and its Back
  returns to them ([Help](help.md)).
- **Where it is in code.** `crates/longhand/src/settings/`: `registry`
  (the table, a `Scope` per file), `search`, `source` (the
  `SettingsSource` trait a view reads and writes through, and
  `ConfigSource`), `view` (rows, controls, keyboard), `watch` (following
  `config.toml`), `keys` (test-only: the keys a serde type accepts, for the
  test against the files). Novel settings add a table for
  `Scope::Novel`, a source for `longhand.toml` (with `overridden` for the
  "This novel uses …" note) and handle `SettingsEvent::OpenOther`; the
  view's `set_show_other` already draws the "N matches in Novel settings"
  line once that table has entries.
