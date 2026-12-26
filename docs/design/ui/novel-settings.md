# Manuscript settings

This manuscript's settings (milestone 11; refocused in
[Manuscript settings, agent guidelines and tense checking](../improvements/manuscript-settings.md)),
from its `longhand.toml` and Codex types, travel with the book, are committed
with it, and apply whoever opens it. They are kept apart from the writer's own
[Settings](settings.md), which apply to every novel, so it is always clear
which one a change affects.

## Opening it

- **The gear.** A gear button sits right after the novel's title, at the
  top of the binder (tooltip: "Manuscript settings (keys)"). Clicking the
  title opens it too.
- **Manuscript Settings…** (`workspace::OpenNovelSettings`, `Ctrl+K ,` in every
  preset, as `Ctrl+K Ctrl+T` is the theme picker) in the File menu,
  under Settings, and in the palette.
- **Agent Instructions…** (`workspace::OpenAgentInstructions`) in
  **Story › Editorial** opens it at the **Agent instructions** page.
- **Version Control Settings…** (`workspace::VersionControlSettings`, kept
  for keymaps and muscle memory) opens it at the Version control page.
  Today's Version Control Settings dialog goes away.

## The dialog

In a [series](../improvements/multiple-manuscripts.md), the left rail puts a
book selector at the top of **This manuscript**. Style, Agent instructions,
Byline, Cover, Goals and the list of templates to offer use that selection.
Reset removes an override and restores inheritance.

- A modal dialog over the window, titled "Manuscript settings — *The Title*",
  with the same size as Settings. Escape or Close dismisses it.
- It is laid out like Settings, so nothing has to be learned twice: search
  field on top, pages on the left, rows on the right, the same rows and
  controls, the same reset buttons and manual links, built from the same
  registry. The fuzzy search with keywords works the same way, and points
  at Settings when the query matches there instead.
- Field and template definitions and Codex type details have explicit save
  and cancel controls. Other changes apply at once and are written to `longhand.toml` with
  `toml_edit`, keeping its comments and order; the next automatic commit
  takes them, as any change to the project. Undo is
  the reset buttons, and History.
- **Overrides.** A setting that overrides one of the writer's (Startup,
  Images) has “My default” with the inherited value as its first choice, which
  removes the key from `longhand.toml`.
- **A broken `longhand.toml`** makes the dialog read-only, with the problem
  at the top, as Settings does for `config.toml`. It has no Start over
  button: the file holds the novel's id and title, so the fix is to restore
  it from History, which the message offers.
- **Agents** edit `longhand.toml` too, rarely. If the file changes on disk
  while the dialog is open, the dialog reloads it.

## The pages

- **Novel**: Title, Author · Startup view (overrides the
  writer's Startup setting).
- **Schemas** manages [Codex types](../sections/codex.md) only (custom
  manuscript fields were removed in favor of built-in `location` and `author`;
  see [Manuscript folders, documents and hints](../sections/manuscript-levels.md#built-in-fields-and-views)).
  The 16 built-in top-level types are fixed and always present; use **+** to
  add a subtype, and drag subtypes to reparent within the same top-level
  family. On the right, **Built-in & inherited fields** offer **Hide** /
  **Show** toggles (with bidirectional overrides on subtypes), while **Custom
  fields** can be added, edited, reordered or deleted. **Type details…** shows
  fixed name and plural on built-in types (icon and **Show in binder even when
  empty** remain editable) and edits all properties on subtypes. Only subtypes
  can be deleted.
- [Templates](../improvements/chapter-and-scene-templates.md) lists shared chapter and scene templates and opens a modal dialog to create or edit a template with a live preview of headings, first-scene choices, marker and POV defaults. Each manuscript can offer a different selection.
- **Language**: Dialect · Dictionary (a list; the same words as "Add to
  dictionary") · Grammar rules: every Harper rule with a switch, its
  description, and whether it is on by default (writes `disabled_rules`
  and `enabled_rules`).
- **Goals** shares the labels and descriptions for Manuscript target,
  Deadline, Daily goal and Session goal with Progress.
- **Export**: Byline, Scene break, Minimum scene status, Cover.
- **Version control**: the remote, pushing after each commit, the size
  limits, File size exceptions.
- **Images**: this novel's overrides of the image settings.
- **Timeline**: the default calendar.

Revision passes are not settings: their commands (Revise menu) manage them.

## Settled while building it

- **Opening it.** `Ctrl+K ,` is bound in the Standard keymap's Workspace
  section, which the Helix and Vim presets build on (neither rebinds
  `Ctrl+K`). Settings, Project settings and Manuscript settings share an
  960 px width and a 560 px body above the **Close** button. Both dimensions
  shrink to fit smaller windows. Escape clears the search, then closes
  it. Its header says "Project settings — *The Title*" and follows the
  title as it is typed, as the window's title does.
- **The remote is git's**, not `longhand.toml`'s: its row (key
  `remote.origin.url`) sets the repository's `origin`, as the old dialog did. Setting it runs git, so it
  is written on Enter or leaving the field, not as it is typed; without git
  or version control, the row says why it can't be set.
- **Grammar rules** are one row (key `language.disabled_rules`) with every
  Harper rule under it: its name as words ("Avoid curses", the name itself
  in the tooltip), what it checks, "On by default" or "Off by default"
  (Longhand's `DEFAULT_DISABLED_RULES` count as off), and a switch. A rule
  is named in `disabled_rules` or `enabled_rules` only while it differs
  from its default; Reset empties both.
- **Empty means none.** A number, date or text with no default (goals,
  the scene break, the image quality override) is removed from
  the file when its field is emptied. A deadline that isn't a date is
  refused, as Progress refuses it. The title has no default: it is never
  marked Changed or reset.
- **Overrides** name the writer's value in their first choice
  (“My default (Resume)”), and an image quality left empty shows
  it ("Yours: 85"). On the Settings page, the "This novel uses …" note is
  a link that opens Project settings searching for that key.
- **The default calendar** offers the novel's calendars, with Gregorian
  first for no value. **Cover** shares the [Export](../import-export/export.md)
  thumbnail and file chooser. **Remove** clears the key and keeps the file.
- **A broken `longhand.toml`**: **Restore from History** writes back the
  newest committed version that reads (History alone can only restore the
  open document).
- **Changes from other commands** (milestone 24). The dictionary, goals,
  revision passes, large files and default calendar use the same
  `toml_edit` approach. They compare changed keys against the latest file,
  keep unrelated edits and stop on a conflict. A pass keeps its table by
  ID, including its comments, when renamed or recolored.
- **Where it is in code.** The table is `settings/registry/novel_table.rs`;
  the source for `longhand.toml` (and Settings' source with a novel open,
  for the "This novel uses …" note) is `workspace/novel_settings/source.rs`,
  since it reads and writes through the workspace's project
  (`Project::write_manifest_text`); the dialog and its follow-ups (the
  checker, Progress, the commit's limits, the story) are
  `workspace/novel_settings.rs`. The old Version Control Settings dialog is
  gone; its command opens this at the Version control page.
