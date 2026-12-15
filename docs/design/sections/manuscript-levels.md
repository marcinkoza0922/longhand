# Manuscript levels (milestone 16)

The levels above the scene are the novel's schema, defined by the writer:
Part › Chapter by default, or Act › Chapter, Book › Part › Chapter, or only
Chapter. Before this, chapters were the only level: parts were in the design
but never built.

## The schema

In `longhand.toml`, from the top level down:

```toml
[[manuscript.level]]
id = "part"
name = "Part"
required = false     # chapters may stand outside any part
in_book = true       # its titles are printed in exports

[[manuscript.level]]
id = "chapter"
name = "Chapter"
```

- **The lowest level holds the scenes.** It is always required and always
  in the book, so it has neither key. Scenes in none of its sections are
  Unplaced scenes, as today.
- **`required`** is the writer's choice for each upper level. Off (the
  default), a chapter may stand outside any part, as a prologue does. On,
  every chapter must be in one, and the app doesn't offer anything else.
- **`in_book`** (on by default) is for levels that only help to plan: many
  writers think in acts and never print them.
- **At most four levels**, so that headings inside scenes still fit under
  them in exports.
- **No `[manuscript]` table** means the default, the two levels above. A
  novel with no parts looks exactly as it did.

## Where the structure lives

Still in `manuscript/structure.toml` alone: reordering changes one file,
scene files never move, and levels are folders only in the binder.

```toml
[[section]]
level = "chapter"
id = "prologue"
title = "Prologue"
scenes = ["the-wreck"]

[[section]]
level = "part"
id = "part-one"
title = "Part One: The Harbour"

[[section]]
level = "chapter"
id = "arrival"
in = "part-one"
title = "The Arrival"
scenes = ["dockside", "customs-house"]
```

- **A flat list**, where each section names the one it is `in`. Nested
  TOML tables three deep are hard to read and to edit by hand, and moving a
  chapter would move a block of text between them.
- **Order**: sections in the same parent are in the order of the file. The
  app writes the list in reading order.
- **Ids** are unique across all levels.
- **Mistakes** made by hand don't lose anything. A section whose `level`
  isn't in the schema, whose `in` doesn't exist or isn't of a higher level,
  or which is outside a level that is required, is shown where the file has
  it, marked, with a problem reported. Two sections with one id, or a scene
  placed twice, are errors, as today.
- **Existing novels** aren't updated: `format` becomes 3, and older ones
  are refused, as for [format 2](codex.md#existing-novels).

## Changing the schema

Novel settings gets a **Manuscript** page: the levels in order, each with its
name, **Required** and **In the book**, buttons to add and remove a level,
and presets (Chapter; Part › Chapter; Act › Chapter; Book › Part › Chapter).
What a change does to the novel's sections:

| Change | Sections |
|---|---|
| Rename a level | nothing moves; the id stays |
| Add an optional level | nothing moves |
| Add a required level, or make one required | each run of neighbours with no parent at that level is put in a new one ("Act 1") |
| Remove an upper level | its sections go, and what they held takes their place; their titles are lost |
| Remove the lowest level | its scenes go to the section above, in order; a section with none above gets one |
| Choose a preset | levels are matched by position from the bottom: matches are renamed, the rest added or removed |

- A change that moves or removes sections **asks first**, with counts
  ("Remove Part? Its 3 titles are lost; the 24 chapters stay in order"),
  and is one commit, after a snapshot. The rest apply at once, as every
  novel setting does.
- `structure.toml` is written before `longhand.toml`. If the app stops
  between the two, the sections are marked as above, and none are lost.
- Reading order never changes, whatever is done to the schema.

## In the app

- **Commands.** New chapter becomes **New section…**: with the Standard
  key it has today, it makes a section of the lowest level, and its label
  uses that level's name ("New Chapter"). The binder's context menu lists
  every level that can be made there ("New Part", "New Chapter", "New
  Scene"). **Move scene to chapter…** becomes **Move to…**, for scenes and
  for sections, and lists only the places the schema allows.
- **Moving** up or down goes among a section's neighbours and, at the edge,
  into the next parent, as scenes do now. With an optional level it also
  stops between two parents.
- **Deleting** a section of the lowest level unplaces its scenes, as today.
  Deleting an upper one keeps what it holds, in its place in the order: it
  stands alone if the level is optional, and otherwise joins the section
  before it (or after). The last section of a required level can't be
  deleted while it holds anything.
- **Word counts** are shown on every level.
- **Elsewhere** (the timeline's and Progress's chapters, search results,
  the scene's facts in the inspector) the lowest level stands where
  chapters did, under its own name.
- **Agents**: `list_structure` nests the levels and names them. The
  structure and the schema stay the writer's alone.

## Export and import

- **The book** gets the upper sections that are `in_book`, each as a
  divider before its first chapter; one left with no written scene is
  dropped. Chapters, scene breaks and footnotes stay as they are.
- **DOCX, ODT and PDF**: the title on a page of its own, centred, as the
  heading level above chapters. **EPUB**: a file of its own, with chapters
  nested under it in `nav.xhtml`. **Markdown**: upper levels start at `#`
  and chapters go below them; a book without any keeps `#` for chapters.
- **Scrivener**: folders that hold only folders become sections of the
  upper levels, from the bottom up, instead of being flattened. Those
  deeper than the schema are still flattened, with a warning.
- **DOCX and Markdown import**: headings above the chapter's become the
  level above, where they were left out with a warning.

## Testing

- Core: each schema change as a property test over random structures, where
  the scenes' reading order is the same before and after and no scene is
  lost; every hand-made mistake above. The
  `structure.toml` reader and writer get a fuzz target
  ([Fuzzing](../../fuzzing.md)).
- Golden exports with and without parts, and with a prologue outside them.
