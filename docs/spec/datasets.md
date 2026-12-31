# Manuscript datasets and custom views

## Reading the project

### DATA-001

**Explore Manuscript Datasets** and the custom view editor
MUST save both panes before opening and stop on failure. Queries MUST
operate on saved project data without changing the draft, order or
planning filters. The desktop and [MCP](agents.md) MUST use the same
query semantics. Replacing a request or refreshing on disk changes MUST
discard superseded preview results.

### DATA-002

Discovery MUST expose dataset names, row meanings and
available book, level and entry type IDs. A dataset description MUST
identify inclusion rules, column keys, labels, types, list and optional
flags, applicable units, choices, filter operators and available measures.
The following table defines the unit of each row before expansion.

| Source | Row and inclusion |
|---|---|
| `scenes` | One readable document, including word count, effective author, POV, location, status and position |
| `sections` | One section, with descendant scenes included in counts and words |
| `codex` | One entry, restricted in a book to mentions or POV references |
| `mentions` | One linked occurrence, including scene, entry, passage and word offset |
| `events` | One event regardless of participant count, restricted in a book to depictions |
| `threads` | One thread in one scene, combining direct, inherited and depicted member events without duplication |
| `knowledge` | One change per knower and fact, in reading step order, unplaced steps last |
| `issues` | One issue regardless of status, with distinct scene and entry IDs, restricted in a book to issues with a passage there |
| `sessions` | One writing session, including duration in seconds and recorded additions and removals |
| `reviews` | Last valid review decision per scene that has one, including a reopen |

### DATA-003

Queries MUST default to `current-book`. In a series that
scope MUST resolve to a specific manuscript. A headless query MUST
supply the book ID. The explorer MUST initially use the active book,
falling back to `project` in a series with none active. A supplied
book with any other scope MUST fail.

### DATA-004

Project scope and the implicit single novel MUST include
all shared Codex entries, events, issues and sessions. Placed scene
sequences MUST exclude unplaced scenes even in project scope.
`unplaced` MUST select scenes outside the structure and leave book,
chapter, position and cumulative offsets absent. Sections MUST reject
that scope.

### DATA-005

For a specific book or unplaced scenes, inclusion of
Codex entries, events and issues MUST follow the selected scenes as
in DATA-002. Sessions MUST sum only the selected scenes' changes while
keeping whole-session duration, omitting older sessions with no
breakdown and warning about them. Knowledge MUST include all changes
for project scope, otherwise changes at selected scenes plus initial
states for current-book scope.

### DATA-006

A `level` selector MUST refer to a known section level and
apply only to Sections. An `entry_type` selector MUST apply only to
Codex and include subtypes. The selected schema exposes columns under
`custom.<key>`. Scenes and Sections MUST reject references to removed
custom manuscript fields.

### DATA-007

Positions and cumulative word offsets MUST start at zero
per manuscript and be computed before filtering. A scene's end equals
its start plus its words. Mention offsets MUST count words preceding
the occurrence in visible prose from the start of the book. Thread
gaps MUST exclude both bounding scenes and reset per book and thread.

## Query evaluation

### DATA-008

Requests MUST use known keys, column names and compatible
types. The evaluator MUST enforce at most 100,000 input or expanded
rows, 32 filters, 8 grouping keys and 64 selected columns. Duplicate
columns and duplicate grouping keys MUST fail. With no column selection,
an ordinary query MUST return up to the first 64 columns and warn about
truncation.

### DATA-009

A list MUST remain a single value unless named by
`expand`. Expansion MUST produce one row per item before filtering,
with no row for missing or empty lists. The expanded field becomes
scalar. For example, expanding an event with two participants gives
two rows that both link to the event.

### DATA-010

Rows MUST satisfy every filter. Missing and present test for
null and non-null respectively. Null MUST fail ordinary comparisons,
including inequality. Text containment MUST ignore case. List containment
MUST use exact membership. Scalar equality on `entry_type` MUST include
descendants. Ordered comparisons MUST require numeric columns.

### DATA-011

Omitted order or `manuscript` MUST preserve source order.
Ordering by a scalar key MUST be stable and put missing values last
even with a leading `-` for descending. Groups MUST appear in order of
first occurrence, retaining missing keys as groups.

### DATA-012

Grouping MUST require an aggregate. Only grouping keys
and the computed `value` MAY appear in aggregate output. `count()`
counts rows. `count(field)` counts non-null values, including false
and zero. Sum, mean, min and max MUST ignore missing measurements and
return null if none remain. An ungrouped aggregate over no matches
MUST produce one result. Nonfinite results MUST fail.

### DATA-013

Running measures MUST require an explicit order and keep
one result per matched row. `cumulative_sum` MUST include the current
row. `moving_average` MUST use a trailing window of 1 to 1,000 rows,
averaging available numbers. Both MUST give null on a missing current
measurement. Only moving averages accept a window.

### DATA-014

`distance(words)` and `distance(scenes)` MUST require
placed scenes in manuscript order. The first match in each book MUST
have no distance. Each subsequent match MUST report the gap from the
preceding match, excluding both endpoints and retaining intervening
filtered-out material.

### DATA-015

A result MUST identify revision, source, scope, book,
columns, matched row count, total output rows and warnings. Each row
MUST retain the full count of contributors and support paging their
source links independently of rows. Both page limits MUST be 1 to 200.
Paging MUST preserve totals and running calculations. A supplied
revision that no longer matches MUST fail and require a fresh query.

### DATA-016

Following a link MUST open the corresponding source,
including **Issues** for an issue and **Progress** for a session.
Passage links MUST verify current saved and editor prose before using
the recorded UTF-8 byte range. A stale passage MUST prompt refresh.

## Saved questions and graphics

### DATA-017

**New View** MUST start from scene data. **Custom Views**
MUST list saved definitions or start the first one when empty. Controls
and TOML editing MUST modify the same preview. Closing an unsaved
preview MUST leave saved definitions alone. Duplicate MUST allocate a
separate ID. Zoom, source and selected link belong to device state.

Selecting the current dataset again in the explorer or a custom view
MUST leave the query, chart, preview page and selection unchanged.
The section level or Codex entry type is part of the dataset choice.

### DATA-018

A definition MUST be declarative version 1 TOML at
`views/<id>.toml`, at most 256 KiB, with a matching slug ID and nonblank
name. Save MUST parse and preview the definition before writing. Save
and delete MUST check the original file for concurrent changes. An
invalid file MUST NOT block opening the project or other views.
Readable invalid definitions MUST remain available for repair,
including obsolete `findings` sources and Reviews queries using `pass`.

### DATA-019

A view MUST either use one dataset query with an optional
chart or define named dataset queries and ordered layers. Named queries
MUST share one snapshot, scope and book and MUST NOT refer to other
queries. A current-book view MAY follow the active manuscript or pin
a book by ID. ID changes MUST retarget pins, supported typed filter
references and manuscript-scale scene constants, preserving free text.

### DATA-020

Standard charts MUST accept compatible scalar columns,
retain a table of supporting rows and support the following mappings.

| Chart | Mapping |
|---|---|
| Table | Query rows |
| Bar | Category and numeric height |
| Line, scatter | Number or date horizontally, number vertically |
| Distribution | One grouping key and count by default |
| Heatmap, matrix | Pair of scalar keys and count by default |
| Timeline, swimlane | Number or date horizontally and a lane |
| Network | Two text or reference endpoints |

For example, this view totals words by chapter using built-in columns.

```toml
version = 1
id = "chapter-length"
name = "Chapter length"
source = "scenes"
group_by = ["chapter"]
measure = "sum(words)"

[chart]
type = "bar"
x = "chapter"
y = "value"
```

### DATA-021

Exposing a chart as layers MUST preserve its results.
Each layer MUST name a source and mark, with horizontal and vertical
positions. Marks are point, line, rectangle, text, arrow, path, bar and
network. Arrows MUST supply a second horizontal or vertical position.
Text MUST supply a label. Bar height MUST use a numeric scale.

### DATA-022

Bindings MUST specify exactly one scalar constant or
scalar column. Only positions take named scales. A scale MUST use one
axis orientation. The `numeric`, `categorical`, `calendar`,
`manuscript-words` and `manuscript-scenes` scales MUST check compatible
inputs. Manuscript scales
MUST resolve scene references to word starts or ordinal positions.
Bounds MUST be finite and increasing. Rendered sizes supplied by a size
binding MUST fall between 0.5 and 80 inclusive.

### DATA-023

Preview MUST enforce at most 16 sources, 16 layers,
32 scales, 5,000 result rows across sources and 4,000 candidate marks
across visible layers. Hidden layers MUST still validate. Preview MUST
reject incomplete contributor lists. Missing positions and unresolved
endpoints MUST leave gaps in connected marks. Empty sources, clipped
marks and omitted labels MUST produce warnings.

### DATA-024

Selecting a mark MUST identify its source and row. A
keyboard picker MUST reach crowded marks. Aggregates MUST expose
contributors in reading order and support highlighting their scenes
in the outline. Back MUST allow resuming a custom view after following
a source. Rendered labels MUST escape markup.

### DATA-025

An agent view suggestion MUST include a changed definition
and a nonblank reason. Preview MUST NOT install it. Acceptance MUST
recheck the pending suggestion, base, ID and preview with current
saved data. A failed batch MUST report any suggestions already saved.

## Observations

The [manual examples](../../crates/longhand/manual/story.md#custom-views)
and [earlier design](../design/improvements/custom-views.md) still rely
on removed scene fields such as `custom.tension`. The [current tests](../../crates/longhand-core/src/views/tests.rs)
expect those examples to fail. The [evaluator](../../crates/longhand-core/src/dataset/evaluate.rs)
has no active planning field lookup for calendar-aware date filtering.

## Evidence

| IDs | Implementation and named tests |
|---|---|
| 001–007 | [Rows](../../crates/longhand-core/src/dataset/rows.rs), [story](../../crates/longhand-core/src/dataset/story.rs), [tests](../../crates/longhand-core/src/dataset/tests.rs) `unplaced_has_no_coordinates_and_a_series_needs_an_explicit_book` and `issues_include_each_entry_and_scene_once` |
| 008–016 | [Query](../../crates/longhand-core/src/dataset.rs), [tests](../../crates/longhand-core/src/dataset/tests.rs) `pages_and_running_measures_cover_the_full_input`, [MCP tests](../../crates/longhand-mcp/src/tests/datasets.rs) `dataset_tools_are_read_only_and_include_revision_and_evidence` |
| 017–020 | [Files](../../crates/longhand-core/src/views/files.rs), [charts](../../crates/longhand-core/src/views/chart.rs), [tests](../../crates/longhand-core/src/views/tests.rs) `obsolete_review_views_keep_their_original_text_and_name` and `relative_scope_pins_and_typed_references_follow_id_changes` |
| 021–025 | [Layout](../../crates/longhand-core/src/views/layout.rs), [validation tests](../../crates/longhand-core/src/views/tests.rs) `reject_declarative_errors_and_limit_work_before_painting`, [desktop tests](../../crates/longhand/src/workspace/datasets/tests.rs) `chart_preview_table_drill_down_and_back`, [acceptance](../../crates/longhand-core/src/project/planning.rs), [MCP tests](../../crates/longhand-mcp/src/tests/views.rs) `headless_layered_preview_of_existing_data_needs_no_proposals` |
