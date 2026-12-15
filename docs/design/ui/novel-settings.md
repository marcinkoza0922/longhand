# Novel settings

This novel's settings (milestone 11), from its `longhand.toml`: they travel
with the book, are committed with it, and apply whoever opens it. They are
kept apart from the writer's own [Settings](settings.md), which apply to
every novel, so it is always clear which one a change affects.

## Opening it

- **The gear.** A gear button sits at the right of the binder's top row,
  beside the novel's title (tooltip: "Novel settings (keys)"). Clicking the
  title opens it too.
- **Novel Settings…** (`workspace::OpenNovelSettings`, `Ctrl+K ,` in every
  preset, as `Ctrl+K Ctrl+T` is the theme picker) in the File menu,
  under Settings, and in the palette.
- **Version Control Settings…** (`workspace::VersionControlSettings`, kept
  for keymaps and muscle memory) opens it at the Version control page.
  Today's Version Control Settings dialog goes away.

## The dialog

- A modal dialog over the window, titled "Novel settings — *The Title*",
  large enough for its pages (about two thirds of the window), closed with
  Escape or Close.
- It is laid out like Settings, so nothing has to be learned twice: search
  field on top, pages on the left, rows on the right, the same rows and
  controls, the same reset buttons and manual links, built from the same
  registry. The fuzzy search with keywords works the same way, and points
  at Settings when the query matches there instead.
- **Changes apply at once** and are written to `longhand.toml` with
  `toml_edit`, keeping its comments and order; the next automatic commit
  takes them, as any change to the project. There is no Cancel: undo is
  the reset buttons, and History.
- **Overrides.** A setting that overrides one of the writer's (Startup,
  Images) has "Use my setting (Last position)" as its first choice, which
  removes the key from `longhand.toml`.
- **A broken `longhand.toml`** makes the dialog read-only, with the problem
  at the top, as Settings does for `config.toml`. It has no Start over
  button: the file holds the novel's id and title, so the fix is to restore
  it from History, which the message offers.
- **Agents** edit `longhand.toml` too, rarely. If the file changes on disk
  while the dialog is open, the dialog reloads it.

## The pages

- **Novel**: Title, Author · What opens with this novel (overrides the
  writer's Startup setting).
- **Language**: Dialect · Dictionary (a list; the same words as "Add to
  dictionary") · Grammar rules: every Harper rule with a switch, its
  description, and whether it is on by default (writes `disabled_rules`
  and `enabled_rules`).
- **Goals**: Manuscript words, Deadline, Words a day, Session words (the
  same values Progress edits).
- **Export**: Byline, Scene break, Include scenes from status…, Cover.
- **Version control**: the remote, pushing after each commit, the size
  limits, files allowed past them.
- **Images**: this novel's overrides of the image settings.
- **Timeline**: the default calendar.

Revision passes are not settings: their commands (Revise menu) manage them.
