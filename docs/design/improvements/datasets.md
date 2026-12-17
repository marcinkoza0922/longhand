# Manuscript datasets (milestone 48)

Ask how many words Mara narrates in each chapter. A writer opening a
table and an agent asking the same question about the same revision
should get the same rows. Selecting a total should reveal how Longhand
arrived at it.

## Discover the data

Build the catalogue and query evaluator in `longhand-core`. Give each
dataset a stable name, row identity, column keys, types, units, optional
values, supported operations and links back to source records. Describe
the scope and what one row represents. Include [custom fields](manuscript-fields.md)
under `custom.<key>` on their target, with display names and choices.

| Dataset | One row represents | Useful columns |
|---|---|---|
| Scenes | A scene | Book, chapter, position, `start_words`, `end_words`, words, POV, status, custom fields |
| Sections | A manuscript section at a given level | Parent, order, title, scene count, words, custom fields |
| Codex | An entry of the selected type | Name, group, aliases, typed fields and references |
| Mentions | A linked occurrence | Entry, `entry_type`, scene, position in words (`word_offset`) and passage |
| Events | An event | Story time, participants, location and depictions |
| Threads | A thread's appearance in a scene | Thread, scene, order and distance from the previous appearance |
| Knowledge | A change of state | Fact, character or reader, step, state and source |
| Findings | A finding | Kind, check, author, status and affected scenes |
| Sessions | A writing session | Date, duration and recorded word changes |
| Reviews | A scene's latest decision in a pass | Scene, pass, date and whether the draft changed |
| Local checks | A match of an enabled [rule](local-rules.md) | Rule, scene, passage and position |

Begin with scenes and sections, then add the other datasets with
tests for their counting rules. Use the existing story model for thread
membership and knowledge order. Keep list-valued columns explicit. An
event with two participants is one event. Counting per participant
requires an explicit expansion. Never silently multiply the word count.

## Ask a question

In the app, preview a table by choosing a source, scope, columns,
conditions, groups, calculations and ordering. Use the same typed
request for [saved views](custom-views.md) and the read-only MCP tools
`list_datasets`, `describe_dataset` and `query_dataset`. For example,
the following query uses scene IDs for the result links and a Codex ID
for the POV.

```toml
source = "scenes"
scope = "current-book"
filter = [{ field = "pov", op = "eq", value = "mara-voss" }]
group_by = ["chapter"]
measure = "sum(words)"
order = "manuscript"
```

- Resolve the book explicitly in a series. The app supplies the active
  book for a relative scope. A headless client supplies its ID. Reject
  unresolved scopes. Unplaced scenes are available separately and have
  no position in the book. For shared records show which relationships
  determine inclusion. Indicate when older session data cannot be
  broken down by book.
- Compute order and cumulative positions before filtering, using the
  outline's word counts. Position zero is the start of the book. A
  mention's word offset counts the words before it from that same start. A
  filter on Mara leaves other characters' words in the distances.
  A gap between appearances excludes both bounding scenes. Use a stable
  reading-order tie break.
- Support filtering, grouping, sorting, count, sum, mean, minimum,
  maximum, cumulative sum, moving average and distance between matches.
  Require an order for running calculations and specify the window
  and units. Count rows separately from present values. Show missing
  groups explicitly. A missing measurement stays missing, even when
  the display would be simpler with a zero.
- Use a fixed vocabulary of operations. Validate field names, types,
  grouping and bounds before evaluation. Explain the offending element
  and available alternatives. Limit work and page large results, with
  totals calculated over the entire result. Keep source IDs available
  for each aggregate, with a way to retrieve them in pages.

Evaluate against a consistent project revision. Identify the revision
in results. The app may preview unsaved edits if it labels them. MCP
reads saved files. Refresh after an edit, a reorder or an external
change. Discard superseded work. Any cache is rebuildable.

## Using the query

**Story Tools › Explore Manuscript Datasets** saves the panes and opens
a table over saved files. Choose a section level or Codex type to expose
its custom columns. A new query or a project change cancels the previous
preview. A calculation over a list requires an explicit `expand` key.

**Columns** shows the effective selection as checkboxes. An empty list
in the saved query selects the first 64 available columns, or all grouping
keys for an aggregate. Turning one off keeps the remaining columns in
display order. Keep at least one available key checked and always show
the calculated value. A total without grouping has no keys to choose.

The MCP request uses the same keys as the example. `scope` accepts
`current-book`, `project` and `unplaced`. Supply `book` for a particular
manuscript, `level` for a section type or `entry_type` for a Codex type.
Use `order = "manuscript"` for source order, a column key for ascending
order or a minus sign before the key for descending order. Group order
follows the first source row in each group. `count()` counts rows,
`count(pov)` counts present values and `distance(words)` measures the
gap between matching scenes within a book. The `window` of a moving
average includes the current row and up to 999 previous rows.
Dates on scenes and sections use the project calendar. A condition can
take the text used in the inspector or the stored date object. Range
comparisons and sorting use the start of the date.

Results include a content revision and separate counts for matches,
output rows and each row's contributing records. Pass that revision
as `page.revision` on subsequent pages. `offset` and `limit` in `page`
select result rows. `source_offset` and `source_limit` page through the
links in each row. Both pages have a maximum of 200 items. Queries allow
up to 100,000 input rows including expansion, 32 conditions, eight
grouping keys and 64 selected columns.

## Check

Run the example on the original [Harbour](../sample-novel.md) sample.
Expect 610 words for *Port Calder* and 129 for *The Admiralty*. The
four matching scenes span a gap of 82 words. Move the flashback and
check the gap changes without changing the totals. Compare the app,
MCP and source rows. Try an unplaced scene, a shared finding, an empty
group, a missing field and a result spanning several pages.
