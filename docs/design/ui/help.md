# Help

- **In-app manual**: Markdown bundled into the binary, shown in its own view,
  and searchable through the same fuzzy finder. `F1` opens the section for
  the focused panel.
- **Tooltips** on every control, showing the keybinding for the active
  keymap.
- **Fuzzy search and filtering** everywhere a list appears.

**In the app (milestone 7).**

- **The manual** is Markdown in `crates/longhand/manual/`, one file per
  chapter, embedded in the binary. It is written for writers, not as a
  design record: how to do things, every command and setting, and the
  defaults (Harper's rules that are off, for instance). Chapters: Getting
  started; Writing (scenes, the toolbar, the Markdown dialect,
  autocorrect); Structure and the binder; Keyboard (presets, keymap files,
  pickers, the palette); The Codex; Annotations, spelling and
  grammar; Story Tools records and views; Revision; Goals and progress; Agents
  (MCP, provenance, proposals, Issues); Files and version control;
  Import and export (milestone 8); Appearance (themes, typography, focus mode); Configuration reference;
  About themes (generated).
- It opens as a read-only page in the editor area, rendered with GPUI
  Kit's Markdown view, with the chapter list beside it. Links between
  chapters work (`[pickers](keyboard.md#pickers)`).
- **Keys in the manual** are written as the command's name in braces,
  `{workspace::Save}`, and shown as its binding in the active keymap
  (`Ctrl+S`; `leader w` in Helix), or "not bound".
- **F1** (every preset) opens the section for the focused panel: a table
  from key context (SceneEditor, EntitySheet, Binder, Inspector,
  BottomPanel, the story views, record sheets, the calendar and type
  editors, Progress, the pickers) to a section. "Search the manual"
  (`Shift+F1`; `leader h`) is a picker over every section (chapter ›
  heading), matching headings and text; Enter opens it there.
- **Tooltips.** Every button and control has one; for a command it shows
  the binding in the active keymap, from one helper, so it follows
  keymap changes.
- When behavior changes, the manual changes with it (`AGENTS.md`).

**Finding the right page (milestone 11).** The manual is already read in
the app; what's missing is reaching it, and finding a subject under the
words the writer has for it.

- **The Help menu** ([Menus](menus.md)) opens the manual, Search the
  manual and the Keyboard chapter, with their keys.
- **The manual is always reachable**, on the welcome screen too: F1, the
  Help menu and Search the manual work there, and the manual takes the
  place of the welcome content, with Back (or Escape) to return, as
  Settings does.
- **Keywords.** A section can list words it should be found by that its
  heading and text may not use, in a comment under its heading:
  `<!-- keywords: rename, change name, find and replace -->`. Comments are
  already hidden on the page. "Typeface" finds Appearance › Prose
  typography; "smart quotes" finds Autocorrect.
- **Search the manual** ranks fuzzy matches on titles first, then fuzzy
  matches on keywords, then sections whose text has every word of the
  query. The Everything picker's manual entries use the same keywords.
- **Commands get keywords too**, in a table beside the palette's commands
  (`commands.rs`): "preferences, options, configure" find Settings,
  "rename" finds Replace in Project. A test checks each names a real
  command.
- **The manual and Settings point at each other**: each setting names the
  section that explains it (a link beside its description), and a search
  in Settings with no match offers Search the manual with the same query
  ([Settings](settings.md#search)).

Settled while building it:

- **The page is one Markdown view per section** (split at `##` and `###`
  headings), in one scrolled column, so a link to a heading scrolls there
  without changing GPUI Kit. Anchors are GitHub's (`#keymaptoml` for
  "keymap.toml"). The chapter list shows the open chapter's `##` sections
  under it. HTML comments in the source (the milestone-7 check marks) are
  not shown. External links open in the browser.
- In a narrow pane the **Chapters** menu takes the place of the chapter
  list and includes the current chapter's sections. Back and Forward use
  icons to keep search available. Search results get the full pane too.
- **Where it is** is "chapter#section", kept in the UI state
  (`views.manual.location`), so the manual opens where it was left. In the
  binder's terms it is one item, `manual:`. Back and Forward return over
  followed links, chapter changes and F1 jumps.
- **Keys of its own** (`manual::*`, the `Manual` context; the page and
  chapter list are `ManualPage`, so letters still type in the search
  field). Standard: arrows, Page Up/Down and Space, Home/End, `[` and `]`
  for chapters, Alt+Left/Right for back and forward, `Ctrl+F` to focus the
  header search bar, `Down`/`Up` (or `F3`/`Shift+F3`) to step through
  search results, `Enter` to open the selected result, `Escape` to clear
  the search and then return to the binder. Helix and Vim: `j`/`k`,
  `Ctrl+D`/`U`, `g g` and `g e` (`G` in Vim), `/` to focus the search bar,
  `n`/`N`, `Ctrl+O`/`I`, and the leader pickers.
- **Single header search bar.** The manual page has one fuzzy search bar on
  the left side of the header beside the **Manual** title, matching
  [Settings](settings.md#search) (`.small()`, `.cleanable(true)`,
  `w(px(360.))`). Typing replaces the right pane with ranked fuzzy results
  across every chapter and section (titles, then keywords, then every-word
  body text), with bold `blue` title highlights. Picking a chapter or
  result clears the search. The **Search the manual…** picker
  (`Shift+F1`; `Space h`) remains available globally outside the manual.
- **A command's keys outside its context** (for the manual and tooltips)
  are looked up in typical places, in order: the prose editor (in normal
  mode for Helix and Vim), an entity sheet's prose, the workspace, then
  each panel and view; in the first place that has one, the last binding
  wins, as when pressed. Keys are written as typed: `Ctrl+Alt+V T`,
  `Space v t`, `g g`, `] r`, `Shift+F1`; a letter after a modifier or a
  chord prefix is upper case, modal sequences keep their case. Pickers show
  keys the same way.
- **The F1 table** (`manual::CONTEXT_HELP`, the innermost context wins):
  Picker → keyboard.md#pickers (the command palette →
  #the-command-palette); Manual → getting-started.md#getting-help;
  Progress → goals.md#the-progress-view; CalendarEditor, RecordSheet,
  TimelineView, KnowledgeView, ThreadGraph → their sections of
  story.md;
  TypeEditor → codex.md#types; EntitySheet → codex.md#entries;
  SceneEditor → writing.md; Inspector → structure.md#the-inspector;
  ReadingPage → planning.md#draft,
  IssuesView → story.md#issues, BottomPanel → keyboard.md#the-bottom-panel, Binder → structure.md#the-binder, anything else →
  getting-started.md. A test checks every entry names a real section.
  Pickers are dialogs outside the workspace, so F1 in one closes it and
  hands the workspace the picker's section.
- **Search the manual** matches section titles fuzzily, then sections
  whose text has every word of the query, with the words around the first
  shown in place of the detail. The Everything picker lists the sections
  too ("Manual"), after the novel's own items.
- **Keywords** (milestone 11) are read from the chapter's source, where
  comments are still in, by section anchor. A keyword match shows the
  keyword in place of the detail (after it, "Manual · typeface", in the
  Everything picker), so the writer sees why the row is there. Each
  section has at most one keywords comment, on the line after its
  heading (a test checks); words the section already uses are left out.
- **On the welcome screen** (`app/welcome_manual.rs`) the manual is the
  same view, shown in place of the welcome content under a bar with "Back
  to the welcome screen"; Escape on the page does the same
  (`longhand::CloseManual`, bound in `Welcome > ManualPage`, where in a
  project Escape goes to the binder). F1 there opens the section for what
  has the keyboard, so getting-started.md from the welcome content,
  settings.md from Settings. Opened from Settings (F1, a row's manual
  link, Search the manual), the manual shows over them and Back returns to
  Settings; Settings opened from the manual take its place. It opens at
  getting-started.md, not where it was last: the welcome screen keeps no
  UI state. Links, Back and Forward, chapters and find work as in a
  project, and keys are the active keymap's, looked up as in a project
  (nothing in `keys.rs` needs a project), so a command that needs one
  still shows its key. Shift+F1 is bound in the `Welcome` context too;
  Helix and Vim bind `leader h` there, and unbind it with `:` and
  `leader ?` in `Welcome > Input`, so typing in Settings' search or the
  manual's find field types.
- **About themes** is generated by `build.rs` from the bundled themes
  (`theme::about_themes_markdown`; [Themes](themes.md)).
- **Tooltips**: `keys::tooltip(label, action, cx)` gives "label (keys)";
  `keys::tip` makes a tooltip for an element that isn't a button. It
  replaces GPUI Kit's `tooltip_with_action`, which showed only a binding's
  first keystroke, and only in the context it was given.
