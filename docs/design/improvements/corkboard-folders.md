# Rearranging folders on the corkboard — implementation spec

**Status** — All five steps implemented and verified, including the
pointer and keyboard round trips on temporary Harbour copies.

Implement all five steps in Longhand. Follow `AGENTS.md`, the
[design index](../README.md), [style guide](../ui/style-guide.md) and
[audit](../ui/style-audit.md). Preserve project formats, binder behavior,
Outline defaults, Continuous draft and collation.

## Required behavior

- Existing folder cards support dragging. Folded headings don't. Replace
  the synopsis-based default with **Contents** in **Structure › Rows**.
  At root or inside any folder show one card per direct
  [binder child](../sections/manuscript-levels.md#folders-and-documents)
  in order, regardless of hints, synopsis or child count.
- Show the folder icon, title, own editable synopsis (**Add a synopsis…**
  when blank), child count, draft words and open arrow. Preserve document
  cards, opening previews, inline editing and exclusion cues.
- Click or arrow keys select and sync the binder and inspector. Double-click
  or `Enter` opens a folder's contents or a document's prose. Parent button,
  breadcrumb or `Backspace` goes up and focuses the folder on that path.
  Keep **+** for **New document** and **New folder** even when empty.
  Creating inside a card opens that folder and selects the child.
- Reorder direct siblings only, by dragging or `Alt+Up/Down`. Left/right
  card halves show before/after insertion lines. Move folders intact.
  Selecting one clears document multi-selection. Reparent via the
  [binder](../ui/binder.md#dragging) or **Move to…**.
- Preserve explicit overviews, saved display preferences, shared filters,
  gaps and lane edits. Keep **Unplaced** in root **Scenes**.
  Open a deeper item's parent to reorder it.

## A sample with chapters to move

Expand [Harbour](../sample-novel.md) from five scenes to eight.

**Part One · The Harbour** — Mara comes to Port Calder looking for the
harbourmaster. By the time she leaves for the capital, the Tide Guild
has paid her fare.

| Chapter | Scenes | Chapter synopsis |
|---|---|---|
| Port Calder | Arrival · The Lantern | The harbourmaster has been expecting Mara for three days. Over supper, her guide Tobin lets slip that he owes the Guild money. |
| The Night Boat | The Passenger List · The Crossing | Tobin finds Mara's name on a sailing list made before her ship came in. Mara takes the berth and keeps the ticket. |

**Part Two · The Capital** — The Admiral says Mara has her mother's
hands. Her mother's letter tells her why he would remember them.

| Chapter | Scenes | Chapter synopsis |
|---|---|---|
| The Admiralty | The Summer House · The Audience | Twenty-five years after leaving the cove, Hale comes face to face with the daughter he never met. |
| The Return | The Counterfoil · The Letter | Back at the Lantern, Mara discovers who paid for her passage and opens the letter she has carried nine hundred miles. |

In *The Passenger List*, Tobin tries to scratch out Mara's name until he sees his own
beside it as guarantor. In *The Crossing*, Mara asks for a receipt and
the purser tears the payer's half off her ticket. In *The Counterfoil*,
Tobin lays the missing half beside her plate at the Lantern. Leave
the Guild's call on Tobin's debt for later.

## Implementation sequence

Paths in steps 1–3 start at `crates/longhand/src/`.

### 1. Project the tree into cards

Start with a failing Rust test in `manuscript/model/tests.rs`. Build a
mixed fixture independent of Harbour. Capital letters denote folders,
lowercase letters documents, parentheses the ordered children.

```text
root   p  A(a B(b c) d)  q  C(e f)  E()  r
```

Give A and B the same folder level, leave their synopses blank, exclude
B and give q a document ID different from its scene ID. Add one unplaced
scene. Assert the exact card sequences below, including after adding a
synopsis and reopening.

| Scope | Contents | Extra check |
|---|---|---|
| root | p A q C E r | No descendants, headings or unplaced scene |
| A | a B d | Three children, B visible, b and c excluded from A's draft words |
| B | b c | Both retain inherited exclusion |
| E | empty | Parent navigation and creation still available |

In `manuscript/model.rs` keep the full `Manuscript::in_section` data.
Walk `lines` in order until `Line::Unplaced`. Emit only sections and
scenes with relative depth zero. Never concatenate the two row arrays.
Carry the stable document section ID and actual parent for placed scenes.
`SceneRow.section` can mean the root document itself. Use the structure's
`excluded_mask` for inherited exclusion and draft totals. Exercise both
modern folders and older chapters normalized on load.

### 2. Display, state and navigation

In `manuscript/corkboard.rs`, distinguish **Contents** from an explicit
overview. `Overview::level` already uses `None` for scenes. Give the board
its own choice, for example `Contents | Level(Option<Slug>)`. In
`lay_out`, use the existing `push_card`, `CardItem` and `sync_list` for
mixed rows. Reuse both card renderers in `manuscript/corkboard/`.

| Event | Expected state |
|---|---|
| New board, reopen, scope change | Start with Contents. Ignore legacy automatic `levels` and `card_level` for this decision. |
| Choose an overview | Keep it through edits, resize and refresh in this scope. |
| Filter, group or use Columns | Use existing scene results temporarily. Do not overwrite the underlying choice. |
| Clear the last override | Restore that choice and map selection to a visible card. |
| Enter from Outline | Share scope and text preferences. Do not import an implicit level into Contents. |

Use one selected choice across `overview.rs` controls, `corkboard/options.rs`
and `corkboard/render.rs`. Include Contents in the level switcher, Display
and the `V` menu. In Contents allow **Synopses** and **Titles only** for
the whole mixed board. Keep per-level text choices for explicit overviews.
Hide folding actions and ignore their keys in Contents. Use existing
GPUI Kit tokens and accessible controls. Preserve existing card selectors
and add `board-level-contents` for tests.

Trace `ManuscriptDoc::follow`, `resume_at`, `Corkboard::reveal`,
`reveal_section` and `workspace/manuscript_doc.rs::scope_manuscript`.
Map hidden descendants to the visible child by ID. If no match remains,
select the first visible item or clear selection on an empty board.
Finish inline edits before leaving. In `workspace/items.rs` change scope
after successful child creation only. Cancelling keeps the old board.

Wire **Show in folder** through `manuscript.rs`, `commands/tables.rs`,
`workspace/palette.rs` and `corkboard/menus.rs`. Resolve the targeted
card again by ID. Switch to Structure and Rows at its actual parent,
including root. Keep any shared filter active. Hide the action for
unplaced items and when already showing the item in Contents.

### 3. Reorder siblings

Share one destination calculation between `scene_card.rs` and
`section_card.rs` in `manuscript/corkboard/`. Replace the structural
drag branches in `dragging.rs` that assume a scene index or a drop
inside a chapter. Keep lane assignments independent. Clear stale marks
over whitespace, headings, the source and invalid targets. Keep edge
scrolling and Escape cancellation.

1. Carry source IDs, original scope, target ID and side through
   `StoryEvent` to `workspace/story.rs`. Preserve the original
   `BinderRef` for selection and undo. Resolve scenes with
   `Structure::section_of`. Reject missing items, a changed scope,
   mismatched parents, unplaced items and a target in the moving set.
2. Derive the full sibling list from `Structure::direct_children`.
   Take moving IDs in that order. Remove them, find the target in the
   remainder and insert the block before or after it. Suppress unchanged
   orders both on hover and at commit. Never use filtered offsets.
3. For a single move reuse `Workspace::land` with `Landing::Beside`
   in `workspace/binder_panel/landing.rs`. For a batch, work on one
   cloned structure with `move_section_beside` in binder order before
   a fixed target or reverse binder order after it. Discard the entire
   proposal on error. Call `preview_move` once in
   `workspace/move_preview.rs`. Run the [continuity check](story-continuity.md#before-moving)
   across hidden descendants too. Cancel leaves history intact. On success
   keep the moved card selected and refresh all views.
4. In `workspace/structure.rs` handle board-focused move commands
   before generic `step`. For single items use `step_section` on the
   resolved structure ID. `step_scene` can cross a parent boundary.
   For a document batch step before the sibling preceding the first
   selected item or after the sibling following the last. Keep command
   availability consistent in the palette. Preserve binder shortcuts
   when the binder owns focus.

Test each row independently against step 1's fixture. Assert the full
persisted tree, unchanged parent IDs and internal order, unchanged prose,
hints and exclusions, one undo and the original order after undo.

| Gesture at root | Result at root |
|---|---|
| C before A | p C A q E r |
| A after q | p q A C E r |
| p after C | A q C p E r |
| r before q | p A r q C E |
| Select r then p, drop after A | A p r q C E |
| Filter to p and r, drop r after p | p r A q C E |
| A before q, p up, r down, Escape, stale target | Unchanged, no undo entry |

Also test the opposite sides, moving empty E, wrapping and scrolling,
first and last documents inside A, a nested overview card, and cancelling
then accepting a continuity warning about a hidden descendant.

### 4. Expand the shipped sample

Work under `crates/longhand-core/`. In `sample/manuscript/structure.toml`
keep the current representation and IDs. Add the six folder synopses
above. Under `part-one` follow `chapter-1` with `the-night-boat`. Under
`part-two` follow `the-admiralty` with `the-return`. Move `the-letter`
to that last chapter, keeping its file intact.

Add these files to `sample/manuscript/scenes/` and the embedded `FILES`
list in `src/sample.rs`. Match the HTML metadata format in
`the-lantern.html`. Use the filename stem as ID, status `draft`, thread
`smuggling-ring`, one sentence of synopsis and roughly 100–200 words
of original prose per scene. Use the beats and titles above.

| File | POV | Calder time (`time.at`) |
|---|---|---|
| `the-passenger-list.html` | `tobin-hale` | `1182-01-14T22:00` |
| `the-crossing.html` | `mara-voss` | `1182-01-15T02:00` |
| `the-counterfoil.html` | `mara-voss` | `1182-01-17T09:00` |

Verify both constructors in `src/sample/tests.rs`. Assert two parts,
four chapters, eight scenes in exact order, six nonempty folder synopses
and no unresolved dates. Keep the existing findings, annotations,
stale-record examples and eight events. Only newly created and explicitly
reset copies receive these files. Never reset a writer's copy for testing.

Update `src/story/tests.rs` for both timeline orders, the flashback's
zero-based reading index of 4 and the knowledge step count. Check
`crates/longhand-mcp/src/tests/story/reading.rs` for scene counts and
timeline expectations. Preserve the existing reveal and stale-source
assertions. Check filter distances and export examples against actual data.

### 5. Verify and document

Add GPUI pointer and keyboard tests in
`crates/longhand/src/workspace/tests/manuscript/`. Update tests in
`corkboard.rs`, `outlining.rs`, `overview.rs`, `planning.rs` and
`continuity.rs` that assume scenes at startup. Explicitly choose the
required overview or open the parent. Keep coverage for folds, editing,
selection, side-by-side filters, grouped drops, undo and saved preferences.
Never change a shared test helper to skip the default board for all tests.

On a temporary Harbour copy, open Part One. Drag *The Night Boat*
before *Port Calder*, accept any preview, open the moved chapter,
swap its scenes, go up and undo twice. Verify the binder after each
step. Repeat by keyboard. Check narrow panes, larger text, light, dark
and high contrast themes. Use a real window for pointer and focus checks
where available. Capture the root with `cargo xtask shot manuscript:corkboard`.

Update the [view design](../ui/views/manuscript.md), [sample description](../sample-novel.md),
and `planning.md`, `getting-started.md` and `keyboard.md` under
`crates/longhand/manual/`. Include how to get back to a chapter, how to
reorder it and how to see all scenes. Update obsolete sample counts and
mark this spec implemented only after verification.

Run from the repository root. The first command is a focused development
check. All three following commands must pass before handoff.

```sh
cargo nextest run --profile agent -p longhand -E 'test(workspace::tests::manuscript)'
cargo xtask lint
cargo lint-rs
cargo nextest run --profile agent
```

Report changed files, test totals, screenshot paths and any checks that
could not run. Distinguish automated checks from manual observations.
