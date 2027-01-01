# Manuscript folders, documents and hints

The manuscript binder is a plain ordered tree of **folders** and
**documents**, nested to any depth. There is no manuscript schema and no
hierarchy enforcement. Assembling folders and documents into a finished book
happens in [Collation](collation.md).

## Folders and documents

- **A document** holds prose (one scene file under `manuscript/scenes/`).
  Documents are leaves and cannot contain children directly; **Convert to
  folder** turns a document into a folder with its original prose as the
  first child when needed.
- **A folder** holds any combination of folders and documents, to any depth.
  Opening a folder shows its descendants in Continuous draft, Corkboard or
  Outline.
- **Reading order** is the binder's top-to-bottom preorder. Reordering and
  moving items anywhere in the tree is always allowed, except cycles.
- **Two creation actions**: **New document** and **New folder**. No schema
  levels, no role-restricted menus and no blocked drop targets.

## Excluding from the draft

Any folder or document can be marked **Excluded from draft** (`excluded =
true`). Exclusion is inherited by the entire subtree.

- Excluded folders and documents appear subtly muted in the binder so what
  is set aside stays visible at a glance.
- Moving a chapter folder into an excluded `Set Aside` folder removes it
  from the active draft without deleting it or stripping its hint,
  annotations or Codex links. Dragging it back into an included folder
  restores it at its new position.
- Excluded items remain editable, searchable and linked to the Codex, but
  stay out of **word counts**, **Progress goals**, **Story continuity**
  (Reader Knowledge, Timeline, Thread Graph) and the default
  [Collation](collation.md).

## Collation hints

Any folder or document may carry an optional **hint** (`hint = "..."`).
Hints are visible in the binder and inspector and shape the default
[Collation](collation.md), but they **never enforce structure** in the
binder. A writer may freely place an `Act`-hinted folder inside another
`Act`-hinted folder, put a `Chapter` document inside a plain folder, or
leave every item unhinted.

| Category | Hints | Default effect in Collation |
|---|---|---|
| *(none)* | *(Auto)* | Inferred from folder hierarchy |
| **Structure** | `volume`, `book`, `part`, `act` | Major division heading / divider page |
| | `chapter` | Numbered chapter opening; descendant prose joins this chapter |
| | `scene` | Prose unit within the current chapter (separated by a scene break) |
| | `section` | A document continues the previous scene without a break. A folder is transparent to depth and height like Group. |
| | `group` | Transparent organizational folder — prints no heading |
| **Front matter** | `dedication`, `foreword`, `preface`, `introduction`, `prologue` | Unnumbered opening section |
| **Body special** | `interlude` | Unnumbered special section within the body |
| **Closing / Back** | `denouement`, `epilogue`, `afterword`, `acknowledgments`, `appendix`, `glossary` | Unnumbered closing or back-matter section |

Exclusion is stored independently from `hint`, so setting an item aside and
bringing it back preserves its hint.

## Where the structure lives

`manuscript/structure.toml` lists binder items in preorder. Each `in` refers
to its parent's stable section ID. A document names one scene file; a folder
has no `scenes` entry. Moves, renames, exclusions and hint changes never
move prose files under `manuscript/scenes/`.

```toml
[[section]]
id = "prologue"
title = "The Storm"
level = "document"
hint = "prologue"
scenes = ["the-storm"]

[[section]]
id = "act-one"
title = "Act One"
level = "folder"
hint = "act"

[[section]]
id = "arrival"
title = "The Arrival"
level = "folder"
in = "act-one"

[[section]]
id = "dockside"
title = "At the docks"
level = "document"
in = "arrival"
scenes = ["dockside"]

[[section]]
id = "set-aside"
title = "Set Aside"
level = "folder"
excluded = true
```

Format 11 adds optional `excluded` and `hint` fields on `[[section]]` and
removes the manuscript level schema from editing. New items use
`level = "folder"` or `level = "document"` and omit `role`. Opening an older
project (formats 4 through 10) requires no rewrite: legacy `role` or
`level` definitions map onto default collation hints in memory, while
existing custom field data stays intact. The first write of `excluded` or
`hint` upgrades the manifest to format 11.

## Built-in fields and views

- **Built-in `location` and `author`**: Custom manuscript fields have been
  removed (see [manuscript-fields.md](../improvements/manuscript-fields.md)).
  Scenes have two built-in optional fields — `location` (referencing a Codex
  `location` or subtype and feeding travel audits) and `author` (inheriting
  from enclosing folders, manuscript byline, or project author when blank).
  Folders also support an optional `author` override in
  `manuscript/structure.toml`.
- **Live story views & word counts**: Word counts, Progress, Timeline,
  Knowledge Matrix, Thread Graph and Findings follow the active draft —
  all non-excluded documents in binder order, grouped by the default
  [Collation](collation.md).
- **Agents**: `list_structure` returns the binder tree with each item's
  `kind` (`folder` or `document`), `excluded` state, optional `hint`, and
  `author` / `effective_author`, alongside the default collated chapter
  grouping.
- **Imports**: Scrivener, DOCX, ODT and Markdown imports create plain
  folders and documents in reading order, applying hints (`part`, `chapter`,
  and `excluded` for Scrivener items with `IncludeInCompile = No`) where the
  source supplies them.
