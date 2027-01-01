# Drafting and collation

Implementation plan. Ship each stage with its own requirements, tests and
manual changes. The writer chooses what the reader should experience.
The edition chooses how to achieve it.

## 1. Number the binder (implemented)

Add **Numbering scope** to manuscript settings. Persist it with the
manuscript's structure, defaulting missing values to **Whole manuscript**.
Offer **Direct parent**. Use the existing project save, refresh and undo
paths. Check format compatibility before writing new fields. Test opening
older projects, switching books in a series and reopening each book.

In `longhand-core/src/structure/`, walk the complete manuscript tree in
binder order. Collect item IDs by resolved hint and scope. Use the existing
explicit and legacy precedence from [PROJECT-012](../spec/project.md#project-012).
Skip unresolved items. Count folders and documents together for every
`CollationHint`, including Scene, Group, Plate and all front and back matter.
For direct parent use the immediate parent's ID, with one shared root for
top-level items. For whole manuscript use one group per hint.

Enumerate each group from one. Return a number by item ID only for groups
with two or more members. Derive this once per structure or setting change.
Include excluded and empty items so planning and filtering preserve labels.
Keep temporary collation overrides, samples and inferred print chapters
outside this calculation. Store no manual indices.

Use the result in `workspace/binder_panel/labels.rs` alongside the existing
hint name. Preserve titles and IDs. Check compact rows, tooltips and
accessible labels. Test moves, reparenting, hint changes, deletion and
undo, including the transition back to a singleton. Cover every hint
with a table-driven test.

Acceptance example. Two acts each have a prologue and respectively six
and four chapters. Whole manuscript gives Prologue 1 and 2 and chapters
1–10. Direct parent gives two unnumbered prologues and chapters 1–6
and 1–4. Both show Act 1 and Act 2. An organizational folder creates
another direct-parent scope.

## 2. Carry opening and navigation intent through collation (implemented)

Extend folder and document metadata and the binder menu near
**Collation hint…**. Add **Opening** with **Use edition default**,
**Continue**, **New page** and **Recto**. Add **Show in contents**,
default on, for generated navigation entries. Reuse the hint editor's
cancel, save and undo behavior. Check duplication, split, merge,
archive and project round trips. On split retain the opening on the
original item. On merge warn before losing an explicit interior opening.

In `longhand-core/src/collation/plan.rs` resolve intent after inclusion,
grouping and sampling. Attach each opening to the first surviving
content of its item, including its generated heading. Skip empty
subtrees. At coincident openings use the nearest explicit choice,
falling back to the edition. Preserve interior openings in joined
chapters. Carry source IDs for preview diagnostics.

Apply openings in the print edition's pagination pass. Continue allows
flow subject to physical constraints. New page starts a fresh page.
Recto advances to the next available recto using edition spread rules.
Reuse an already empty eligible page. Test both starting parities,
front matter, nested choices and a sample starting inside a folder.
For reflowable output request a page break for New page and Recto
and report the parity limitation. Reading mode keeps continuous flow.

Filter generated contents and EPUB navigation by source ID while
preserving the heading, reading order and link targets. Promote visible
children of hidden entries. Check print contents, EPUB navigation and
any generated bookmarks. Keep author-facing binder navigation complete.

## 3. Make scene changes visible (implemented)

Add **Make break visible** to the incoming scene boundary. Store it on
the following document so it travels with that scene. Default to the
current edition behavior. Resolve the boundary against the preceding
included scene. Suppress it at the start of a selection. A visible
break overrides a continuous join. Use the edition's separator or a
visible fallback such as a centered asterisk. Keep it with the next
paragraph even at the top of a page. A generated heading can serve
as the visible transition.

Support the same intent on an authored interior scene break. Transfer
it when splitting consumes the break and restore it when merging.
Test Reading mode, print, manuscript export and EPUB with a break at
the page edge, an excluded neighbor and a temporary join.

## 4. Preserve relationships inside prose

The paragraph menu stores layout in the draft prefix. A group links
each paragraph to its successor with `keep=next` and ends with
`keep=end`. Shape and reveal use independent switches. Print uses
physical page parity and measures groups against the edition's body.
Standard manuscript layout omits the choices. Draft manuscript files
and EPUB request page breaks. Markdown retains the draft instructions.

Extend the existing draft representation in `longhand-core/src/draft/`
and scene HTML round trip. Prototype block controls on selected paragraphs.
Reuse hard breaks and existing spread handling. Keep the controls visible
when editing the affected blocks. Define clipboard, undo, cut, split and
merge behavior before adding export support.

- **Keep together** groups consecutive blocks. Move the group to the
  next page if it fits there. For oversized groups allow internal breaks
  and report the exception. Test an epigraph and attribution, a signed
  letter and a poem longer than one page.
- **Preserve shape** retains authored line endings, leading indentation
  and meaningful spaces. Measure against the available width. Flag
  overflow in preview and allow wrapping as a fallback. Test narrow
  pages, mixed emphasis and editable whitespace after reopening.
- **Reveal after page turn** marks a boundary before a block or item.
  Place the reveal on a later spread than the last setup line. Check
  actual facing pages after pagination, including images and inserted
  blanks. Report incompatible opening or spread constraints. In
  reflowable editions request a break and explain the limitation.

Keep structural markers out of word counts and preserve anchors across
edits. Test HTML persistence, projection, clipboard and each supported
export. Show unsupported intent in export preview by item and reason.

## Delivery checks

Update Project, Workspace and Interchange requirements in the first
two stages and Editor requirements for prose changes. Cover persistence
and agent interfaces wherever their exposed fields change. Check the UI
style guide and audit, inspect binder and preview screenshots, and run
`cargo nextest run --profile agent`, `cargo xtask lint` and `cargo lint-rs`
for each implementation change.
