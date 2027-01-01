# Inspector, pane header and toolbar motion

Continue the [workspace transitions plan](workspace-transitions.md), including its
[verification steps](workspace-transitions.md#verification-with-each-change) and reduced-motion behavior.

## 6. Match Story disclosures to Details

Implemented. In `inspector/render.rs`, extend the Related Material treatment
to the collapsible headings built by `render_scene_story_tab`, including
Continuity, Mentions and the conditional warning sections. Switching tabs
stays immediate. Keep the heading still and reveal the gap and body
together over 120 ms. Following sections move with the lower edge.

Replace the single Related Material animation in `disclosure.rs`
with independent state for each participating section on the current
subject and tab. Sample against the actual collapsed state, including
alert defaults. Discard state when a section disappears or the subject
or tab changes. Automatic alerts appear immediately.

Extend [UI-020](../../spec/workspace.md#ui-020) and the Related Material
capture. Reverse Mentions halfway, toggle a second heading while the first
is moving, then switch scenes. Check saved overrides, keyboard activation,
scroll clamping and immediate removal of closed links from Tab and clicks.

## 7. Match Review groups to Story and Details

Implemented. Give explicit Review group toggles the same reversible 120 ms
reveal. Keep the heading and count visible while the items move together
and following groups slide into place. Keep opening individual feedback
items and jumping to their passages immediate.

In `inspector/review.rs`, key motion by `Fold` within the current subject.
Reveal the group as one block. Measure the requested item against the
scroll viewport after layout to keep individual passage jumps. On collapse, retain
only its drawing. Remove its items from input immediately, end the preview
and clear any selection and passage highlight belonging to that group.
Finish the reveal before keyboard focus or a jump needs a covered row.
Settle on regrouping, subject or tab changes and reduced motion.

Extend [UI-020](../../spec/workspace.md#ui-020) and verify
[REVIEW-001](../../spec/review.md#review-001) in scenes and Codex entries.
Capture a reversal and a collapse with an expanded item. Test Tab into
a newly opened group, a jump to a later group and hover during movement.
Check that connectors track visible rows and never linger on hidden ones.

## 8. Keep pane headers aligned with sliding sidebars

Implemented. Capture the title, word count and trailing buttons in
`workspace/pane/render.rs` against the binder and inspector edges first.
The panel slide already offsets the editor sheet. The header needs its
own geometry because the sheet moves only as far as the desk allows.

Use the same 150 ms sample from `workspace/panels/slide.rs`. Derive each
visible pane's left and right edges from the moving center bounds and
the clamped split width. Keep navigation, title and count together at the leading
edge and actions at the trailing edge. Clip the title to the space between
them. In one pane, opening the inspector should leave the title's origin
still. Move hit areas with controls and keep the header background filled.
Choose compact controls once at the destination width. The formatting
and editorial rows use the same sidebar sample. Keep the controls on
each line together as they move and reveal any extra lines within the
slide. Keep prose at its destination width and preserve the reading position.

Extend [UI-018](../../spec/workspace.md#ui-018) and both sidebar captures.
Check long titles, unsaved indicators, both split panes, reversal and a
width that changes toolbar density. Compare the first frame with the
baseline and the last two frames for a snap. If a pane stops fitting,
keep the existing immediate fallback.

## 9. Switch Editing and Suggesting quickly

Implemented. Use 100 ms in `editor/toolbar/motion.rs`. Reserve space for the
wider mode label. Interpolate the total stack height from the last displayed
frame to the measured destination. A change in wrapping can offset the
height of the formatting row. The editorial row travels vertically with
the formatting block's lower edge. Move hit areas with it. Fade only
the tools that change and reveal or cover the formatting rows as one
clipped block. Avoid overlapping two sets of labels. Let the prose follow
the changing lower edge without recalculating line wraps each frame.

Start only after a successful explicit mode change in
`workspace/suggesting.rs`. Switch the label, active styling, commands and
typing behavior immediately. Only drawing may survive for outgoing tools.
Keep the transition local to the affected editor. Preserve
[REVIEW-015 and REVIEW-016](../../spec/review.md#review-015).

Capture both directions in a scene, Draft and entry Notes. Test compact
and wrapped rows, either or both toolbars hidden, the standalone return
button, rapid toggling, immediate typing and a failed save. Check that
the caret stays visible and the other pane stays still.

## Frame captures

Set `LONGHAND_SHOT_INSPECTOR_GROUP=mentions` with Story open or
`LONGHAND_SHOT_INSPECTOR_GROUP=review-Suggestions` with suggestions
visible in Review. Set `LONGHAND_SHOT_SUGGESTING_MOTION=1` for the
toolbar. Each capture uses the same 20 ms intervals as the sidebar
fixtures. In entry Notes the compact formatting buttons fade while
the mode button appears over the text.

The [center pane audit](responsive-panes.md) follows up on step 8 for
view-specific toolbars, bodies, split panes and the open bottom panel.
