# Story time, knowledge and continuity

An event can occur years before the first document that depicts it.
The Timeline, Knowledge Matrix and continuity checks therefore use two
orders. A change in reading order can change the reader's knowledge
while the viewpoint character's knowledge stays the same.

## Resolving times

### STORY-001

Calendars MUST map synchronized dates to a common line of
seconds. The default calendar supplies the origin at the start of year 1.
The fallback for a missing default MUST be Gregorian. A custom epoch MAY
link calendars through intermediate calendars. Cyclic or invalid mappings
MUST produce a problem. An explicit unknown calendar MUST fail resolution.

### STORY-002

A time MUST use exactly one form from the table. Preserve its
specified precision, calendar and optional display label. Resolved spans
use a start and an exclusive end. An instant has equal endpoints.

| Form | Resolved span |
|---|---|
| `at` | The calendar year, month, day, minute or second specified |
| `from` and `to` | Start of the first unit through the end of the last |
| `after` or `before` | Both endpoints of one referenced scene or event shifted forward or back by the offset, default zero |

### STORY-003

Resolve dependencies transitively. Missing references,
references without a time, impossible dates, reversed ranges whose end
precedes the start and cycles MUST remain unresolved with an explanation.
Every participant in a cycle MUST be identified as unresolved.

### STORY-004

An event MUST use its own time. A document with an explicit
time MUST use that specification even if it fails to resolve. In its
absence, use the smallest span covering all dated events that name the
document in `depicted_in`. With no such event, leave the document undated.

Evidence for STORY-001 through STORY-004 includes [calendar tests](../../crates/longhand-core/src/story/calendar/tests.rs),
[time resolution](../../crates/longhand-core/src/story/time.rs),
[relative_times_shift_the_referenced_span](../../crates/longhand-core/src/story/time/tests.rs)
and [a_cycle_through_a_depicted_event](../../crates/longhand-core/src/story/timeline/tests.rs).

## Calendar editor

### STORY-018

The visual editor MUST keep field values and focus visible as the pane
narrows. The converter and preview MUST move below the form when there is
too little room beside it. Resizing MUST preserve edits, focus and mode.
See the [resize test](../../crates/longhand/src/story/calendar_editor/tests.rs).

## Timeline and threads

### STORY-005

Reading order MUST use existing, included documents in
manuscript order. An event's reading position MUST be its earliest depicting
document in that order. List events at a position after the document,
in story order. The Timeline's Reading view MUST show the remaining items
separately under **Not in reading order**.

### STORY-006

Story order MUST include dated events and documents even if
absent from reading order. Sort by start, end, reading position (missing
last), document before event, title, then identity. The desktop Story
view MUST separate undated and unresolved items after the dated items.
**Both** MUST compare the same eligible documents across the two orders.
Changing lanes or order MUST retain selection where available. A moved item
retained across an order change gets an [arrival cue](arrival.md#ui-023).

### STORY-007

An event MUST count toward a thread only when the thread lists the
event and the event names the thread. Keep the thread’s listed order and
eliminate duplicates. Planning, filters and Story views MUST agree. A
one-sided reference MUST remain editable without supplying membership.
The project's effective document membership MUST distinguish direct,
inherited and event-derived threads, preferring earlier sources in that
order for duplicate IDs.

### STORY-008

Threads MUST support Scenes and Events modes. Scenes MUST
represent manuscript sequence, with equal or word-based spacing.
[Planning filters](planning.md#shared-filters) apply in Scenes.

In the active graph, commands such as Rename and Delete MUST act on
the selected scene, event or thread when applicable. The folder that
scopes the graph MUST NOT be a fallback. Explicit binder actions follow
[UI-005 and UI-006](workspace.md#ui-005).

The Threads toolbar MUST wrap in narrow panes and place Display after
the filters in Scenes. Display MUST offer independent radio groups for
scene detail (Overview, Compact, Cards) and spacing (Equal, By words).
In Events, Display MUST offer By order and To scale. The toolbar MUST
show zoom buttons only in To scale. Switching modes MUST retain each
mode's display choices.

In a short pane, Threads SHOULD reduce the space used for details and
the miniature graph to keep the selected node in view. Details MUST
remain accessible. See the [graph tests](../../crates/longhand/src/story/thread_graph/tests/scenes.rs).

Adding a scene to a lane MUST leave manuscript order unchanged. Removing a direct
assignment MUST leave other sources of membership intact. Reordering or
pinning lanes MUST NOT reorder the draft.

Evidence for STORY-005 through STORY-008 includes [project membership](../../crates/longhand-core/src/project/story/timeline.rs),
[timeline ordering](../../crates/longhand-core/src/story/timeline.rs),
[reading_order_follows_the_manuscript_then_lists_the_rest](../../crates/longhand/src/story/timeline_view/tests/model.rs)
and the [Threads display and membership tests](../../crates/longhand/src/workspace/tests/manuscript/threads.rs).

## What each person knows

### STORY-009

For each fact, track each subject's changes independently,
including the special subject `@reader`. The Knowledge Matrix MUST offer
reading and story order. Use the first step for initial knowledge in both.
Place every other change according to its anchor.

| Anchor | Reading order | Story order |
|---|---|---|
| Document | Its reading step | Its dated timeline step |
| Event | Earliest depicting document | The dated event itself |
| Calendar date | Unplaced | Date step before events and documents starting at that tick |

### STORY-010

At step `k`, use the change with greatest placed step at or
before `k`, breaking ties in favor of the later change in the file. The
matrix MUST show Unaware before any effective change and flag unplaced
changes without applying them. Switching order MUST retain the selected
document if present in both.
The inspector for the selected fact MUST follow the same step and
order as the grid and history, including when only the scrubber moves.

In a short pane the matrix MUST reserve room for its column headings
and a complete selected row. **Show legend** and **Show history** MUST
switch the information below the grid without moving the selection.
See the [matrix tests](../../crates/longhand/src/story/knowledge_view/tests/keys.rs).

### STORY-011

Continuity in a document MUST use reading order for the
reader, story order for a dated POV and reading order for an undated POV.
Report conflicting states when changes at the effective step disagree.
Report Unknown for absent history or when there is no effective change and
some changes cannot be placed. Otherwise use the matrix state.

For example, a reader learns a secret in document B. A later flashback C
takes place before the discovery. The reader knows the secret at C. A POV
character who learned it at the dated event in B can still be unaware at C.
Moving C before B changes the reader's answer at C.

### STORY-012

A [move preview](planning.md#display-and-editing) MUST
compare before and after by document, fact and subject. Include the reader
and the document's POV where tracked. Recompute story order as well as
reading order because reading position breaks date ties. Include affected
documents crossed by the move even if hidden by planning filters.

### STORY-013

A fact linked to a Codex field MUST identify the entry,
field key and, for a timed value, change anchor. A custom statement MAY
override generated wording. Structured facts MUST distinguish subject,
predicate, object and optional validity span from who knows the fact.
Changing the viewpoint MUST preserve the underlying relationship.

Selecting an existing fact in the Knowledge Matrix MUST only [reveal it](arrival.md#ui-023).
The picker MUST distinguish entries that would create a linked fact,
show the proposed statement and require confirmation before writing.
Cancel MUST leave saved facts unchanged. Confirmation MUST reuse a fact
already linked to the same field and anchor and MUST NOT save a changed
statement without a fresh decision. Adding a character is a separate action.

### STORY-014

A derived record MUST be stale when a tracked document is
missing or its saved prose hash differs. The `source_hashes` value is
`b3:` followed by the first 16 hexadecimal digits of BLAKE3 over the prose
bytes. Confirming an old comparison MUST NOT certify unseen text or
newly attached sources. [Agent permissions](agents.md#write-authority)
apply independently.

Evidence for STORY-009 through STORY-014 includes [step calculation](../../crates/longhand-core/src/story/knowledge.rs),
[unaware_before_the_first_change_and_later_in_the_file_wins_a_tie](../../crates/longhand-core/src/story/knowledge/tests.rs),
[unplaced_changes_are_marked](../../crates/longhand/src/story/knowledge_view/tests/cells.rs),
[matrix inspector tests](../../crates/longhand/src/workspace/tests/story_rows.rs),
[fact creation tests](../../crates/longhand/src/workspace/tests/empty_places.rs),
[continuity](../../crates/longhand-core/src/story/continuity.rs),
[a_flashback_and_its_reader_follow_different_orders](../../crates/longhand-core/src/project/story/tests/continuity.rs),
[field facts](../../crates/longhand-core/src/story/field_facts.rs),
[structured fact tests](../../crates/longhand-core/src/project/story/tests/structured_facts.rs),
[staleness](../../crates/longhand-core/src/story/stale.rs)
and [track_review_and_confirm_only_the_text_seen](../../crates/longhand/src/workspace/tests/manuscript/continuity.rs).

**Observation.** [Move previews](../../crates/longhand-core/src/story/continuity.rs)
use [included documents](../../crates/longhand-core/src/project/story/timeline.rs)
for the current reading order and all readable, placed documents for the
proposed order. The effect of an excluded document on the comparison in
[STORY-012](#story-012) remains unverified.

## Measurements and travel

### STORY-015

Quantities MUST retain their value and unit. Conversions MUST
use compatible dimensions, follow project-defined chains and report cycles.
A compound speed using days MUST use the applicable day length.

### STORY-016

Estimates MUST distinguish a direct route, a path via other
locations, a raw distance, inherited geography, the same location and unknown
distance. Use routes and modes valid at the requested story point, including
eligible vehicles. A lower bound MUST be distinguished from a typical duration.

### STORY-017

A travel audit MUST compare consecutive dated appearances in
different locations for each character, using event participants and document
POVs. For earlier span A and later span B, let `lo = max(0, B.start − A.end)`
and `hi = max(0, B.end − A.start)`. Use the fastest available travel floor
`t` at departure subject to any mode filter. All times are seconds.

| First applicable condition | Audit result |
|---|---|
| No floor | Count as unmapped, omit verdict |
| `t > hi + 1` | Impossible |
| `t > lo + 1` | Tight |
| Otherwise | Plausible, omit when showing only flagged results |

Evidence for STORY-015 through STORY-017 includes the [solver](../../crates/longhand-core/src/world/solver.rs),
[audit](../../crates/longhand-core/src/world/audit.rs)
and [raw_vs_route_distances_time_spans_and_hierarchy_inheritance](../../crates/longhand-core/src/world/tests.rs).
