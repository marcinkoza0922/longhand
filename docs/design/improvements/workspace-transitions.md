# Workspace transitions

Implementation plan. Help a writer follow a change in the workspace while
keeping their place in the draft. Try each change against the current instant
version in the same window. Keep it only if the writer can more easily tell
where something went or which items belong together.

## What moves

| Writer action | What stays in place | What moves | Starting duration |
|---|---|---|---|
| Hide or show the binder or inspector | The outer window edge and the passage being read | The panel's inner edge travels between the rail and the chosen width. The contents stay full size. | 150 ms |
| Expand or collapse a binder folder | The folder row and the rows above it | The chevron turns a quarter turn. The rows below make room for the children as one group. | 120 ms |
| Open a second pane or close either pane | The surviving document and its reading position | The divider moves inward from the opening side or outward toward the closing side. | 150 ms |
| Hide or show the bottom panel | The top of the editor area and the status bar | The panel's top edge moves vertically. | 150 ms |
| Open or close an inspector section | The section heading | The chevron turns as the body is revealed or covered beneath it. | 120 ms |

Use one gentle ease-out with no delay, overshoot or stagger. A large folder
takes the same time as a small one. Keep the existing colors, outlines,
focus rings, rails and active pane indicator. Leave typing, selection,
switching documents, tabs, menus and ordinary keyboard navigation alone.

Animate explicit actions from buttons, menus and keys. Restore a project,
change focus mode, resize a window, apply a layout or adapt to a different
document immediately. Dragging follows the pointer, including crossing the
collapse threshold and dragging back. Never play the collapse again on
release. With reduced motion, go straight to the same final state.

## 1. Prove the binder sidebar first

The first implementation uses the final editor layout and moves the sheet
by half the binder edge's travel, limited by the available desk space.
The binder slides at full width. On close, GPUI copies the previous frame's
binder drawing commands and clips them at the moving edge. The rail and
editor already receive input. The drawing is discarded when the slide ends.
See [slide.rs](../../../crates/longhand/src/workspace/panels/slide.rs)
and [UI-018](../../spec/workspace.md#ui-018).

To inspect the transition, run the following with a fresh sample. The
fixture saves a baseline and both directions at 20 ms intervals through
160 ms. Use the same command with `--size 900x640 --scale 1.25` for the
narrow layout.

```sh
LONGHAND_SHOT_BINDER_MOTION=1 cargo xtask shot --theme 'Longhand Light' scene:untitled-scene
```

Use *Harbour* with **Arrival** open. Hide and reopen the binder from its
button, the rail and `Ctrl+Alt+B`. Repeat halfway down a long document with
the caret off screen. This exercises both kinds of change. In a wide window
the sheet can simply move across the desk. In a narrow one the prose has to
wrap again.

### State and timing

App source paths below are relative to `crates/longhand/src`. In
[workspace/panels.rs](../../../crates/longhand/src/workspace/panels.rs),
separate calculation of the final layout from drawing the transition.
Keep the current visibility flags, fitted widths, rail width and
`ResizableState` authoritative. Give `Panels` a small, transient record of
which edge the writer toggled and its two positions. Extract the geometry
and transition code into focused submodules.

- Record the intent at the command or button, since the same setters also
  handle drag completion and automatic changes. Move focus, update View
  checkmarks and save the chosen layout on the usual command path. Never
  write intermediate dimensions to `ui.toml`.
- Use the existing transitions in `vendor/gpui-base/src/motion.rs`.
  Sample a retained `TransitionState<f32>` between 0 and 1 at render time.
  Seed it from the settled state before the first toggle. The first sample
  adopts its target immediately. Reuse the same state on reversal so it
  continues from the displayed position and shortens the return journey.
  The default cubic ease-out, reduced-motion handling and frame requests
  suffice. Add no timer, dependency or setting.
- On a resize, a drag, a change of document or incompatible layout, settle
  to the new geometry and discard obsolete presentation state. If another
  action needs a control that is still covered, finish the reveal in that
  frame and handle the action once. Keyboard input always works immediately.

### Drawing and the first decision

Lay out the live editor at its destination width. Move the sheet across
available desk space and clip the full-size panel at the moving edge.
Use the same bounds for clipping and pointer input. Choose toolbar density,
line wrapping and whether both panes fit once per destination. Feeding every
intermediate width into the resizable group would repeatedly change all three.

Before a width change, reuse the anchoring in
[editor/focus.rs](../../../crates/longhand/src/editor/focus.rs). Keep the
heading visible at the start, otherwise follow the caret line or the text
at the viewport center if the writer has scrolled away. An explicit scroll
wins. Check the passage's position in the window, including any change in
toolbar height.

Prove closing as well as opening. A hidden panel currently leaves the layout
immediately. Any outgoing content visible during the slide must be visual
only. Check that it cannot receive a click, intercept a shortcut, enter Tab
order or expose duplicate accessibility nodes. A clip alone cannot guarantee
this. Try a clipped presentation of the outgoing region with no controls.
If necessary, prototype a small opt-in GPUI helper to retain only that
region's drawing commands for the transition. Avoid screen capture, a second
live editor or a permanent cache. Discard stale drawings on content, theme
or scale changes.

Review the result at normal speed before reusing it. Reject blank strips,
moving click targets that disagree with the drawing, a final jump or text
that wraps repeatedly. If a full slide needs a complex rendering change,
try a shorter reveal at the boundary and compare it with the instant version.
Keep the instant change wherever it is easier to follow.

## 2. Apply the panel treatment

The inspector and bottom panel share the binder's 150 ms transition.
The inspector moves from the right rail and the bottom panel moves from
the status bar. The editor uses its final dimensions from the first frame.
To capture both directions, substitute `LONGHAND_SHOT_INSPECTOR_MOTION`
or `LONGHAND_SHOT_BOTTOM_MOTION` in the command above. Run each capture
separately with a fresh sample and a different output path.

Exercise `Ctrl+Alt+I`,
the hide button and the rail. Keep automatic inspector visibility immediate.
Check that closing Review clears its connector and passage highlight
immediately under [REVIEW-001](../../spec/review.md#review-001).

Reuse the same timing vertically for Search and Highlights through
`workspace/review.rs` and `render_center`. Check `Ctrl+Alt+J` and the status
bar. For all three panels, test the commands that open **and focus** a hidden
panel. Show the focused control immediately if the reveal would hide it.
Preserve [panel sizing and drag behavior](../ui/page-and-panels.md#collapsible-sidebars).

## 3. Reveal binder folders

Implemented in [UI-014](../../spec/workspace.md#ui-014). The binder opts
into a single clipped band in the virtual tree. The outgoing children use
the previous frame's drawing commands. Set `LONGHAND_SHOT_BRANCH_MOTION`
to a visible folder ID such as `section:chapter-1` in the shot command
above to capture both directions.

Start with **Port Calder** in *Harbour*. When it closes, **Arrival** and
**The Lantern** disappear together and **The Night Boat** moves up two
rows. Keep **Port Calder** under the pointer unless the list must clamp its
scroll position. Repeat in Codex and Notes, including Research.

Use `TreeEvent::Expanded` and `TreeEvent::Collapsed` from
`vendor/gpui-base/src/tree.rs`. Key motion by tree and item ID. In
`workspace/binder_panel.rs`, drive the chevron and group from the same
sample. Keep selection, disclosure state and the flattened entries current
from the first frame. Right followed immediately by Down must reach the
first child.

The tree uses a virtual list with uniform row heights. Changing individual
row heights would break scrolling and [drop targeting](../ui/binder.md#dragging).
Prototype one clipped band below the parent. Translate the following visible
rows by the remaining displacement, capped at the visible area. On collapse
retain only the outgoing visible portion. Ensure the list supplies rows
visible at either end, including siblings pushed just outside the viewport.
If the row renderer cannot cover that range, put the opt-in geometry in
the vendored tree. Leave other trees unchanged.

Finish immediately on scrolling, moving selection into the branch, starting
a drag or replacing the tree's data. Skip motion for filtering, revealing ancestors,
restoring saved state and opening a folder under a drag. Verify a deep tree
and a branch of thousands of entries. Per-frame work should scale with
visible rows.

## 4. Open and close editor panes

Implemented in [UI-019](../../spec/workspace.md#ui-019). The incoming pane
slides at its final width and the outgoing drawing is clipped at the moving
divider. To capture both directions in the sample, run

```sh
LONGHAND_SHOT_PANE_MOTION=scene:the-lantern cargo xtask shot --theme 'Longhand Light' scene:untitled-scene
```

In [workspace/pane.rs](../../../crates/longhand/src/workspace/pane.rs),
record the affected side before the lead changes. Start only after opening
succeeds or the close passes the save and leave checks. A cancelled prompt,
failed save, F6 or replacement inside an existing pane starts no transition.

Use the final split from `workspace/pane/render.rs`. Clip the incoming pane
from its outer edge toward the divider. Reverse that direction when closing,
including closing the left pane and keeping the right one. Reuse the reading
anchor and exit treatment proved in step 1. Give keyboard focus to the
destination immediately. Keep each document live in one place only.

Compare **Arrival** beside **The Lantern** at 1280 × 820 with both panels
open. The formatting controls gain a row and the prose wraps much earlier.
Verify one change of layout and no loss of the passage. At 940 × 640, keep
the [single-pane fallback](../ui/side-by-side.md#room-for-both) immediate.
Treat **Show side by side** as one layout change. Avoid a sequence of
sidebar and pane animations.

## 5. Reveal inspector sections

Implemented for [Related Material](../../spec/workspace.md#ui-020). Set
`LONGHAND_SHOT_RELATED_MOTION=1` for a scene or Codex entry with linked
items and the inspector open on **Details**. The capture focuses the heading
and presses Enter twice. Review groups retain immediate disclosure so row
indices stay aligned with keyboard navigation and passage previews.

Start with **Related material** in `inspector/render.rs` (`section_with`).
Use the existing section key scoped to the subject and tab. Sample the
120 ms transition and use GPUI Base's `MotionReveal` for measured vertical
clipping. Include the gap below the heading. Remove closing fields from
Tab order immediately. Reuse the visual-only exit from step 1 if needed,
since `MotionReveal` only skips child interaction at zero progress. Drop
the body when closed so hidden fields stop consuming focus handles.
Preserve saved overrides in `inspector/tabs.rs`. Skip automatic expansion
for alerts and changes of subject.

Check Review group headings separately in `inspector/review.rs`. Its list
scrolls to individual row indices. Preserve reveal, keyboard traversal and
passage previews before extending the treatment to those headings. Leave
individual feedback items and automatic jumps immediate.

## Verification with each change

1. Extend the relevant Rust tests in `workspace/tests` (panels, binder,
   binder mouse, panes, focus and Review) and `inspector/tests`. Keep existing
   reduced-motion coverage. Enable motion explicitly in new tests, advance
   the GPUI test clock and draw the first, intermediate, reversed and final
   frames. Check actual clips and positions, input during motion, saved
   state after reopening, and that motion stops requesting frames at rest.
   Also turn on reduced motion mid-transition.
2. Add an opt-in Rust capture fixture beside `headless.rs`. Ordinary
   `cargo xtask shot` enables reduced motion. Capture both directions at
   fixed times after input and compare settled frames with that baseline.
   Check light, dark, high contrast, zoom and fractional scaling. In a real
   window compare responsiveness and frame times with motion on and off
   while editing a long scene. Verify pointer and keyboard paths.
3. Update the [workspace specification](../../spec/workspace.md) alongside
   the implementation. Preserve UI-005 through UI-007 and UI-009 through
   UI-013. Document reduced motion in the [manual](../../../crates/longhand/manual/appearance.md#panels).
   Record any vendor changes in the affected crate's `LONGHAND.md`.
   Run `cargo nextest run --profile agent`, `cargo xtask lint` and
   `cargo lint-rs`.
