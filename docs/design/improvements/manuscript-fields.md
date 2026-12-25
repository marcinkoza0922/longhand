# Custom manuscript fields (milestone 43 — retired)

> [!IMPORTANT]
> **Retired / superseded by [Codex schema redesign and manuscript field simplification](codex-schema-redesign/README.md).**
> Custom manuscript fields (`[[manuscript.field]]`, `SceneMeta::custom`,
> `Section::custom`, and the Folder/Document branch in Schemas) have been
> removed. Scenes now carry two built-in optional metadata fields:
> **`location`** (referencing a Codex `location` or subtype and feeding travel
> audits) and **`author`** (inheriting from enclosing folder → manuscript
> byline → project author). Folders also carry an optional **`author`**
> override. The original specification is kept below for historical context.

Give a chapter a *Dramatic question*, a scene a *Location* from the
Codex and an act a *Turning point*. A writer who adds no fields keeps
the current forms. [Planning with custom fields](planning-fields.md)
brings the same values to cards, columns and filters.

## Define and fill in a field

In **Project settings › Schemas**, choose **Document** or **Folder**
(replacing per-level manuscript schemas in
[format 11](../sections/manuscript-levels.md#built-in-fields-and-views);
existing legacy level field targets remain preserved on disk). Define a
name, stable key, kind, optional help and display order. Show a sample
control while editing. The inspector for that kind of item shows the
controls in the chosen order. A folder's answer belongs to the folder.
Documents have their own answers only for fields defined on documents.

Share the [Codex field editor](../file-formats/entity-sheets.md), pickers
and validation. Support text, long text, numbers with optional bounds,
single and multiple choice, free lists, yes/no, dates in a project
calendar, Codex references and references to scenes or sections.
Allow a reference to restrict its target type or level and to take
several values. Show a missing target by ID so the writer can repair it.
An unanswered question differs from zero, No and an empty list.

## What to save

Keep definitions in `longhand.toml`. For example, this project has a
level with ID `chapter`.

```toml
[[manuscript.field]]
target = "scene"
key = "tension"
name = "Tension"
kind = "number"
min = 1
max = 10

[[manuscript.field]]
target = "scene"
key = "purpose"
name = "Purpose"
kind = "enum"
options = ["Setup", "Clue", "Reveal", "Payoff"]

[[manuscript.field]]
target = "level:chapter"
key = "question"
name = "Dramatic question"
kind = "longtext"
```

Use `scene` for scenes and `level:<id>` for a level, even one called Scene.
Store values under `custom` in the [scene details](../file-formats/scenes.md)
or the section's entry in `manuscript/structure.toml`. Use keys and
typed IDs in references. Keep labels editable. Preserve unknown values
and report invalid ones without rewriting them on unrelated edits.
Keep planning data out of compiled books and prose word counts.

Older versions can drop section fields on reorder. Follow the
[template upgrade](chapter-and-scene-templates.md#implementation)
precedent. Raise the minimum project format on the first save that
needs the fields, before writing values. Opening or cancelling a
definition leaves the format alone.

## Changes to the book

- Renaming a label keeps the key. An explicit ID change updates typed
  references, including in [saved views](custom-views.md). Before
  removing a level, field or option, show affected values and uses.
  Offer to migrate compatible values or retain them for recovery.
  Checkpoint before any loss and allow cancellation.
- Reordering keeps values. On a [split](../editor/split-and-merge.md)
  leave the original values on the first scene. On a merge fill missing
  values from the second and ask about conflicts before committing.
  Redirect references to the merged scene. Preserve both drafts in History.
- Expose definitions and typed values through the existing MCP reads.
  Only the writer can save manuscript changes. [Milestone 50](agent-views.md)
  lets an agent propose values and definitions.

## Check

Create the three example fields, set a lower bound and enter a value
outside it. Test No, zero and missing separately. Rename a referenced
location, reorder a chapter, split and merge scenes, change the schema
and restore the checkpoint. Check the prose and exports are identical
after edits confined to custom fields. Verify an older version of Longhand
refuses an upgraded project before it can discard section values.
