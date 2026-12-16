# Chapter and scene templates (milestone 34, planned)

A chapter called “The letter” in the binder might open with “Chapter 7”,
with “Michael” or with no visible heading. Emma’s scenes might start with
three diamonds. Keep these choices separate from the prose and from the
writer’s [Writing and Reviewing layouts](layouts.md).

## Define a template

In **Project settings › Templates**, show the result on a short example
from the active manuscript. Offer named templates for the lowest section
level (usually Chapter) and for scenes. Each kind starts with one
editable default matching the existing output.

| Template | Choices |
|---|---|
| Chapter | Title, number, both, custom text or no heading. For custom text offer the number, title and opening POV as insertable fields. Choose a [named style](draft-formatting.md) for the heading and the usual break between scenes. |
| Scene | Inherit the chapter’s break or specify a marker or blank space. Optionally supply an initial POV for new scenes. |

Let each manuscript choose which of the project’s templates to offer.
When a writer adds a second template they can replace the default or keep
both. Count only the choices available for the item being made.

For example, **Michael** prints “Michael · 7” and uses `* * *` between
scenes. **Emma** prints “7” above the title and uses `◆ ◆ ◆`. The writer
can also use one chapter template and give just Emma’s scenes a different
marker. A POV default fills an empty field once. Editing a template never
rewrites a character assignment. A later POV change leaves an explicit
template choice alone.

## When to ask

- **One applicable template** means New chapter or New scene behaves
  exactly as today. With several, open a keyboard picker with a preview,
  the usual choice first. Escape cancels before anything is created.
  Apply this to row buttons, menus, keys, the palette and planning views.
- Ask once for the item the writer requested. A chapter template can
  specify the first scene’s template. Otherwise the automatically created
  scene uses the scene default. A chapter created to hold a new scene
  likewise uses the chapter default. Imports use defaults in bulk.
- Offer **Change template…** on existing chapters and scenes. Show the
  effective template and where an inherited choice comes from. A split
  copies the original choice, a merge keeps the first, and a move keeps
  explicit choices while inherited breaks follow the new chapter.

## Rendering and storage

Number chapters in manuscript order within the [book](multiple-manuscripts.md).
Hiding a heading keeps the chapter boundary, binder title and a useful
navigation label. In a chapter the incoming scene determines the break
before it. Resolve its override, then the chapter’s choice, then the
project default. After filtering empty or omitted scenes there is no
marker before the first or after the last. Breaks typed inside prose stay
where the writer put them.

Resolve headings and breaks once in the [export model](../import-export/export.md).
Show them in Read, the preview, EPUB, book PDF and Markdown where supported.
Offer the same choices for custom DOCX, ODT and PDF output. Keep Standard
Manuscript Format available with its conventional headings and `#`
separators. Show which choices the selected format will use or omit.

Keep definitions with stable IDs in `longhand.toml`, chapter choices on
sections and scene choices in [scene metadata](../file-formats/scenes.md).
Absent keys use defaults. Keep references through renames. Before removing
a template show affected chapters and scenes and ask which template takes
its place. Report an unknown ID and preserve it on save. Verify older
versions cannot silently drop the new assignments on reorder.

**Check** one and several templates, keyboard cancellation, a chapter
that creates a first scene and a mixed-POV chapter with a filtered middle
scene. Compare Read and every output, including navigation for a hidden
heading. Reorder chapters, change a template, reopen and verify unchanged
prose, annotations and existing POVs.
