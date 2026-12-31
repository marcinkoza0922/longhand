# Suggestion previews in Review and Issues

The writer needs to read both versions and decide whether to change the
draft. Start with the expanded suggestion in the Review inspector. Use
the same presentation in Issues, where the writer can make that decision
from the project list.

## 1. Show each version once

In `crates/longhand/src/story/issues_view/detail.rs`, replace the call to
`diff_view::prose` in `text_preview` with a stateless vertical preview.
Keep the existing source order for Before (expected quote, then anchor)
and use the replacement for After. A header excerpt can be shortened or
contain surrounding context, so show the complete wording in the detail.

**Before**
**came running** down the steps

**After**
**hurried** down the steps

Tighter, and it keeps the rhythm of the line.

Use the reading font, normal wrapping and the same left edge for both
passages. Preserve paragraph breaks, punctuation and whitespace. Use
`longhand_core::diff::words` to identify changed spans and apply a subtle
theme highlight to those spans only. Use plain text when the comparison
cannot preserve the full passage. Omit line numbers, signs, the Prose
heading and colored rows.

For an insertion, show “No text here yet” under Before. For a deletion,
show “Remove this passage” under After. Distinguish an empty replacement
from missing data. Keep the existing availability message for unavailable
content and the decision rules in [REVIEW-018](../../spec/review.md#review-018).

In `inspector/review/detail.rs`, keep the compact quote and replacement
when collapsed. When expanded with a complete preview, show the author,
field and applicable status in the header. Suppress the duplicate wording
for both live marks and saved notes. Keep the header focusable and retain
the passage preview on hover and focus. Place the explanation immediately
after After, once, using the existing evidence deduplication. Check the
Issues detail separately because its list and selected item can appear
side by side.

## 2. Align the actions

Update the shared `decision_buttons` in `story/issues_view/detail.rs`.
Give the two button wrappers equal flexible widths and make each button
fill its wrapper. Align the outer edges with the passages and match the
gap in the navigation row. Use outlined GPUI Kit buttons with a green
check and **Accept**, and a red X and **Reject**. Use semantic theme
colors for icons and labels where contrast permits. Fall back to the
standard foreground for legibility and use the built-in disabled style.

In the inspector, place **Show in Issues** and **Jump to** below the
decisions with quieter styling. Keep the existing availability rules.
When both rows fit, align their centers and edges. Stack controls in
reading order when the labels and icons would crowd each other. Test
the actual inspector width and enlarged text before choosing a minimum.
Keep the existing action IDs, handlers, shortcuts and focus order.

## 3. Check the scope

The shared buttons also serve record suggestions. Check those layouts
with the new controls. For this pass, keep the record comparison in
`bottom_panel/diff_view.rs` for structured fields and file changes.
The annotation preview covers the screenshot. History, snapshots and
incoming changes also use the general comparison renderer.

## 4. Verify and document

- Extend `workspace/tests/review.rs` with an expanded text suggestion
  in each view. Check the complete Before and After text, one explanation,
  and the absence of duplicate wording in the expanded inspector header.
  Exercise a shortened excerpt, insertion, deletion, multiple paragraphs,
  punctuation, Unicode and a long unbroken word.
- Use debug bounds to check equal button widths, shared edges and no
  clipping. Keep the narrow record comparison test. Check keyboard
  navigation, acceptance, rejection, undo, read-only review, conflicting
  targets and resolved suggestions. Run the existing annotation tests.
- Capture collapsed and expanded Review and Issues with `cargo xtask shot`.
  Check the screenshot example at roughly 321 px panel width, a wide
  layout and larger text in light and dark themes. Inspect focus, hover,
  disabled controls and contrast with a custom palette.
- Update REVIEW-018 and its tests with the writer-visible comparison
  behavior. Update the Review section of `crates/longhand/manual/annotations.md`
  and the earlier [inspector plan](review-inspector.md) when implementing.
  Keep the mouse-over card instructions specific to that card.
- Run `cargo nextest run --profile agent`, `cargo xtask lint`,
  `cargo lint-rs` and `git diff --check`.
