# Collating the manuscript

Drafting happens in the freeform [binder](manuscript-levels.md). **Collation**
is the separate step that turns ordered folders and documents into a
complete, structured `Book` for reading, [export](../import-export/export.md),
[submissions](../improvements/submissions.md) and
[book layout](../improvements/book-layout.md).

## Design principles

1. **Binder order is canonical.** Collation always walks items in binder
   reading order, so reordering or setting a chapter aside in the binder
   updates the draft immediately without syncing a second list.
2. **Hints guide the default; nothing is enforced.** Explicit
   [collation hints](manuscript-levels.md#collation-hints) shape the default
   assembly, and clean folder hierarchies are auto-detected even with no
   hints at all.
3. **Overrides are ephemeral.** Inside Collate, the writer can freely
   override which items go in and how they are separated for that run,
   without saving brittle per-item overrides back to disk where later
   binder edits would make them go stale.

## Default collation algorithm

Given the binder tree in preorder (or a chosen root folder when collating
one book in a multi-book project):

1. **Filter exclusions.** Skip any item with `excluded = true` and its
   entire subtree.
2. **Unwrap transparent groups.** Folders hinted as `group` emit no heading
   and do not increase structural depth; their children participate as if
   placed directly in the enclosing container.
3. **Honor explicit hints.**
   - `volume`, `book`, `part` and `act` open a division (title page / heading level).
     Nested division hints — even an `act` inside an `act` — simply nest
     one division level deeper (capped at heading level 4 so scene headings
     still fit), never failing or blocking export.
   - `chapter` opens a numbered chapter. All unhinted descendant documents
     become scenes of that chapter in order, separated by scene breaks.
   - Special designations (`dedication`, `foreword`, `preface`,
     `introduction`, `prologue`, `interlude`, `denouement`, `epilogue`,
     `afterword`, `acknowledgments`, `appendix`, `glossary`) open an
     unnumbered section with its binder title (and do not increment chapter
     numbering). Descendant documents join that section as scenes.
   - `scene` joins the current chapter (or opens an untitled run if no
     chapter is open), separated from the previous scene by a scene break.
4. **Auto-detect unhinted structure.** When items have no explicit hint,
   collation inspects the maximum folder depth of the unhinted tree above
   documents (ignoring `group` folders):
   - **Depth 0** (flat documents): each document becomes a numbered chapter.
   - **Depth 1** (`Folder › Document`): folders become numbered chapters;
     documents inside them become scenes. A standalone document sitting
     beside chapter folders (such as a Prologue or Epilogue) becomes its
     own chapter instead of attaching to the previous chapter.
   - **Depth 2** (`Folder › Folder › Document`): outer folders become
     divisions (level 1, e.g. Parts/Acts); inner folders become numbered
     chapters; documents become scenes. A document directly inside an outer
     folder or at the root becomes its own chapter.
   - **Depth 3+** (`Folder › Folder › Folder › Document`): outermost folders
     become top divisions (level 1), intermediate folders become nested
     divisions, innermost folders holding documents become numbered
     chapters, and documents become scenes.

Empty folders and chapters with no written prose are omitted from the
compiled `Book`, matching existing export rules.

## The Collate workspace

Open **Collate…** from the File menu, the Manuscript header, Export, or the
command palette.

- **Scope & preset rule**: defaults to the whole binder (minus excluded
  items) with **Auto** detection. The writer can optionally scope to a
  single top-level folder (for multi-book projects) or switch the base rule
  to *Chapters & Scenes*, *Acts › Chapters › Scenes*, *Every Document is a
  Chapter*, or *Single Continuous Draft*. In a series, **Whole manuscript**
  lets the writer select a book in Export. A folder selected in Collate
  sets the scope for Export. Both paths preserve this run's choices,
  including exclusions on folders above the selected book.
- **Assembly tree**: shows every binder item in reading order with:
  - an **Include** checkbox that starts from the binder's exclusions.
    A child can override an unchecked parent. Clearing that choice returns
    the child to the parent's current setting for this run,
  - its resolved designation (`Act (auto)`, `Prologue (hint)`,
    `Chapter (override)`), editable per row for this collation run —
    including **Continue** (join seamlessly into the previous document with
    no scene break),
  - live word count and resulting chapter numbers.
- **Formatting**: project-level [chapter and scene templates](../improvements/chapter-and-scene-templates.md)
  (heading style, decimal/Roman numbering, scene break marker) apply to the
  collated output.
- **Live preview & actions**: displays the assembled table of contents,
  total words and rendered Continuous draft / Reader preview. From here the
  writer can launch **Export…** (Markdown, DOCX, ODT, EPUB, PDF),
  **Book layout…**, or **Reading mode** using the exact collated `Book` on
  screen.
- **Reset overrides** snaps back to binder exclusions + hints + auto-detection.
  Closing Collate discards ephemeral per-item overrides; only explicit edits
  to project formatting defaults (templates, scene break) persist.

## Relationship to live views

Live drafting views do not wait for a manual collation run:

- **Word counts, Progress goals and Story continuity** (Timeline, Knowledge
  Matrix, Thread Graph, Findings) always use the default collation (binder
  exclusions + hints + auto-detection), updated live as the writer moves or
  excludes items.
- **Opening a folder in the binder** shows its own contents in Continuous
  draft, Corkboard or Outline regardless of whether the folder is excluded,
  so set-aside drafts remain easy to read and edit.
