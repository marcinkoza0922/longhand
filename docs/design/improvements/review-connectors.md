# Review passage connectors

Implementation notes for the [Review inspector](review-inspector.md).
See [REVIEW-001](../../spec/review.md#review-001) for the behavior.
Scope is the right-hand Review tab and the active scene or Codex prose editor.

## Interaction

A writer can trace feedback to the page before deciding whether to jump.
Only one preview can exist. Opening an item ends the preview even if the
pointer stays on the item or the button keeps focus.

| Event | Result |
|---|---|
| Enter a row anywhere, including its expanded detail | Preview its passage. |
| Tab or Shift+Tab onto a row header | Preview that row. Allow the list to reveal the header. Leave the document in place. |
| Move between rows or switch input methods | The latest deliberate interaction wins. A parked pointer cannot override Tab. |
| Leave the owning row or move keyboard focus off the owning header | Clear that preview. Do not fall back to an older hover or focus. |
| Click or press Enter to open | Clear the connector immediately, open the detail and jump once. Highlight the landing passage. |
| Collapse the item | Clear the preview without jumping. |
| Hover or tab to the selected row | Keep the selected passage highlighted without a connector. |

Keep the existing quote marker, selected header, full-height selection line
and keyboard focus ring. The selected passage has its own decoration so
it stays highlighted during another row's preview. Detail controls retain their own
actions. Tabbing into a reply or decision control starts no preview.

## 1. Prove the endpoint geometry

Start with a long formatted scene in the existing Rust visual test harness.
Put the beginning and end of a single passage outside opposite edges of
the viewport. The visible middle must get a connector to the text.

- In the editor, expose a small query returning a visible fragment, above,
  below or unavailable for a validated UTF-8 range. Use window coordinates
  and the editor's clipped text viewport. Keep this query independent of Review styling.
- Check the shaped rows used to paint the existing Review decoration.
  The vendored GPUI Base input state's `range_to_bounds` needs both
  endpoints and `visible_row_range` alone cannot distinguish wraps within
  one paragraph. Intersect the passage with visible visual lines, including
  partially clipped lines. Return the first visible highlighted fragment
  in reading order. Use its trailing screen-right edge at mid-height.
- Only return above or below when the entire range lies before or after
  the visible text. Missing layout, stale ranges and unresolved anchors
  yield unavailable. Never guess an arrow direction from missing bounds.
- If the public queries lack fragment geometry, expose a read-only query
  alongside the existing layout methods in `vendor/gpui-base`. Reuse
  decoration layout, document the patch in its LONGHAND.md and test it
  there. Avoid reshaping prose or scanning the document on pointer motion.

Exit when a wrapped paragraph scrolls through below, visible and above
without changing the caret, selection or scroll offset through the query.

## 2. Give the preview one owner

In `inspector/review.rs` and `inspector/review/detail.rs`, extend the
existing keyed hover handling. Keep the expanded key independent. Track
the preview's ReviewKey and input source. Reuse the row button's retained
focus handle and observe keyboard traversal in both directions. Exclude
focus from clicks, programmatic reveals and focus restoration. Keep the
existing Button activation path so Enter cannot dispatch a second jump.

- Start from actual entry or traversal events. Never rebuild a preview
  from the current hovered or focused flags during render. Ignore exits
  and blurs whose key or source no longer owns it. Moving onto an item
  without a prose target must also clear the previous preview.
- End the preview before the button toggles expansion or emits a reveal.
  Guard against synthetic entries caused by expansion moving rows under a
  stationary pointer. Require real pointer movement across rows or exit
  and re-entry to resume pointer preview after activation.
- `InspectorEvent::ReviewPreview` carries the row key and ReviewTarget.
  Keep the current target rules for
  annotations, first located issue passage and saved prose. Skip structured
  fields, unplaced text, invalid ranges and empty ranges.
- In `workspace/inspector.rs`, resolve once against the active editor.
  Drive the decoration and the connector from the same validated range
  and editor identity. Clear both on edit, removal, filtering, folding,
  closing Review, changing pane or document, or window deactivation.
  Preserve the weak editor reference so cleanup reaches the old editor.
- Keep navigation feedback separate. Annotations already flash the arrival
  range and findings select a passage. Verify saved jumps also highlight
  their destination. Preserve these lifetimes and the existing selection
  behavior when revealing an item from a document mark.

Exit when keyboard and pointer tests pass with the passage highlight alone,
including activation with a stationary pointer and delayed exit from a prior row.

## 3. Paint across the pane boundary

Use a paint-only element in the workspace above the editor and inspector
content and below menus, dialogs and popovers. Register no hitbox. Collect
the active row's clipped bounds and current group accent during layout.
Read the editor geometry after both children have laid out. Validate the
row key, editor and layout before painting. Skip a frame if either side
has no current geometry or the row is entirely clipped.

- Start at the row's left edge level with the quote, falling back to the
  header midpoint. Clamp to the visible part of a partially scrolled row.
- Route a thin curve through the right margin, approaching a visible
  passage horizontally with a small dot. Keep the long vertical stretch
  out of the prose. For off-screen text, turn vertically and end with an
  up or down arrow just inside the text viewport. Use the horizontal center
  of the shaped passage or estimate it from the wrap map for unlaid text.
  Keep the arrow clear of the scrollbar, toolbar and status bar.
- Use the group icon's theme color at 35% opacity and a 1.5 px stroke.
  The dot uses 55% opacity and the arrow uses 65%. Show and clear the
  connector immediately. Keep the existing passage highlight.
- Invalidate paint on either scroll, resize, rewrap, zoom and theme changes.
  Verify that child-only scroll updates repaint the overlay in the same
  frame. Avoid an idle animation loop or layout notifications every frame.

## 4. Verify and document

Extend `workspace/tests/review/inspector.rs` under `crates/longhand/src`.
Keep the existing formatted-background and jump-once regressions.

| Check | Expected evidence |
|---|---|
| Hover A, Tab to B, leave A, Shift+Tab back | Only the current row connects. Preview preserves prose focus for hover and preserves selection and document scroll for both inputs. |
| Click or Enter, then leave and revisit the selected row | The highlight persists without a connector until the row closes or the text changes. |
| Scroll a wrapped passage through both edges | Arrow, dot and opposite arrow replace one another. A visible middle never gets an arrow. |
| Scroll Review, resize a split pane, change zoom | Endpoints follow their controls. No line crosses into another editor. |
| Edit, switch subjects, fold or remove a row, visit an unplaced item | No stale connector or preview decoration. |
| Click, select text or scroll through the painted path | Underlying controls receive input. |

Assert actual paint as well as state in the visual tests. Capture visible,
above, below and just-selected frames with a reproducible Rust fixture.
Check a scene and a Codex entry, including a long quote and a multi-location
issue. Update REVIEW-001 and the Review instructions in
`crates/longhand/manual/annotations.md` alongside the implementation.
Run `cargo nextest run --profile agent`, `cargo xtask lint` and `cargo lint-rs`.
