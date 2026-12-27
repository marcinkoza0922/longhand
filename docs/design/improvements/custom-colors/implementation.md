# Implementation plan for custom colors

**Complete.** The release checks cover palette editing, restoration,
reopening, project isolation, failed saves and keyboard interaction
under Standard, Helix and Vim. The picker was inspected at 1280 × 820
and 900 × 640 in light, dark and custom high-contrast themes.

Read the [interaction spec](README.md) first. Follow the repository’s
`AGENTS.md`. Implement the steps in order. Each step ends with checks
that can run before the next one. Paths below start at `crates/`.
Keep existing edits in the working tree, especially the toolbar and its
tests. Check the current source before changing a call site.

## 1. Store the project palette

In `longhand-core/src/`, add a small `color_palette` module. Define the
eight immutable defaults from the spec once. Move the values from
`longhand/src/editor/draft/screen.rs` and re-export as needed. Give
each default a stable lowercase ID, e.g. `ink`. Add a defaulted
`color_palette` field to `Manifest` in `manifest.rs`, including
`Manifest::new`. Omit an entirely default section on serialization.

```toml
[color_palette]
use_project = true

[[color_palette.colors]]
id = "revision"
name = "Revision"
hex = "#FFE082"

[[color_palette.colors]]
id = "continuity"
name = "Continuity"
hex = "#90CAF9"
```

| Stored state | Choices shown | Manager action |
|---|---|---|
| Section absent | Original eight | Copy defaults on first edit |
| Project list active | Saved rows in file order | Restore sets `use_project` to false |
| Project list inactive | Original eight | Use project palette sets `use_project` to true |

Default the flag to false and the list to empty. Reject true with an
empty list. Restoring a saved palette changes only the flag. No project
format bump is needed. Existing readers can ignore this optional table.
Existing RGB values in the draft and annotations remain self-contained.

- Use `Slug::from_title` and `Slug::unique` in `id.rs` to generate an
  ID once. If a name yields no slug, use `color` as the base.
  Keep IDs across rename, recolor and reorder. Validate unique IDs,
  trimmed nonempty single-line names unique ignoring case, and unique
  opaque six-digit RGB values ignoring case. Require `#` on disk.
  Normalize newly entered values to uppercase. Validate both active
  and inactive rows on read and before saving. Identify the offending
  key or row on failure. Never silently replace malformed data.
- Add `Project::set_color_palette` alongside `set_goals` in
  `project/settings.rs`. Use `change_section`. Extend the
  `manifest/edit.rs` branch that calls `named_tables` to handle
  `color_palette` / `colors` by ID. Preserve comments and unknown
  keys through reorder. Avoid rewriting the full manifest.
- Retain the palette snapshot from when management opened. Refuse
  to overwrite a changed palette, including after a workspace refresh.
  Keep the form open on validation, conflict or write failure. Offer
  reload on conflict. Only publish the successfully saved result.

**Check** in `project/tests/settings.rs` or a sibling module. Cover an old
manifest with no section, the sample above, duplicate/invalid input,
unrelated concurrent edits, a conflicting list edit, comments on reordered
rows and unknown keys. Restore, reopen, reactivate and compare the entire
list. Assert the project format and scene and annotation files are unchanged.

## 2. Build the shared color controls

Use `longhand/src/` for the remaining code. Register a `color_picker`
module from `main.rs`. Keep pure color math, picker state, gradient,
swatches and management in small separate files. `workspace/palette.rs`
already handles the command palette. Leave it alone.

1. Model the original choice, current candidate, last valid RGB, raw
   hex input and touched state separately. Preserve semantic values
   such as Automatic and Mixed. Centralize strict hex parsing. The
   theme parser accepts shorthand and alpha, and `editor/draft.rs::color`
   accepts partial values. Enforce six digits before conversion. Guard programmatic
   input updates against recursive change events and caret jumps.
2. Use HSV over sRGB. For a pointer inside the square, saturation is
   normalized x and value is one minus normalized y. Hue runs from
   red through yellow, green, cyan, blue and magenta to red down the
   strip. Clamp coordinates, ignore zero-sized bounds and round RGB
   bytes only on output. Retain the last hue for gray and saturation
   for black so dragging back restores the shade. Keep the bottom red
   marker at the bottom while dragging.
3. Compose GPUI Kit Dialog, Popover, Button and Input. The vendored
   `gpui-component/src/color_picker.rs` offers palette and HSLA tabs.
   Implement the missing square and strip locally. Layer horizontal
   white-to-hue and vertical transparent-to-black gradients. Use six
   segments for the strip. Measure actual bounds, track drag through
   release outside the control and cancel capture on dismissal.
4. Retain inputs, focus handles and subscriptions once per open picker.
   Route keyboard and pointer changes through the same state transitions.
   Use stable element IDs scoped by target and swatch ID. Use the
   theme for chrome. Reserve literal colors for the color data.
5. Extract visible selection text using the marker logic in
   `editor/clipboard.rs` without touching the clipboard. Bound the sample
   once on open. Compose colors with `longhand_theme::Color::over` and
   measure with `contrast`. Share the actual highlight opacity with
   `editor/annotations/layer.rs` (currently 0.32). Keep all preview
   changes local. Never rewrite the editor buffer while dragging.

**Check** round trips for all defaults, primaries, gray, both red ends,
white and black. Test corners, drag outside, invalid paste, keyboard
steps and a partial `#2449` followed by `#244989`. The sample and buttons
stay in place. Confirm contrast warnings appear and clear.

## 3. Connect the workspace and formatting

- Let the workspace own the project palette. Pass a shared read-only
  view of it to the editors and bottom panel. Initialize on project
  open. Refresh on successful manager Save and manifest reload
  (`workspace/external.rs`). Include both panes, mounted Continuous
  draft editors and editors restored in `workspace/kept.rs`. Notify
  consumers and rebuild Highlights labels/order. Use the existing
  project commit scheduling after a successful change.
- Keep recents in `editor/draft/screen.rs` via the existing `ui_state.rs`,
  `workspace.rs` and `workspace/save.rs` round trip. Split the shared
  five-item limit so fonts stay at five. Store up to eight unique,
  successfully chosen RGB colors across tools. Filter duplicates
  at display time. Skip Automatic, inheritance, hover, failed saves
  and cancellations. Keep project data out of this personal state.
- In `editor/toolbar.rs`, replace only the color popup and its label
  lookup. Retain the existing toolbar indicator and selection handling.
  Reuse `editor/draft.rs` actions, `current_format`, `format_draft` and
  the existing subscriptions in `workspace/open.rs` and
  `workspace/reading.rs`. Capture the initiating editor, passage and
  text snapshot as in `on_highlight_color`. Check them before applying.
  Never retarget the focused pane.
- In `workspace/draft.rs` and `workspace/draft/render.rs`, replace
  `Panel::colors` and standalone color modes. Preserve pending changes
  in other fields when opening, returning or cancelling. Keep
  `color` and `highlight` as the draft property keys. The existing
  `draft::highlight` suppresses ink when theme colors are on. Resolve
  the proposed draft colors explicitly for the sample. Submit only
  changed properties. Preserve `Panel::save` style handling, use counts
  and undo. Move recent updates after successful commits. Guard the
  format notice with `DRAFT_FORMAT` and the pending operation.

**Check** direct and toolbar choices, caret typing, mixed selections,
style inheritance versus `auto`, combined text/background edits, theme
override, undo/redo and cancel after dragging. Check the same tasks in
Continuous draft, Focus mode via commands and the second pane.

## 4. Connect private highlights

The action names are easy to confuse. `scene_editor::HighlightColor`
edits text background. `scene_editor::ChooseHighlightColor` edits
private highlights.

- Replace the menu and chooser in `editor/highlight/palette.rs`.
  Keep `editor/highlight.rs` responsible for `highlight_target`, pen
  activation and `apply_highlight_color`. Preserve the stale passage
  check. Capture the intended action before focus moves.
- Use `longhand_core::annotation::HighlightColor`. The default Gold
  swatch remains `Gold`. Route new choices of its exact RGB to Gold
  for private highlights. Other custom values use `from_hex`. Preserve
  existing RGB Gold and legacy named colors on read and unchanged
  submission. Keep existing storage casing and merge rules.
- In `bottom_panel/highlights.rs`, sort by resolved label with a
  stable color identity tie-breaker. Keep selection by scene and mark
  ID when regrouping. Route recoloring via `BottomPanelEvent::EditHighlight`
  and `workspace/review.rs::edit_listed_highlight`. Preserve the open
  editor undo path and closed scene save path. Update recents only
  after success. Refresh via `workspace/review/feedback.rs`.

**Check** a custom pen across multiple strokes, overlapping strokes,
Shift erasing, Escape, a selected passage, a caret inside a mark,
panel recoloring with its scene open and closed, and a removed target.
Reopen the book. Verify unchanged prose and private marks excluded
from reader exports.

## 5. Finish palette management and verify

Implement [management and restoration](README.md#managing-and-restoring-the-palette)
as a working copy in the same dialog. Use explicit steps for the
manager and row editor. Escape goes back one step. Keep palette Save
separate from passage Apply. For **Add to palette…**, seed the row
editor with the candidate. Avoid offering Add to palette recursively.

Add GPUI interaction tests in `workspace/tests/custom_colors.rs`
registered from `workspace/tests.rs`. Reuse `setup_with_root`, `select`
and the input patterns from `workspace/tests/toolbar.rs`. Keep its
existing toolbar, Gold and Sky checks passing. Preserve debug selectors
or update the affected tests with equivalent assertions.

**Release checks**

1. Change Ink, remove Gold, add a custom color, reorder and save.
   Apply the custom color to a word and a private highlight. Restore
   and cancel. Restore and save. Reopen and verify the original eight
   exactly, unchanged content, pen and recents, then recover the saved
   custom list. Open another project and check isolation.
2. Check Tab, arrows, Enter, Escape, visible focus and selection return
   with Standard, Helix and Vim. Verify empty recents, long names,
   many rows and a failed save. Inspect light, dark and high contrast
   captures at normal and narrow widths. These sample commands open
   the direct picker.

   ```sh
   cargo xtask shot --theme 'Longhand Light' --keys 'ctrl-shift-p "text color" enter' scene:untitled-scene
   cargo xtask shot --theme 'Longhand Dark' --size 900x640 --keys 'ctrl-shift-p "text color" enter "#2449"' scene:untitled-scene
   ```

3. Update `longhand/manual/writing.md`, `annotations.md` and
   `configuration.md` for shipped behavior. Reconcile the
   [formatting](../draft-formatting.md), [highlights](../../file-formats/annotations.md#highlights)
   and [project layout](../../project-layout.md) docs. Mark this plan
   complete only after verification.
4. From the repository root run `cargo nextest run --profile agent`,
   `cargo xtask lint` and `cargo lint-rs`. Report test results, screenshot
   paths and any checks still outstanding.
