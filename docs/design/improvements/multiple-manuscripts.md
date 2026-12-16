# One project, several manuscripts (milestone 32, done)

Two books can share Mara’s Codex entry and the date of the shipwreck.
Each has its own title, Chapter 1 and export. A writer starting a single
novel still goes straight to the first scene.

## What the writer sees

Rename the binder’s **Manuscript** row to **Project** and **Novel
settings** to **Project settings**. The project title and gear stay
above the tree. Use **Structure** for the settings page that edits the
levels. Keep “manuscript” for the work a writer reads, imports or sends.
Preserve existing command IDs, shortcuts, search keywords and disk paths.

| Choice in Structure | Example path in the binder |
|---|---|
| Default | Project › Part One › Chapter 1 › Arrival |
| Default without a part | Project › Chapter 1 › Arrival |
| Series | Project › Harbour › Part One › Chapter 1 › Arrival |
| Another book in the series | Project › Open Water › Chapter 1 › Departure |

The **Series** preset adds Manuscript above Part and Chapter. The
writer can call this level Book, Volume or anything else. Use the same
row buttons, movement, inspector and keyboard commands at every depth.
Keep the Codex, Story Tools and Notes alongside Project. The planned
[Research](research-and-history.md) row will sit there too.
There is one folder, window, history, set of settings and agent server.

## A role in the schema

Extend [manuscript levels](../sections/manuscript-levels.md) with an
explicit choice **Each section at this level is a manuscript**. The
addition to the top of the default schema in `longhand.toml` is

```toml
[[manuscript.level]]
id = "manuscript"
name = "Manuscript"
role = "manuscript"
required = true
```

- Only the outermost level above chapters can take this role. It counts
  toward the existing four-level limit. The role supplies the book title
  and takes the place of **In the book** for this level.
- Without the role, the project is one manuscript as today. The existing
  Book › Part › Chapter preset still makes divisions of a single work.
  Never infer a role from the spelling of a name or ID.
- A manuscript is an ordinary section in `manuscript/structure.toml`.
  Keep scene files in place and IDs unique across the project. Membership
  follows ancestry. A move changes one order and carries all references.
- Offer to wrap an existing novel in one manuscript named for it, or
  assign the role to an existing required outer level. Preview any extra
  parents needed. Show what happens to titles and overrides before
  flattening back to one book. Checkpoint first and preserve reading order.
  At the level limit offer to reuse a level or cancel.
- Existing single novels retain format 4. A format 4 reader tested
  against a file with a role exported both manuscripts together. Choosing
  the role writes format 5, which that reader refuses. Returning to one
  book writes format 4 again. Projects with [draft formatting](draft-formatting.md)
  keep format 6 or the higher template format through either change. Opening a project never converts it.

## Where book boundaries matter

| Task | Scope |
|---|---|
| Navigate, search, plan | Project opens the existing planning views across all books. Opening a manuscript limits Read, corkboard and outline to its subtree. Show the scope in the header of each pane. Find in Project still reaches everything. |
| Create or import | Use the target row or active manuscript. Show the destination in the import preview. Ask when several destinations are possible and none is implied. Unplaced scenes stay together outside all books. |
| Export | With multiple books, show a manuscript selector in Export, initially on the active book. Use that section’s title and its own chapter and footnote numbering. Give each EPUB its own stable identity. A project archive still includes everything. |
| Count words | Show totals on each manuscript row and on Project. A scene’s status bar follows its book. Keep project totals and writing sessions available in Progress. |
| Check continuity | Share facts, timeline, calendars, threads and findings. Use binder order across books for the reader and story time for characters. Preview changes across books when moving material. |
| Work with an agent | Expose the role and IDs in `project_info` and `list_structure`. Use the existing section scope for findings. Keep the prose read-only and update generated guidance. |

Keep project defaults for byline, cover and goals. Allow per-manuscript
overrides keyed by section ID. A change of ID moves these references too.
If the structure leaves a chapter outside a required manuscript, show it
and explain the problem before export. Never silently lose a chapter.

## Implementation choices

- Series wraps the current levels, preserving custom names. The checkbox
  reuses the top level and makes it required, with a preview of new parents.
  Clearing it keeps the section titles. Removing the level drops them.
  Both ways back remove the overrides after a checkpoint.
- The selector in Project settings changes where Byline, Cover and the four
  Goals fields write. Each `[manuscript.books.<section-id>]` can have
  `byline`, `cover` and a `goals` table. Missing fields inherit separately.
  An empty cover suppresses a shared image. Reset restores inheritance.
- A book’s EPUB UUID derives from the project UUID and section ID. Changing
  the ID carries the overrides and stores the original UUID as `epub_id`.
  A title change never affects identity. Command-line exports use
  `cargo xtask export FORMAT --project DIR --manuscript ID`.
- All exports check book boundaries, including after the save dialog.
  The first book is selected when no book is active. Creation and import
  ask for an ambiguous destination. The shared planning views include
  unplaced scenes. A manuscript’s views never include them.
- Progress keeps project-wide sessions and totals and lists the books
  with their word targets and deadlines. The active book supplies the
  daily target and the initial goal for a new session. Today sums the
  changes to scenes that currently belong to the active book.

**Question to test with writers.** Does the reader know everything from
the previous book? Binder order suits a continuing series. For standalone
novels in a shared world, try resetting the reader’s knowledge at a book
boundary while keeping character knowledge continuous.

## Check the change

Open an old single novel and an old project with a level named Book.
Compare each export with its previous output. Convert a copy of *Harbour*
to a series, add a sequel and use the same character in both. Move a
chapter across books, undo, reopen and export each book in every format.
Check titles, counts, covers, links and absence of the other book’s text.
Exercise a four-level custom schema, a cancelled conversion and a return
to one manuscript in the existing randomized structure tests.
