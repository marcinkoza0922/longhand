# One project, several manuscripts (milestone 32, done)

[Unified review](unified-review/README.md) supersedes the feedback workflow, vocabulary and tool names in this historical description.

Two books can share Mara’s Codex entry and the date of the shipwreck.
Each has its own title, Chapter 1 and export. A writer starting a single
novel still goes straight to the first scene.

The following milestone describes the original format 5 implementation.
[Manuscript folders, documents and hints](../sections/manuscript-levels.md)
and [Collation](../sections/collation.md) supersede the manuscript level
schema and binder roles in format 11: the binder holds plain ordered folders
and documents with optional non-enforcing hints (`book`, `act`, `chapter`,
etc.) and exclusions, and Collation scopes to a whole project or any chosen
folder.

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
explicit **Manuscript** checkbox (`role = "manuscript"`):

```toml
[[manuscript.level]]
id = "manuscript"
name = "Manuscript"
role = "manuscript"
```

- Any level that is not a sublevel or ancestor of another manuscript level can
  take this role. You can organize multiple manuscript levels under different
  non-manuscript organizing levels (for example, `Trilogy › Book` alongside
  `Anthology › Story`). **Manuscript** and **Include in manuscript** never
  appear on the same level: sublevels of a manuscript level show only
  **Include in manuscript** (no nested manuscripts), while levels outside a
  manuscript show only **Manuscript** (disabled when any sublevel is already a
  manuscript).
- Manuscript levels and their sections use a distinct semantic color (`book`)
  and book icon in the schema tree and binder.
- The role supplies the book title; ancestors above a manuscript are never
  printed as divisions inside its exports.
- Without the role, the project is one manuscript as today. The
  **Book › Part › Chapter** preset still makes divisions of a single work.
  Never infer a role from the spelling of a name or ID.
- A manuscript is an ordinary section in `manuscript/structure.toml`.
  Keep scene files in place and IDs unique across the project. Membership
  follows ancestry. A move changes one order and carries all references.
- Existing single novels retain format 4. Choosing the role writes format 5
  (or keeps format 6+ if already upgraded). Returning to no manuscript levels
  writes format 4 again (or keeps format 6+). Opening a project never converts it.

## Where book boundaries matter

| Task | Scope |
|---|---|
| Navigate, search, plan | Project opens the existing planning views across all books. Opening a manuscript limits Continuous draft, corkboard and outline to its subtree. Show the scope in the header of each pane. Find in Project still reaches everything. |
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
