# Composable graphics (milestone 51)

A mystery writer wants a line for each suspect, a dot at every
appearance and an arrow from the discovery of a clue to its payoff.
Another writer wants to compare what the reader and each character
know. Both should be able to combine data and drawing instructions in
a [custom view](custom-views.md).

## Draw with data

Extend the versioned view definition with named data sources, scales
and an ordered list of layers. A layer draws a mark for each row of a
[query](datasets.md). Bind positions, sizes, labels and styles to fields
or explicit constants. Support points, lines, rectangles, text, arrows
and paths. Offer numeric, categorical, calendar and manuscript-position
scales, axes, legends and shared scales across layers.

For the mystery, use linked mentions to place dots by manuscript
position and character. Give the writer a choice of equal spacing per
scene or spacing by words. Draw arrows only for explicitly related
scenes, such as a [reference field](manuscript-fields.md) called
*Pays off*. Resolve both ends by scene ID. A missing target gets a
warning. Moving the payoff moves the arrow. Changing the character's
name updates the label.

For example, the first layer of the diagram places mentions on a shared
word axis. The view editor can add a second layer for the arrows using
the same scales.

```toml
version = 1
id = "appearances"
name = "Character appearances"
scope = "current-book"

[sources.cast]
source = "mentions"
filter = [{ field = "entry_type", op = "eq", value = "character" }]

[scales.position]
type = "manuscript-words"

[scales.person]
type = "categorical"

[[layers]]
source = "cast"
mark = "point"
x = { field = "word_offset", scale = "position" }
y = { field = "entry", scale = "person" }
select = "open-passage"
```

## Compose and inspect

- Start with a chart and expose its layers. Add, reorder, hide and edit
  a layer in the app or edit the same TOML by hand. Preview each change.
  Preserve the simpler chart format for ordinary views.
- Keep the values behind every mark inspectable. Selecting a dot opens
  its passage. An arrow offers both ends. An aggregate lists its rows.
  Retain a keyboard route to the same records through the table.
- Let an agent discover supported marks and bindings and use the
  [existing preview and proposal tools](agent-views.md). Share validation,
  layout and rendering between the app and headless previews. Report
  the layer, field and allowed alternatives on failure.
- Use the active theme and offer text or shape alternatives for color.
  Handle crowded labels, zoom, narrow windows and large type. Make
  clipped or omitted data visible in the preview report.

## Bound the format

Keep the vocabulary declarative. Longhand evaluates typed queries,
maps values onto scales and draws the result. Project files supply no
executable code, external resource loads or arbitrary file paths.
Interactions select, inspect and navigate existing records. Editing
the novel remains a separate writer action.

Check references, field types, cycles, finite coordinates and limits
on rows, layers and marks before drawing. Allow cancellation and explain
which limit was reached. Keep the source editable on failure. Preserve
unrecognized versions. Defer scripting until there is a concrete writer
request that these primitives cannot express.

## Check

Build the suspect diagram by hand, then through an agent proposal.
Compare the same view and book in both previews. Test a renamed suspect,
a deleted endpoint, simultaneous events, a very long gap, an empty
dataset and more marks than the limit. Select an arrow by keyboard and
follow both passages. Verify a cyclic definition fails locally and a
different saved view still opens.

## Version 1

A source is a dataset query. Only dataset names can occur on its right
side, so references to other queries and cycles fail during parsing.
All sources inherit the top-level book and scope. A position binds one
`field` or scalar `value` and names a scale. Choose `numeric`, `calendar`,
`categorical`, `manuscript-words` or `manuscript-scenes`. A manuscript
scale resolves scene IDs within the effective scope. Use `x2` or `y2`
for a second endpoint, for example
`x2 = {field="custom.payoff", scale="position"}`.

Marks are `point`, `line`, `rectangle`, `text`, `arrow`, `path`, `bar`
and `network`. Bind `label`, `size`, `color` or `group` to a field or
constant without a position scale. A group separates paths. The
`hidden` flag removes a layer from the drawing. The renderer escapes
text and uses a bundled font to rasterize the graphic for both clients.

Limits per view are 256 KiB of TOML, 16 sources, 32 scales, 16 layers,
5,000 output rows and 4,000 candidate marks. Each source has the dataset
input limit. Running calculations also bound contributing links per row
to keep overlapping windows within the source link budget.
