# Document navigation controls

**Document navigation (done).** Give writers six visible buttons to
read through a draft while keeping the full writing area. Implement the
behaviour, controls, tests and manual changes together. Follow the repository
AGENTS.md, [style guide](../ui/style-guide.md) and [audit](../ui/style-audit.md).

## The rule to preserve

**Both document buttons open the destination at the beginning, every time.**
All other ways of opening a document retain their existing position rules.
This distinction applies even when two commands have the same destination.

For example, leave scene B halfway down. Open A from the binder and click
**Next document**. B shows its opening. Scroll to paragraph eight in B,
open A, then open B from the binder. B resumes at paragraph eight. From C,
**Previous document** opens B at the beginning again.

| How the writer arrives | Position |
|---|---|
| Previous document or Next document button, including keyboard activation of the button | Beginning |
| Binder, ordinary open, existing Previous scene and Next scene commands, reopening the project | Usual remembered position |
| Back, Forward, search, annotations, explicit links to passages | Existing history or requested passage |
| Top, Page up, Page down, Bottom | Change the viewport within the same document. Keep the editing selection. |

The beginning means the first visible content, including any heading, with
the caret at the start of the body for a prose editor. Collapse the destination
selection so typing cannot replace a hidden selection. For a sheet, show
the top and use its normal initial focus without editing any field. Preserve
undo, redo and content. The new visit then participates in normal position
saving. Keep a single last position per document.

## Controls and layout

Use one group per eligible [pane](../ui/side-by-side.md). Order from top
to bottom, or left to right in the header, as follows.

| Tooltip and accessible name | Icon intent | Available when |
|---|---|---|
| Go to top | Up arrow to a bar | Content above |
| Page up | Up chevron | Content above |
| Page down | Down chevron | Content below |
| Go to bottom | Down arrow to a bar | Content below |
| Previous document | Left chevron | Predecessor exists |
| Next document | Right chevron | Successor exists |

- Separate the last pair with a small themed divider. Use standard small
  ghost icon buttons, subdued at rest, with normal hover, press and keyboard
  focus feedback. Keep disabled buttons in place. Give the last pair a
  second tooltip line with the destination breadcrumb when available. Use
  **Previous scene** and **Next scene** in Continuous draft.
- Anchor the group inside the lower-right corner of the stationary
  [desk](../ui/page-and-panels.md), above the pane's bottom edge. Keep it
  visible at rest. No enclosing card, new row, reserved column or hover
  reveal. Leave the sheet width, text wrapping and scrollbar unchanged.
- Measure the actual free right margin and body height at the current
  scale. Allow for the whole group, standard small insets, scrollbar,
  overview ruler, resize handles and panel rails. When either dimension
  is insufficient, use a horizontal group in the existing pane header.
  Use this fallback on sheets without a desk too. Follow existing path
  and title truncation rules. If six targets still cannot fit, use one
  **Document navigation** menu button with the same actions in order.
  Keep split, close and history controls accessible. Never shrink hit areas.
- Reevaluate on resize, zoom, layout and panel changes. Render only one
  instance per pane. Leave wheel scrolling over the desk working. Consume
  button clicks so they cannot also place the caret or drag a splitter.
- Add a checked **View → Navigation controls** toggle, on by default.
  Remember it alongside existing toolbar visibility preferences for both
  panes. Focus mode temporarily hides the group. Leaving it restores the
  preference. Hiding buttons leaves keyboard commands available.
- A click in the inactive pane makes it lead before navigation. Resolve
  actions for that pane by stable identity. Preserve editor focus on
  pointer scrolling. Support visible keyboard focus, Tab in visual order
  and standard button activation. Announce disabled state and explain the
  boundary in tooltips. Show shortcuts only for matching actions.

## Scroll by a screen

Operate on the document's main vertical scroll surface. In a sheet use the
outer sheet, independent of any focused field. In Continuous draft use the
combined viewport. Exclude stationary chrome and occluded areas. Top and
bottom reveal the first and last content respectively. Ignore extra blank
space reserved for typewriter scrolling when finding the end.

1. Read the latest measured viewport, content bounds and scroll offset.
   Use positive distance from the top for the calculation. Convert at the
   scroll API boundary. Disable scrolling before layout is ready.
2. For Page down, keep the last two fully visible text rows at the top of
   the next view. For Page up, keep the first two at the bottom. Use visual
   rows after wrapping and their actual coordinates, including spacing.
   With 30 equal rows, lines 1–30 become 29–58 and back.
3. If two rows would prevent progress, reduce overlap to one, then zero.
   For forms, oversized images or gaps without suitable rows, move by the
   visible height minus two normal line heights. Cap the overlap at
   half the viewport height so even a tiny viewport advances.
4. Clamp to the content limits. A final partial step must reach the edge.
   Use a small pixel tolerance for availability. Repeated clicks must
   advance until the boundary, without skipping unseen content or opening
   another file. Recompute after wheel input, thumb dragging, edits,
   reflow, image loading and zoom. Keep the document pair independent.

Scroll immediately without moving the caret, selection or undo stack.
Do not add a history entry per scroll. Avoid automatic caret reveal until
the next editing or cursor action, including in typewriter mode. Typing
after scrolling should bring the original editing position back into view.

Expose the four scroll actions in **Go**, the palette and key bindings.
Use distinct scroll action identities and search keywords such as “screen”
and “viewport”. Preserve existing Page Up, Page Down, Home, End and modal
bindings. Leave new commands unbound by default. Keep document button
activation separate from existing scene commands. The compact menu is
another presentation of the same six buttons.

## Which document comes next?

| Current surface | Ordered set |
|---|---|
| Single manuscript scene | Manuscript order within the containing book, across chapters and parts |
| Continuous draft | Scenes in the current combined view, using its existing scene traversal |
| Scene being edited with neighbouring excerpts | Adjacent scenes in that reading context, preserving the return path |
| Note, including a note with fields | Notes in depth-first binder order across folders |
| Codex entry | Entries of the same type across its groups in binder order |

Use stable identities and canonical order, independent of collapsed rows.
Skip organizational containers and non-document rows. Include ordinary
manuscript documents excluded from export. Never wrap, change book or
jump between sections. If the current item has no place in the sequence,
disable both document buttons. Recheck after moves, renames and deletions.
Use the same destination calculation for tooltips, enabled state and clicks.

In Continuous draft reveal the start of the neighbouring scene in place.
Keep the combined view open. Leave dedicated [Reading mode](reading-mode.md),
planning views, Story, settings, previews, manual and other tools unchanged.

## Implementation sequence

Paths below are relative to `crates/longhand/src/`. Verify current signatures
and nearby tests before editing.

1. **Resolve neighbours (done).** Start at `workspace/open.rs` and
   `step_open_scene`. Share order lookup where applicable. Check book
   boundaries explicitly. Consult `workspace/reading.rs` and
   `manuscript/reading.rs` for the two Continuous draft contexts.
2. **Carry the opening intent with the request (done).** Default existing callers
   to normal restoration. Pass the button's start intent through
   `workspace/open.rs`, `workspace/notes.rs`, `workspace/codex.rs` and any
   save retry. Cover `show_open`, `resume` and fresh construction with
   `restore_cursor` in `workspace/kept.rs`. Reuse the editor and its undo
   stack. If already open opposite, activate that pane and apply the same
   start rule there. Preserve the source pane. Follow normal save checks,
   binder selection, inspector updates and [history](../ui/back-and-forward.md).
   A failed or cancelled switch must leave the source intact. Never use a
   workspace-wide “next open” flag. Guard deferred positioning by pane,
   destination and visit so stale layout work cannot reset a later visit.
3. **Implement scroll-only movement (done).** Inspect `editor/render.rs` and
   `editor/typewriter.rs`. The vendored GPUI Base input's `page_down` in
   `input/base/movement.rs` calls `move_vertical` and moves the caret.
   Reuse measurements and the wheel scroll path. Avoid dispatching cursor
   movement. Use each surface's own layout and scroll state.
4. **Wire the UI (done).** Start at `workspace/pane/render.rs` and
   `workspace/pane/prose.rs`. Share the action definitions between layouts.
   Use existing menu, palette, keymap and preference registration patterns.
   Keep render work independent of total draft length.

The pane's controls live in `workspace/pane/navigation/`. The binder
invalidates the cached pair when the order changes. The buttons resolve
the destination again on activation. `navigation.rs` calculates screen
movement from each surface's measurements. For a split screenshot use
`cargo xtask shot --beside scene:the-lantern`. Add `--hide-navigation`
to compare the same page without the controls.

## Acceptance and handoff

- Add Rust tests for both directions, nested folders, multiple books,
  collapsed groups, reordered items, empty and single-item scopes and ends.
- Exercise the opening example above for fresh, cached, evicted and
  opposite-pane destinations. Check after layout settles. Verify undo,
  Back, ordinary scene shortcuts, restart, cancelled save and rapid clicks.
- Test exact two-row overlap, short and tiny viewports, mixed row heights,
  long images, the last partial page and resize. Assert unchanged selection,
  focus and text after scrolling. Check typewriter mode and typing afterward.
- Exercise each eligible surface, both pane layouts, disabled buttons,
  keyboard activation, the visibility preference and Focus mode restoration.
  Capture the sample novel with `cargo xtask shot` at default, wide and
  narrow split sizes in light and dark themes. Check for clipping and
  compare text wrapping with controls hidden.
- Update the in-app manual for writing, planning, Notes, Codex and keyboard
  navigation. Reconcile the editor, pane, menu and keymap design pages.
  Run `cargo xtask lint`, `cargo lint-rs` and `cargo nextest run --profile agent`.
  Report results, screenshot paths and any remaining limitations.
