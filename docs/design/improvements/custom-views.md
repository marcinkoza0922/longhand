# Custom views (milestone 49)

Show where tension falls across a novel. A 5,000-word scene covers
more of the reader's journey than a 200-word one. Let the writer choose
whether the horizontal axis measures words or scenes.

## Build a view

Offer **New view** in Story Tools and the palette. List saved views in
**Story Tools › Custom Views** once the first one exists. Choose a
[dataset](datasets.md), scope, filters, grouping and calculation. Start
with its table. Pick a chart and map columns onto axes, labels and
color. Preview the result and the rows that produced it side by side
or switch between them on a narrow screen.

Start with tables, bars, lines and scatter plots. Add distributions,
heatmaps and matrices for counts and relationships. Follow with timelines,
swimlanes and network graphs for dated records, threads and linked
entries. Offer only compatible columns for each role. Explain what data
a chart needs when it is unavailable. Keep the table accessible from
every chart, including when a layout is too crowded to label.

Allow naming, editing, duplicating and deleting a view. Save a versioned
TOML definition in `views/<id>.toml`. The controls and the text editor
edit the same definition. For example, with a numeric
[Tension field](manuscript-fields.md) on scenes, save

```toml
version = 1
id = "tension"
name = "Tension throughout the novel"
source = "scenes"
scope = "current-book"
order = "manuscript"

[chart]
type = "line"
x = "start_words"
y = "custom.tension"
points = true
point_color = "pov"
markers = ["chapter"]

[chart.y_axis]
min = 1
max = 10

[interaction]
select = "open-scene"
```

This draws one line in reading order. Color and label each point by
POV. Grouping into a separate line per POV would answer another
question. Leave a gap where the writer has yet to assess a scene.
Use the defined range when supplied, label units and disclose any
values outside the displayed range.

## Keep it connected

- Store the question and presentation in the project. Compute values
  locally as the draft changes. Keep zoom and current selection in
  device state. Show the effective book and filters. Reuse a view
  across a series or pin it to a particular manuscript by ID.
- Selecting a point opens its scene or record. Selecting an aggregate
  shows the contributing rows in reading order. Allow highlighting those
  scenes in the outline without changing the manuscript or the writer's
  saved view. **Back** restores the previous selection.
- Use the active theme, text labels and shapes or patterns as well as
  color. Offer keyboard navigation, an accessible table and sensible
  empty states. Recalculate in the background. Label an old result
  while updating and never show it as belonging to a different book.
- Validate the definition before rendering. If a field disappears,
  name it and offer to choose another. Preserve unknown versions and
  malformed files for repair. A bad view cannot stop the novel opening.
  View definitions and derived graphics stay out of manuscript exports.

## Check

Give *Harbour* a Purpose field. Group scenes by purpose, sum their words
and select a bar. Change one purpose on a card and verify the old and
new totals, highlighted scenes and table all agree. Switch to the
tension view, move a long scene and clear a value. Check the horizontal
distance and missing point. Reopen without an agent, switch themes,
use only the keyboard and try the view on the sequel.

## In the app

**New View** starts with the scene dataset. **Custom Views** opens
a searchable list or starts the first definition if the folder is empty.
The same dialog edits the query and its chart. Choosing the current
dataset again preserves the query, chart and selected result, as in
the [dataset explorer](../../spec/datasets.md#data-017). It clears superseded
results while updating. The table and chart share a snapshot, with a
table switch on narrow screens and a side-by-side preview on wide ones.
The mark picker reaches overlapping records. Back resumes the browser
and follows the selected source ID. Zoom and the selected source link live in the device’s view state.

Distribution counts distinct values. Heatmap and matrix group pairs and
count rows by default. For another calculation, group and calculate
first, then map the resulting columns. The measure key is `value`.
A timeline can use an event's numeric `tick` with the displayed story
date for ticks. A network arranges both ends of each link on a circle.
Each mark keeps a link to the row or group behind it.
