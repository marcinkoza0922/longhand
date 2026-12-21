# Manuscript folders, documents and roles

Writers choose reading order in the binder. A document contains prose. A
folder holds other items in any combination, to any depth. Opening a folder
shows its descendants together in Continuous draft. The Codex keeps its
[types and subtypes](codex.md) across all the project's manuscripts.

## The schema

Each item can have one role. All levels are optional. A role applies to
exactly the document or the whole folder where it is assigned.

| Role | Meaning |
|---|---|
| None | A working folder or document. Its title stays out of print. |
| Manuscript | An independent work with a title, export, goals and settings. |
| Book | A titled division of one work. |
| Part or Act | A titled division within a book or directly in the work. |
| Chapter | A chapter with its own opening, numbering and template. |
| Scene | A unit of prose within the current work. |

A named role can only occur below roles higher in the table. Part and Act
are peers. Ignore ordinary folders when checking ancestry. A scene folder
can group plain documents. For example, a chapter can be a document, or it
can have twenty scenes under several ordinary folders. A manuscript cannot
start partway through that chapter.

Check the destination and the contents of an entire moving subtree, including
when a folder's own role changes. Reject cycles, children of documents and
crossed boundaries. Offer only valid choices in the binder. A malformed
hand edit stays visible for repair. Mark the affected item and block export
of an invalid hierarchy.

## Where the structure lives

`manuscript/structure.toml` lists items in preorder. Each `in` refers to
its parent's stable section ID. A document names one scene file. A folder
has no file. Moves, renames and role assignments keep prose at its existing
path under `manuscript/scenes/`.

```toml
[[section]]
id = "arrival"
title = "The Arrival"
level = "chapter"
role = "chapter"

[[section]]
id = "letters"
title = "Letters"
level = "folder"
role = "none"
in = "arrival"

[[section]]
id = "dockside"
title = "At the docks"
level = "document"
role = "none"
in = "letters"
scenes = ["dockside"]
```

Format 10 records an explicit `role` on each new or reclassified item.
`level` identifies the planning fields. Ordinary items use `document` or
`folder`. Older items without a role retain the manuscript, chapter,
leaf and heading behavior of their original level in `longhand.toml`.
Opening a project requires no rewrite. A legacy level named Book alone
does not imply an independent work.

## Changing the schema

The writer chooses **New document…** or **New folder…** from a binder row
and can use **Change role…** later. **New chapter…** starts a folder with
its first scene. **Convert to folder** keeps a document's boundary and
section ID, placing its original prose in the first child. Splitting a
single-document chapter or manuscript does this automatically. Binder undo
covers role changes and conversion.

### From one novel to several

A single implicit manuscript appears as **Manuscript**. **New manuscript…**
and **New top-level folder…** beside the binder filter always add a peer,
regardless of selection. On the first addition, give the original draft
a manuscript folder with the project title. Keep its existing item IDs,
order, EPUB ID and shared Codex. Leave unplaced scenes unplaced. Undo
restores the previous order and manifest together.

As soon as a manuscript is explicit, show the actual roots directly,
including any folders that group works. A folder outside the manuscripts
offers **New manuscript** in Continuous draft. A folder inside a work
offers **New scene**. The selected **Manuscript** tab opens the combined
view of all works.

### Settings and presets

Project settings offers shared [planning fields](../improvements/manuscript-fields.md)
for roles, documents, folders and legacy types. Project presets provide a
starting point. The writer can introduce any role later. Codex types remain
editable independently.

## Export and import

With no designated manuscript the project exports as one work. With
designated manuscripts the writer chooses one for export or import. Only
that item and its descendants belong to that work. Flag documents outside
all manuscripts in the binder. An unplaced scene remains outside the order.

Traverse the selected work in binder order. Book, Part and Act titles
introduce divisions. A chapter combines all its prose under one opening.
Consecutive documents outside chapters form an untitled run until a
division or chapter intervenes. Ordinary folders add no break or heading.
The submission selector uses the same grouping. Imports into an explicit
manuscript folder append divisions, chapters and their scenes. A manuscript
document must be converted to a folder before importing into it.
