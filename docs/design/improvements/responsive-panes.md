# Center panes during sidebar changes

Audit at `5728e056` and continuation of
[workspace motion](workspace-motion-followup.md). Opening either sidebar
should leave the writer looking at the same passage, card, cell or result.
The pane header, local controls and work area should meet the moving edge
on every frame. Search and Highlights should span the same changing space
below both panes.

## Implementation

The [sidebar sampler](../../../crates/longhand/src/workspace/panels/slide/sidebars.rs)
now keeps both fitted extents, including the rails, through a toggle or
reversal. [Pane layout](../../../crates/longhand/src/workspace/pane/render.rs)
derives the split from their visible width. An absolute viewport owns the
header and work area together. Search and Highlights use the two outer
edges. The live divider and its grab band move together. Dragging takes
over the sizes immediately. A change in the number of panes settles the
transition.

[View dispatch](../../../crates/longhand/src/workspace/doc.rs) supplies
the final width before layout. Standalone views still measure themselves.
[Wrapping controls](../../../crates/longhand/src/page/reflow.rs) lay out
at the destination and move between measured positions inside a changing
bar height. The [command and column switch](../../../crates/longhand/src/page/reflow/swap.rs)
shows one live set of commands as its width changes. During expansion
the view switcher and **More** stay compact until the full controls fit.
Outline lays out its reading rows at the destination width so revealing
the statistics column cannot squeeze a title into a few letters per line.
A closing column leaves a clipped drawing until its space disappears.
Corkboard moves
visible cards that stay in their column, clipping wider cards to the
space available. Cards changing columns take their new slots directly
to avoid crossing other cards. Threads fits once per destination while its
gutter and visible nodes follow the available width. The matrix checks
its selected cell as space for the pinned reader changes.

The five settled layout changes below have GPUI regression tests.
The split tests also sample a reversal, an opposite toggle that squeezes
both sides, and wrapped filters. The [Threads tests](../../../crates/longhand/src/story/thread_graph/tests/scenes.rs)
check that intermediate widths reuse the fitted graph. The reproduction
commands below remain useful for reviewing the result. They sample frames
on a test clock and cannot establish frame times on a real display.

## Original observations

Headless captures of *Harbour* in Longhand Light at default scale show
two separate problems. Some views lose usable space even after the sidebar
stops. Others fit at both ends but jump between them.

- At 1280 × 820, open the binder over Corkboard with Search open. In the
  first frame the pane header still begins at the 28 px rail. The filters,
  cards and bottom panel already start at 260 px. The 232 px blank strip
  shrinks as the binder arrives. Outline does the same. On close the wider
  layout appears under the departing panel.
- With Corkboard beside Outline, the first frame puts the header boundary
  at x = 504 and the body divider at x = 620. Highlights jumps to the new
  left edge. The two headers alone give a misleading impression of alignment.
- At 900 × 640, opening the inspector shrinks the center from 612 to
  340 px. Threads wraps its filters and switches the view buttons to a
  menu immediately. The graph, Issues columns, Knowledge Matrix and
  Search also take the narrower layout ahead of the moving edge.
  History switches to its compact comparison on the first frame of a
  binder reveal at this window size.

The cause is shared. [Panel layout](../../../crates/longhand/src/workspace/panels.rs)
installs the destination sizes immediately. The
[pane renderer](../../../crates/longhand/src/workspace/pane/render.rs)
uses the sampled edges for the common title bar and passes them to the
scene or combined Draft toolbar editor. The rest of the body gets ordinary
final bounds. The bottom panel has a vertical slide for its own toggle
but receives no horizontal motion. The [existing tests](../../../crates/longhand/src/workspace/tests/panels/motion.rs)
track writing controls and vertical tab movement.

## 1. Settled layout cases

Each case should work with reduced motion and manual resizing.
Source paths below are relative to `crates/longhand/src`.

| Reproduction | Observed result | Fix and check |
|---|---|---|
| History beside The Lantern, 1280 × 820 | `render_center` passes 992 px to `HistoryView::set_width`. The 496 px pane keeps a 260 px list and clips comparison values. | Supply the hosting pane's width in `render_pane`. Below the existing 620 px threshold show one surface with **Back to list**. Keep the commit, scope, comparison, focus and scroll target through a round trip. Test either side and an uneven split against [HISTORY-009](../../spec/history.md#history-009). |
| Knowledge Matrix, both sidebars and 300 px Search, 900 × 640 | The scrubber, wrapped legend and fixed 176 px history leave no visible grid. Threads has only a slice of the first node above its overview. | Budget height after the pane header. Reserve the grid heading and a complete selected row, or a usable graph lane. Collapse the legend into a disclosure and bound the scrolling history. Compact the graph summary and overview before sacrificing the selected node. Provide a way to inspect all details. |
| Search at about 120 px high, **Entire project** and **Replace** checked, same window | The replacement field and actions run under the status bar. Results disappear. | Keep tabs and close reachable. Allow the options and replacement fields to scroll above a reserved result row. Reveal the focused field on Tab. Check typing, Replace, a result jump and empty results at minimum height. |
| Import with both sidebars, same window | The fixed 320 px rules column leaves 20 px for preview. Words break into individual letters. | When rules and a readable preview cannot fit together, switch between full-width rules and preview, retaining both scroll positions, inputs and warnings. Keep Import and Cancel reachable. |
| Fact sheet for *Admiral Hale is Mara's father*, same window | The metadata line runs out of space at the file path. | In `story/record_sheet/header.rs` wrap metadata, keep provenance visible and make the full path recoverable. Exercise long titles, stale warnings and edit focus. |

## 2. Make one sidebar sample drive the whole center

Start with Corkboard, Outline and Search together. Extend the existing
[150 ms slide](../../../crates/longhand/src/workspace/panels/slide.rs)
and [writing toolbar treatment](../../../crates/longhand/src/editor/toolbar/slide.rs).

1. Compute the start and destination rectangles from **both** fitted
   sidebar widths including rails. Opening one can squeeze the other.
   Sample the center edges once, derive the divider with `left_width`
   including the 320 px minima, and share each pair of edges with its
   header, body, clip, scrollbars and overlays. Use the two outer edges
   for the bottom panel. Keep saved widths and split preferences unchanged.
2. Keep the live resizable groups at their destination. Move the visible
   divider and hit area together. Use a pane-local viewport to fill and clip
   the moving rectangle, with the same offsets for prepaint, pointer input
   and painting. Anchor leading and trailing groups to their own edges.
   Include fallback tabs when already in single-pane layout. Settle
   immediately if the number of visible panes changes.
3. Lay out wrapping and compact alternatives once at the destination pane
   width. Seed width-dependent views before their first draw. Check deferred
   width measurements in Corkboard, Outline, Issues and story views for a
   second correction. Move surviving control groups from their last displayed
   positions and interpolate the measured bar height. Reveal added lines
   within that height. For buttons that become a menu, keep the destination
   command live and clip outgoing drawing only. Never expose duplicate controls.
4. Let simple backgrounds and scroll viewports follow the available space.
   Keep text, card rows, graph layouts and media at stable destination
   measurements. Anchor the selected item or first visible item through
   reflow. Prototype moving visible cards by identity when columns change.
   Check both directions for gaps, overlapping text and stale hit targets
   before extending this to other collections. Avoid scaling text, rebuilding
   a graph per frame or moving the writing sheet twice.
5. Reverse from the last displayed bounds and heights. Settle before focus
   needs a covered control, on drag, incompatible layout or document changes,
   and for reduced motion. Discard retained drawing on invalidation. Preserve
   [UI-018](../../spec/workspace.md#ui-018), [UI-019](../../spec/workspace.md#ui-019)
   and [UI-021](../../spec/workspace.md#ui-021).

## 3. Roll out by view

Use the [document dispatch](../../../crates/longhand/src/workspace/panes.rs)
as the coverage list. The following checks include variants identified in
code. The captures above cover representative states only.

| Pass | Existing adaptation and checks to add |
|---|---|
| Planning and bottom panel | Reuse `manuscript/controls/header.rs` wrapping and **More**. Check Corkboard rows and columns, Outline contents and table, breadcrumbs, active filters, inline edits and drag targets. Keep table headings on the same horizontal offset as cells. Move Search fields, scope, counts, results and Highlights groups with the tab bar, including when the two panes have unequal widths. Preserve the independent vertical reveal. |
| Threads and Timeline | Keep [Threads](../../spec/story.md#story-008) Display after filters. Check Scenes and Events, zoom, pinned lanes, labels, overview, selection and footer. Keep Timeline's horizontally scrollable controls and compact rows usable in Story, Reading and Both. Verify connectors and hit testing after panning. |
| Knowledge Matrix and Issues | Keep the selected column fully visible as the reader unpins. Align scrubber, row and column headers, legend and history. In Issues test compact filters, Order, list, detail and source across [layout changes](../../spec/review.md#review-006). Preserve selection, focus, open filter choice and preferred column proportions. |
| History, Manual, Calendar and Import | Check toolbar swaps together with their bodies. Preserve [Manual](../../spec/workspace.md#ui-017) chapter, search and position, and [Calendar](../../spec/story.md#story-018) edits and focus as the converter stacks. Verify History's diff and snapshot controls and Import preview after reversal. |
| Writing, sheets and viewers | Retest single documents and folder Draft with navigation, reminders, find, formatting and editorial rows. Cover text and structured Notes, bookmarks, Codex entries and embedded Notes, event, fact and thread sheets, and the empty pane. Check Research file controls, PDF, EPUB, images, audio and video with page, zoom or playback retained. |

Progress and Datasets normally open in dialogs. Reading mode replaces the
workspace. Keep these separate from sidebar motion, along with window menus
and the full-width status bar.

## Reproduce and accept

Run each command from the repository root on a fresh sample. For Threads
use `manuscript:threads`. The older `view:threads` opened Arrival in this audit.

```sh
LONGHAND_SHOT_BINDER_MOTION=1 cargo xtask shot --theme 'Longhand Light' --panel search manuscript:corkboard
LONGHAND_SHOT_BINDER_MOTION=1 cargo xtask shot --theme 'Longhand Light' --panel highlights --beside manuscript:outline manuscript:corkboard
LONGHAND_SHOT_INSPECTOR_MOTION=1 cargo xtask shot --theme 'Longhand Light' --size 900x640 --panel search manuscript:threads view:knowledge view:issues view:timeline
cargo xtask shot --theme 'Longhand Light' --beside scene:the-lantern --keys ctrl-shift-h scene:untitled-scene
cargo xtask shot --theme 'Longhand Light' --size 900x640 --import sample-md --keys ctrl-alt-i
cargo xtask shot --theme 'Longhand Light' --size 900x640 --panel search --keys 'click:275,385 press:440,314 move:440,493 release:440,493' view:knowledge
```

Compare `close-160` to `open-0`, then sample every 20 ms through 160 ms.
Extend the [split tests](../../../crates/longhand/src/workspace/tests/panes/motion.rs)
to compare real controls, visible clips and body dividers with both headers.
Check no first-frame jump, no drift at the shared edges, no snap at rest
and the same final geometry as reduced motion. Reverse at 40 ms, toggle
the opposite sidebar, type, click and Tab during motion. Test a 70/30
split, minimum widths, fallback, enlarged type and fractional scale.

Follow the [verification steps](workspace-transitions.md#verification-with-each-change)
for themes, real-window frame times and large projects. Update the affected
requirements, tests and manual alongside each implementation change.
