# Chapter and scene templates (milestone 34, done)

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
Each chapter template chooses decimal digits (the default) or uppercase
Roman numerals. Apply the choice to **Number**, **Both**, and `{number}`
in a custom heading. It also formats the suggested binder title at creation,
including when a new scene needs a chapter. The title counts existing
chapters in that book even when inserting in the middle. Changing templates
or moving a chapter never rewrites a saved title or ID.

Hiding a heading keeps the chapter boundary, binder title and a useful
navigation label. In a chapter the incoming scene determines the break
before it. Resolve its override, then the chapter’s choice, then the
project default. After filtering empty or omitted scenes there is no
marker before the first or after the last. Breaks typed inside prose stay
where the writer put them.

Resolve headings and breaks once in the [export model](../import-export/export.md).
Show them in Continuous draft, the preview, EPUB, book PDF and Markdown where supported.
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
scene. Compare Continuous draft and every output, including navigation for a hidden
heading. Reorder chapters, change a template, reopen and verify unchanged
prose, annotations and existing POVs.

## Implementation

- The first saved definition, offer list or explicit assignment requires
  format 7. The format 6 reader would discard an unknown field when
  rewriting the flat section list. It rejects a format 7 manifest before
  loading the structure. Merely opening the settings leaves the version
  alone. Changes to levels and draft styles keep the higher version.
- `[[templates.chapters]]` and `[[templates.scenes]]` hold ordered
  definitions. Each kind defaults to one entry with ID `default`. The
  optional `chapters` and `scenes` lists in `[templates.offer]` and
  `[manuscript.books.<id>.templates]` name the choices in order, default
  first. A book inherits each omitted list independently. The project
  offers all definitions unless restricted. The footer selects the scope.
- With one choice the item follows the default. Picking one explicitly
  stores `template` on the item. The picker for an existing item includes
  its current explicit choice even after a move out of scope. Missing IDs
  remain on disk and use a fallback until repaired.
- Custom fields are `{number}`, `{title}` and `{pov}`. Expansion is a single
  pass. Chapter numbers track binder order within the manuscript, even
  when a status filter omits a chapter. The opening POV comes from the
  first written scene still included. A missing POV expands to empty text.
  A missing marker inherits and an empty string requests blank space.
- The optional `number_style = "roman"` on a chapter template uses standard
  subtractive numerals through 3999. Larger numbers use digits. An omitted
  style or `"decimal"` uses digits throughout. The format stays at 7 for
  templates alone. Older readers that support templates ignore this key.
- Continuous draft retains the small clickable scene labels for editing. Export
  previews the first opening and distinct breaks for the chosen filter.
  Markdown puts two heading lines on one line and uses an HTML comment
  for a hidden opening. [Submissions](submissions.md) removed the internal
  chapter ID from this comment. EPUB and PDF keep the
  binder title for navigation when the heading is hidden. The draft
  options for Office and manuscript PDF share the same templates.
