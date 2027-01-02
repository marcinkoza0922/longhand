# Planning the manuscript

The scope is the manuscript root or a folder. A pane has its own scope,
selection and expansion state. The open project owns one set of planning
filters. The underlying order is the [project tree](project.md).

## Scope and selection

### PLAN-001

The manuscript pane header MUST offer Corkboard, Outline,
Threads and Draft, allowing a menu when space is short. On a single
document, selecting Draft there MUST keep that document open. Choosing
any of the other three MUST use the document's immediate parent, or the
root for a top-level document.

### PLAN-002

A folder's Draft MUST allow editing consecutive documents in
place. In the active pane's combined Draft, including at the root, the
binder MUST mark the visible row for the document one third of the way down
the viewport. A heading introduces the next document. Scrolling and
resizing MUST update the mark without changing binder selection, expansion
or focus. The mark MUST crossfade between documents in the same Draft
and update immediately with reduced motion. Changing views within a folder
MUST preserve scope. The explicit
**Manuscript Corkboard** and **Manuscript Outline** commands MUST go to
the root and clear shared filters. They MUST expose the whole plan as
structural columns or an expanded table, respectively.

### PLAN-003

On first entry, an unfiltered folder in the ordinary card or
outline layout MUST show its immediate children in binder order. Entering
a folder and stepping back up MUST select that folder in its parent.
In a folder, the Outline and Corkboard parent button MUST show an up
arrow followed by the parent's name.
Expansion in Outline MUST be independent per scope and pane. Folding a
branch that contains the selected row MUST select the folded ancestor.

### PLAN-004

When a nested Outline row has only its ancestor visible on
Corkboard, switching MUST select that ancestor. Returning MUST recover the
nested selection unless the writer chose a different card. **Show in folder**
MUST clear filters and [reveal](arrival.md#ui-023) the actual item in its parent.

### PLAN-005

Switching among Corkboard, Outline, Threads and Draft MUST preserve
the writer's choice to show or hide the inspector. These views MUST
share the same visibility preference as a single document.
Selection in a planning view MUST update the inspector's subject without
opening the selected document for editing.
On switching from a planning view to Draft, the inspector MUST show
the selected scene's fields immediately. If the selection is a folder,
thread or event, or there is no selection, use the scene at the top of
the Draft page when available. The page MUST remain ready for keyboard
scrolling.

Evidence for PLAN-001 through PLAN-005 includes [view switching](../../crates/longhand/src/workspace/manuscript_doc.rs),
[draft_keeps_the_current_document](../../crates/longhand/src/workspace/tests/panes/navigation_tests.rs),
[draft_marks_the_document_at_the_reading_position](../../crates/longhand/src/workspace/tests/leaf_and_combined.rs),
[whole-manuscript tests](../../crates/longhand/src/workspace/tests/manuscript/outlining.rs),
[outline_expansion_and_nested_selection_follow_the_writer](../../crates/longhand/src/workspace/tests/manuscript/hierarchy.rs),
[manuscript_views_keep_the_writers_inspector_choice](../../crates/longhand/src/workspace/tests/manuscript/overview.rs),
[returning_to_draft_shows_scene_fields_before_a_click](../../crates/longhand/src/workspace/tests/manuscript/overview.rs)
and [entering_threads_keeps_inspector_visibility](../../crates/longhand/src/workspace/tests/manuscript/threads.rs).

## Shared filters

### PLAN-006

Corkboard, Outline and the Scenes mode of Threads MUST share
changes to filters across panes. Reopening the project MUST start with empty
filters and retain saved display choices. Filtering MUST NOT change the
binder tree, Draft contents, manuscript order or export selection.

### PLAN-007

A match MUST satisfy every active row of the following table.
An empty selection places no constraint on that dimension.

| Control | Document | Folder |
|---|---|---|
| Hint | Any selected hint, including No hint for an unset value | Same rule on the folder itself |
| POV | Selected character ID | Never |
| Thread | Selected ID on the document, enclosing section or a depicted event | Never |
| Status | Selected document status | Never |
| Missing synopsis | Own synopsis empty after trimming whitespace | Same rule on the folder itself |

### PLAN-008

Filter choices MUST reflect the scope before applying the other
filters. Hint MUST list the values in use, stay open for multiple choices
and offer a way to clear them. Hint and POV MUST be disabled when unused in
scope. Choice counts MUST predict the result of applying that choice.
Removing one filter MUST preserve the others.

### PLAN-009

Active filters MUST search descendants. Outline MUST retain
ancestors needed for context and count each matching item once. A folder's
word count MUST include its full subtree. An item being edited for a
missing synopsis MUST remain accessible through autosave until the edit
finishes. Clearing filters MUST recover the previous expansion.

### PLAN-010

In manuscript order, gaps between matching placed documents
MUST count the intervening documents and their words. Unplaced documents
MUST have no gap distances. Sorted Outline MUST suppress gaps. In Threads,
filtering MUST preserve scene positions so the horizontal distances remain
meaningful.

For example, suppose a folder and its first and last documents all have
the Chapter hint. The two documents have Mara as POV. A third document
between them has another POV and 70 words. Selecting Chapter and Mara
yields two matches, one contextual folder in Outline and a gap of one
document and 70 words.

Evidence for PLAN-006 through PLAN-010 includes the [matching algorithm](../../crates/longhand/src/manuscript/model/filtering.rs),
[filter controls](../../crates/longhand/src/manuscript/controls.rs),
[hint_filters_match_items_and_keep_only_context_in_outline](../../crates/longhand/src/workspace/tests/manuscript/planning.rs)
and [filters_leave_the_full_space_and_can_be_cleared_in_threads](../../crates/longhand/src/workspace/tests/manuscript/threads.rs).

## Display and editing

### PLAN-011

Corkboard MUST support structural order and grouping by status,
POV or thread. In structural columns a folder card MUST remain navigable and
movable with its subtree. Row height MUST accommodate the tallest displayed
card. Hover MUST preserve the size and legibility of its text. The Display
menu MUST distinguish exclusive choices such as card size from independent
toggles such as metadata.
The default Corkboard shortcut `D` MUST open this Display menu.
Display MUST omit the retired custom manuscript field picker.

### PLAN-012

Outline MUST support a synopsis layout, titles only and a
table. Table sort MUST keep descendants with their parents, place blank
values last in either direction and leave the underlying manuscript
untouched. Hiding the sort column MUST restore manuscript order. Resizing
a column, including in the compact table, MUST NOT sort it. On selected
and hovered rows, the table MUST keep the row background visible behind
inline actions. Hovering directly over the delete button MUST highlight
the button with the danger color.

### PLAN-013

A text cell in Outline MUST keep a local draft until completion.
A valid Enter, Tab, explicit Save or loss of focus MUST accept the edit.
Escape MUST cancel. Invalid Enter MUST retain the draft for correction.
Invalid focus loss MUST keep the previous value. For a goal of 1,200, typing
`20x` then leaving the cell MUST NOT commit the intermediate value 20.

### PLAN-014

Reordering by drop MUST use an actual sibling's position in
the full tree, including hidden items. Dropping after a folder MUST follow
its entire subtree. A gap, stale target, crossed parent boundary or sorted
outline MUST NOT allow a sibling reorder. A metadata lane drop instead
changes the corresponding assignment. Moving several selected documents
MUST preserve their relative binder order.

During a valid drag insertion, nearby rows or cards SHOULD ease apart at
the insertion line, with the drop target and line at their original
positions. The line MUST remain visible without displacement when reduced
motion is on. Leaving the insertion target, cancelling or releasing MUST
clear the preview.

### PLAN-015

A proposed move that changes tracked continuity answers MUST
show the affected answers before modifying the tree. Cancel MUST leave
order and the undo stack unchanged. Confirmation MUST revalidate the
preview. One successful move MUST be undoable as one binder action.

### PLAN-016

A committed change to Status, POV, Threads, Location, Time or Goal SHOULD
briefly tint the corresponding visible field in a connected view. The cue
MUST identify the document and field. It MUST preserve active editors,
selection and scroll position. Draft keystrokes, unchanged values and
automatic refresh MUST NOT start a cue. Reduced motion holds the tint
still until it clears.

[Metadata tests](../../crates/longhand/src/workspace/tests/manuscript/metadata.rs)
exercise the Outline, Corkboard and inspector connections.

Evidence for PLAN-011 through PLAN-015 includes [hover_keeps_card_paint_at_native_size](../../crates/longhand/src/workspace/tests/manuscript/corkboard.rs),
[table_actions_share_the_selected_and_hovered_row_backgrounds](../../crates/longhand/src/workspace/tests/manuscript/outlining.rs),
[sorting and columns](../../crates/longhand/src/manuscript/outline/columns.rs),
[edits_the_outlines_cells](../../crates/longhand/src/workspace/tests/manuscript.rs),
[reorder tests](../../crates/longhand/src/workspace/tests/manuscript/reorder.rs),
[insertion motion tests](../../crates/longhand/src/workspace/tests/manuscript/reorder/motion.rs)
and [preview_cancels_then_confirms_one_undoable_move](../../crates/longhand/src/workspace/tests/manuscript/continuity.rs).

## Design history

Changes `a63d1a64`, `8ad5194e`, `b2c0d116`, `0dbcbc8c` and `cbe82aef`
refined the [planning design](../design/ui/views/manuscript.md). The
[older field filters](../design/improvements/planning-fields.md) predate
removal of custom manuscript fields. PLAN-007 uses the active filter model.
