# Binder hierarchy in Corkboard and Outline

**Status — Implemented.** Follow AGENTS.md, the [style guide](../ui/style-guide.md),
[UI audit](../ui/style-audit.md) and [shared vocabulary](../ui/README.md#one-word-per-thing).
This replaces the overview choices retained by the
[previous Corkboard work](corkboard-folders.md). See the
[current views](../ui/views/manuscript.md) for interactions to preserve.

## One manuscript tree

The [Binder](../sections/manuscript-levels.md) owns the ordered tree.
Corkboard shows one folder’s immediate children. Outline shows those same
children and any branches the writer expands. [Collation](../sections/collation.md)
decides how the manuscript becomes a book.

A **folder** contains items. A **document** is a file containing prose.
Either can have any hint, including Scene, or no hint. Use **New document**
and **New folder**. Reserve **Scene** for the hint where discussing structure.
Changing a hint, adding a synopsis or excluding an item must never change
its structural position or visibility in an unfiltered view.

Scope means the manuscript root or one specific folder. Siblings share
a parent. Two items at the same depth under different parents are never
siblings. Use Binder order and identities, independent of disk paths,
titles, hints and inferred book roles. No project format change. Leave
Continuous draft, export, Binder structure and saved Story views intact.

## What the writer sees

### Corkboard

- Make today’s **Contents** behavior the only structural board. Remove
  the entire level selector, including **Contents**, **Folders**, **Scenes**
  and generated level names. Remove the equivalent choices in **Display**,
  the `V` menu, narrow panes, commands and shortcuts. Keep breadcrumbs
  and navigation separate from display settings.
- Give every child one card in Binder order, mixing folders and documents.
  Include empty folders, untitled documents and excluded items. No section
  headings, fold controls or descendant previews between cards.
- Distinguish kinds by icon. Show each item’s own title and editable
  synopsis. Preserve document opening previews, compact cards, sizing,
  color, details, thread legend and exclusion cues. Folders show direct
  child count and aggregate draft words, respecting inherited exclusions.
  Keep **Titles only** and **Synopses** across both kinds.
- Click to select. Double-click or press Enter to open a folder’s board
  or a document’s prose. Keep inline editing gestures on editable fields.
  Up, Backspace and breadcrumbs return to an ancestor and select the
  child on the path just left. Keep navigation and **+** available in
  empty folders. Creating an item selects it in its parent.

### Outline

- Start a new scope with immediate children only. Use an indented tree
  in both the reading layout and configurable table. Pin **Title** in
  place of **Scene**. Keep existing column preferences and editing.
  Show blanks for inapplicable fields. Never make folder metadata depend
  on a Scene hint.
- A disclosure arrow expands or collapses a nonempty folder in place.
  Expanding reveals children directly below it in Binder order. Retain
  nested expansion when folding an ancestor. **Collapse all** returns to
  the Corkboard item sequence. **Expand all** reveals the full subtree.
  Provide keyboard equivalents without taking arrow keys from cell editing.
  Move selection to the collapsing ancestor if it hides the active row.
- Opening a folder as the new scope is a separate action from expanding
  it. Keep drill-down, breadcrumbs and parent navigation. Preserve
  double-click to edit table cells. Remember expansion by folder ID per
  scope during the session. Discard missing IDs on refresh.
- Preserve sorting as a temporary display order within each sibling list.
  Keep descendants attached to their parent. Disable manual reordering
  while sorted and offer a return to manuscript order.

### Switching and moving

Share scope and selection across views. Switching from a nested Outline
row to Corkboard shows the direct child containing that row. Switching
back restores the row if the writer has not selected something else.
When entering from prose, reveal the document in its parent if needed.
Keep the inspector and Binder synchronized. Finish pending edits before
navigation. Preserve independent pane navigation.

Drag before or after a sibling or press `Alt+Up` / `Alt+Down` in either
view. Move a folder with its subtree intact. Never cross a parent boundary
by stepping past the first or last sibling. In Outline, dropping after
an expanded folder places the item after its entire subtree. Show the
insertion line there. Keep cross-parent moves available through the Binder
and **Move to…**. Preserve document multi-selection, continuity previews,
cancellation, selection after moves and one Undo per committed move.

## Filters and other arrangements

- Keep **Filter** shared. Add a **Hint** filter using explicitly assigned
  hints in scope, including **Scene**. Match any checked value. Offer **No hint**
  in mixed scopes. Disable Hint and POV independently when unused. Search the
  current scope recursively. A matching folder counts once and does
  not cause its children to match. Test each item against all active
  criteria. A document-only criterion such as POV requires applicable
  data. **Missing synopsis** checks the item’s own synopsis.
- Clearly distinguish filtered results with active criteria, match count
  and **Clear**. Corkboard shows matching cards in Binder traversal order.
  Outline reveals matching rows with their ancestor paths for context.
  Exclude context rows from counts. Preserve existing gap information
  for document results where meaningful. Keep a result being edited
  visible until editing finishes.
- Clear restores the previous scope and expansion. Reveal the visible
  ancestor of a hidden selection. **Show in folder** takes a result to
  its actual parent in unfiltered Binder order, selecting it. Reflect
  any filter clearing in both views.
- Keep explicit Status, POV and Thread groupings and Columns. Preserve
  lane edits for applicable documents. Keep matching folders visible
  in a separate non-editable group when the grouping field cannot apply.
  Lane drops only change metadata. Returning to Structure and Rows
  restores the structural board or active search results.
- In filtered manuscript order allow moves only between actual siblings.
  Resolve insertion against the complete sibling list, including hidden
  items. Preserve hidden items’ relative order. Reject mixed-parent
  batches. Keep unplaced documents accessible through a separate
  **Show or hide unplaced documents** palette action at root when present, outside the ordered tree.
  Do not invent a Binder parent or allow sibling moves for them.

## Implementation notes

Paths below are relative to `crates/longhand/src/`. Start with failing
model tests, then cover each interaction in the workspace tests.

1. In `manuscript/model.rs` and `manuscript/model/`, reuse the existing
   mixed direct-child projection. Derive Outline rows from the same ordered
   traversal and expanded IDs. Carry stable section ID, actual parent,
   depth, kind and hint. A document’s section ID can differ from its
   prose ID. Keep the full model for totals, filters and move validation.
2. Simplify `manuscript/overview.rs`, `overview/text.rs`, `corkboard.rs`
   and `corkboard/{scope,options,render}.rs` under `manuscript/`.
   Remove BoardChoice and automatic level inference from both views.
   Replace per-level text selection with view display preferences.
   Ignore legacy `levels` and `card_level` on load. Retain compatible
   text, layout and column settings. Stop writing obsolete keys.
3. Update `manuscript/outline.rs` and its state, layout, rendering and
   editing modules. Separate expansion from scope changes. Trace follow,
   reveal and resume through `manuscript.rs` and `workspace/manuscript_doc.rs`.
4. Extend `manuscript/model/filtering.rs` and shared controls to operate
   on both kinds. Remove the filter-driven switch to scene rows in
   `corkboard/scope.rs`. Audit menus, keymaps, palette and accessibility
   labels for obsolete structural commands.
5. Share sibling validation and move handling with the existing board
   in `workspace/structure.rs`, `workspace/story.rs` and
   `workspace/move_preview.rs`. Revalidate IDs and parents at commit.
   Never derive persisted positions from visible row indices.

## Acceptance fixture and checks

Reuse the mixed fixture in `manuscript/model/tests.rs`. Uppercase items
are folders. Give B and q the Scene hint, p the Chapter hint, and leave
A unhinted. Exclude B. Give q distinct section and prose IDs.

```text
root   p  A(a B(b c) d)  q  C(e f)  E()  r
```

| Independent check | Expected result |
|---|---|
| Root board and collapsed Outline | p A q C E r |
| Open A on board | a B d |
| Expand A then B in root Outline | p A a B b c d q C E r, indented by parent |
| Select c and switch to root board, then back | A on board, c in Outline |
| Filter root by Scene | B and q, with A as context only in Outline |
| Clear after filtering | Original scope and expansion, no lost items |
| Move d before B | A(a d B(b c)), one Undo restores A |
| Drop q after expanded A | No change, no undo entry |
| Drag b beside d or step b up | No change to either parent |
| Open E, create a document, go up | New child inside E, E selected at root |
| Add synopsis, change hint, reopen with legacy state | Same structural order and no level selector |

Add GPUI pointer and keyboard tests in `workspace/tests/manuscript/`.
Cover the fixture, mixed filtered moves, stale drops, sorting, lane edits,
empty results, unplaced access, two panes, inherited exclusions, undo and
reopening. Replace obsolete overview assertions with behavioral checks.
Verify the persisted tree and unchanged prose after moves.

On a temporary [Harbour](../sample-novel.md) copy, swap the chapters
in Part One, open a chapter, reorder its documents, then undo both moves.
Compare all three views. Check narrow panes, keyboard focus and screenshots
of both views. Update the [view design](../ui/views/manuscript.md) and
`crates/longhand/manual/` pages for planning, getting started and keyboard
commands. Remove the transition notice when implementation is complete.

Run from the repository root and report results, changed files, screenshot
paths and any unverified interactions.

```sh
cargo nextest run --profile agent -p longhand -E 'test(workspace::tests::manuscript)'
cargo xtask lint
cargo lint-rs
cargo nextest run --profile agent
```
