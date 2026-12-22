# Project, the Codex and Notes

The novel's own material is in three top-level sections of the binder, with
different rules. Designed 2026-12-15, from the [Backlog](../backlog.md);
built in milestones 15 to 17.

- [Manuscript folders, documents and hints](manuscript-levels.md) covers binder order, exclusions and non-enforcing collation hints.
- [Collating the manuscript](collation.md) covers turning binder folders and documents into a finished book with auto-detection and ephemeral overrides.
- [The Codex](codex.md): the story bible renamed, writer-defined groups, and calendars (milestone 15).
- [Notes](notes.md): free folders and notes, notes with an entity type's fields, moving between Notes and the Codex (milestone 17).

## The three sections

| | Project | Codex | Notes |
|---|---|---|---|
| Holds | the prose | what is canonical: entities and calendars | anything |
| Organised by | ordered folders and documents with optional exclusions and hints | entity types, and the writer's groups in each | folders, to any depth |
| The organisation is kept in | `structure.toml`, `longhand.toml` | `codex/types/`, each sheet's `group` | the folders themselves |
| Order | the writer's | by type, then group | alphabetical |
| Linked in the prose, in the inspector | — | yes | no |

Project folders are recorded in the binder order. Codex entries are
organized by type. Notes folders mirror directories on disk.

## The binder

- **Three tabs**: **Manuscript** (the Manuscript tree and any Unplaced
  scenes), **Codex** (entity types, then World: Timeline, Knowledge Matrix
  and Calendars), and **Notes** (Notes and, when it has files, Research).
  Only the active tab is shown at rest; typing in the filter searches across
  all three. Opening an item from another domain switches to its tab.
  Editorial documents and Findings are reached through menus and pickers
  rather than the sidebar tree.
- **Manuscript tree** shows the project's folders and documents in
  reading order, with excluded items muted. Use **+** beside the filter to
  add a top-level folder or document, and open [Collate](collation.md) to
  assemble a complete draft. The project title stays above the tabs.
- **Calm rows**: tree rows omit per-row word counts and inline stale text
  so titles do not truncate.
- **Icons**: each section's row has its own icon: an open book for
  Manuscript, a library for the Codex, a notebook for Notes. Entity types
  show the `icon` their file names: any Lucide icon, or a plain set of
  shapes when it isn't one.
- **Colors**: the Manuscript and Codex rows have a text color each,
  so they stand apart from Notes, which has the binder's ordinary one. The
  color is on the two section headings and their icons, including icons
  further down the tree. Since [milestone 22](../improvements/aesthetics.md#a-calmer-binder),
  parts, chapters, types, groups and Calendars use ordinary text in a
  heavier weight, with scene and entry titles in regular weight.
- **Theme keys**: `[semantic] manuscript` and `codex`. A theme that doesn't
  set them gets the palette's blue and reddish purple, with their lightness
  shifted until they have 4.5:1 contrast with `panel` (they are text, so
  more than the 3:1 of [thread colors](../ui/themes.md)). Orange and yellow
  are avoided: they read as the stale mark's warning. The icon and the
  row's name say the same as the color.

## Order of work

1. **Milestone 15, the Codex**: the rename, calendars, groups, the
   sections' icons and colors.
2. **Milestone 16, manuscript levels**: the schema, its settings page, the
   binder and its commands, export and import.
3. **Milestone 17, Notes**: the section, the note editor, notes with
   fields, moving to and from the Codex.

Each can ship alone. 15 comes first because `bible/` is in every novel.
