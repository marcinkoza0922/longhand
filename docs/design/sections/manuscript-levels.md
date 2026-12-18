# Manuscript levels (milestone 16)

The levels above the scene are the novel's schema, defined by the writer:
Part › Chapter by default, or Act › Chapter, Book › Part › Chapter, or only
Chapter. Before this, chapters were the only level: parts were in the design
but never built. **Built in milestone 16**; what was settled on the way is at
the end.

[Milestone 32](../improvements/multiple-manuscripts.md) adds a role
for the outer level to let a project contain several manuscripts.
Existing levels named Book continue to work as described here.

## The schema

In `longhand.toml`, levels form a branching tree via `parent` (omitted on top-level items):

```toml
[[manuscript.level]]
id = "part"
name = "Part"
in_book = true       # its titles are printed in manuscript exports

[[manuscript.level]]
id = "chapter"
name = "Chapter"
parent = "part"
```

- **Any base/leaf level (one with no sublevels) is a text file.** Parent levels (ones with sublevels) are folders; clicking a parent section opens all of its descendant text files together in one editable combined page.
- **No `required` flag.** All non-manuscript levels are optional (e.g. a
  chapter may stand outside a part, as a prologue does). Legacy `required`
  keys in older manifests are ignored on load and stripped on save.
- **`in_book`** (**Include in manuscript**, on by default for container and
  heading levels, off by default for `Scene` in presets) controls whether a
  level's titles are printed as headings in manuscript exports.
- **At most five levels inside any manuscript** (four container levels plus a
  leaf text level), so that headings inside text files still fit under them in
  exports. Multiple branches can sit side by side.
- **No `[manuscript]` table** means the default, `Part › Chapter › Scene`. Existing
  parentless multi-level lists upgrade automatically to a linear chain on
  load; multi-root trees write `level_tree = true` when every level is a root.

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

Format 7 adds an optional `template` key to a lowest-level section. It selects a [chapter template](../improvements/chapter-and-scene-templates.md) by ID and stays with that section during moves.

Format 8 adds an optional `custom` table under each section, using the same
typed values as [scene fields](../file-formats/scenes.md#custom-fields).
Each level has its own definitions in `[[manuscript.field]]`.

## Changing the schema

Starting presets (**Act › Chapter › Scene**, **Chapter › Scene**,
**Book › Act › Chapter › Scene**, **Series (Volume › Act › Chapter › Scene)**)
and optional special front- and back-matter leaf sections (**Dedication**,
**Foreword**, **Preface**, **Introduction**, **Prologue**, **Denouement**,
**Epilogue**, **Afterword**, **Acknowledgments**, **Appendix**) are chosen in
the **New project** dialog when creating a project (default location
`~/Documents/Longhand Projects`).

Project settings has a unified **Schemas** page whose live tree shows **Project**
(nested levels acting as folders when they have sublevels and as text files at
the leaves) alongside **Codex**
(types and subtypes). In both trees, **+** adds a child level/subtype, fields
are added and edited in the right-hand pane, tree items can be dragged to
reparent/reorder, and fields can be dragged to reorder. Each Project level has
its **Name** (renaming automatically derives its fresh ID and migrates sections,
custom fields, section references and saved views), either **Include in
manuscript** (only on sublevels of a manuscript level) or
**Manuscript** (only outside a manuscript, and disabled whenever a sublevel is
already a manuscript — the two toggles never appear on the same level), and
a red **Delete** button (disabled while the level has sublevels, sections, or is
the sole level).
What a change does to the novel's sections:

| Change | Sections |
|---|---|
| Rename a level | nothing moves; its ID updates and sections, fields, references and views migrate automatically |
| Add a top-level item | nothing moves |
| Add a sublevel under a base text-file level | existing text files convert automatically into folders, each holding a child text file with its prose intact (and custom fields for the parent level move onto the folder) |
| Move a level to another parent | sections stay in reading order and reattach to valid ancestors |
| Mark a level as **Manuscript** | runs of descendant sections outside one are wrapped in a new manuscript section |
| Delete an empty leaf level | nothing moves (refused if it has sublevels, sections, or is the sole level); if its parent becomes a leaf again, empty parent folders convert into empty text files |

- A change that moves or removes sections **asks first**, with counts
  ("Remove Part? Its 3 titles are lost; the 24 chapters stay in order"),
  and is one commit, after a snapshot. The rest apply at once, as every
  novel setting does.
- `structure.toml` is written before `longhand.toml`. If the app stops
  between the two, the sections are marked as above, and none are lost.
- Reading order never changes, whatever is done to the schema.

## In the app

- **Commands.** **New chapter** (`workspace::NewSection`, with the Standard
  key it had) makes a section of the chapter level, and its label uses that
  level's name ("New chapter"). **New section…**
  (`workspace::NewSectionOfLevel`) asks which level. The binder's context
  menu and **+** button on each directory list only its direct child levels
  (e.g. **New part** on Project, **New chapter** on a part, **New scene** on
  a chapter). **Change ID…** is omitted from the binder context menu.
  **Move to…** (`workspace::MoveTo`) works on scenes, sections and notes.
  For manuscript items it lists only the places the schema allows.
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
- **DOCX, ODT and Markdown import**: headings above the chapter's become the
  level above, where they were left out with a warning.

## Testing

- Core: each schema change as a property test over random structures, where
  the scenes' reading order is the same before and after and no scene is
  lost; every hand-made mistake above. The
  `structure.toml` reader and writer get a fuzz target
  ([Fuzzing](../../fuzzing.md)).
- Golden exports with and without parts, and with a prologue outside them.

## Settled while building it

- **Two commands**, not one: a key that makes a chapter at once and one that
  asks are both wanted. With a single level, New section… doesn't ask.
- **A new upper section starts empty** and is selected in the binder; only
  one of the lowest level gets a first scene. A new scene with a part
  selected goes to its last chapter, and one with no chapter gets one.
- The [chapter template](../improvements/chapter-and-scene-templates.md#rendering-and-storage)
  chooses digits or Roman numerals for the new chapter's suggested title.
  Upper sections keep digits.
- **The level's name in commands** is in a global (`commands::LowestLevel`)
  that the workspace keeps; the menus are rebuilt when it changes.
- **"Chapters" in code** are the sections of the lowest level and any other
  that holds scenes by mistake (`Project::chapters`), so a misplaced scene
  is still counted, exported and listed. They are numbered through the
  novel, not within their part.
- **Mistakes** are marked "● misplaced" in the binder, with the reason in
  the tooltip.
- **Settings.** The levels are one setting, `manuscript.level`, with a
  control of its own (`Control::Levels`). It isn't written as a value:
  `SettingsSource::change_levels` plans the change, and asks when it has
  effects on the sections (`Reshaped::effects` says them). The presets
  stand in for Reset. Comments in `longhand.toml` are kept. If it can't be
  written, `structure.toml` is put back as it was.
- **A level made required** takes in each run of neighbours outside it,
  even when there are existing sections of it beside them: joining those
  would be a guess.
- **Exports**: see [Export](../import-export/export.md). Imports: see
  [Import](../import-export/import.md).
- **Agents**: `find_problems` takes any section's id as its `scope`.
- **The fuzz target** is `structure`: a hand-written `structure.toml`
  through what the binder and the settings page do.
