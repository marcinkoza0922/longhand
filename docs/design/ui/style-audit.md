# UI consistency audit

Reviewed 2026-12-23 at `e8f2a67` against the [style guide](style-guide.md).
The original review covered the sample novel and selected source paths.
The eight findings below have been addressed. Use the checks to review
future changes with both side panels open. Paths are relative to
`crates/longhand/src/`.

## Content and interaction

### 1. Disabled Timeline lanes changed the saved choice

**Both** now suppresses pointer feedback and ignores both clicks and the
cycle-lanes key. The previous choice stays selected. Start in **Story** with
**None**, choose **Both**, try **POV** and the cycle key, then return to
**Story**. Expect **None**. Repeat from **Reading** with a different choice.
See `story/timeline_view/toolbar.rs`, the guard in `set_lanes` and
`story/timeline_view/tests/view.rs`.

### 2. The Knowledge Matrix clipped the selected character

The fact column now yields space to a full character column beside the
reader. Below three column widths the reader scrolls too. Select a character
with Right, narrow the pane and move between characters. Check the whole
cell and heading, then read the fact and its status below the grid.
See `story/knowledge_view.rs`, `story/knowledge_view/grid.rs` and the
resize and arrow-key test in `story/knowledge_view/tests/keys.rs`.

### 3. Timeline and Findings lost titles and summaries

At 900 × 640, compare the event names in **Story** with the two columns in
**Both**. Dates and chapter positions move above the titles, leaving the
connectors aligned with the same rows. In Findings the kind moves above
the wrapping summary. Widen the pane and check that the columns return.
See `story/timeline_view/rows.rs` and `story/findings_view/render.rs`.

## Controls and typography

| Original inconsistency | What to check now | Implementation |
|---|---|---|
| 4. History modes looked like primary actions | Change scope with `s` and comparison with `d`. Only the corresponding group should change its selected fill. | `history_view/render.rs`, `choice_button.rs` |
| 5. **New scene** sometimes opened a prompt | Compare the Outline menu and palette (**New scene…**) with creation in a chapter’s Continuous draft (**New scene**). Multiple templates restore the ellipsis. The corkboard column action adds a scene immediately. | `workspace/palette.rs`, `workspace/structure.rs`, `manuscript/reading.rs`, `workspace/tests/manuscript/outlining.rs` |
| 6. An internal Export action looked like a link | In Word export, Tab from **Contact** to the quiet button. Enter and Space each open Settings with the contact search focused and no save prompt. | `export/dialog/render.rs`, `workspace/tests/export.rs` |
| 7. Labels used fixed 10 px type | Check **Unlinked**, **False**, and the fact builder’s field names against other compact labels. In a narrow matrix check the selected fact’s details. | `story/knowledge_view/grid.rs`, `story/knowledge_view/history.rs`, `workspace/fact_groups/builder_render.rs` |
| 8. Panel tabs had different pointer and selection cues | Switch binder, inspector and bottom tabs. Check the default pointer, persistent selected fill, separate focus ring, counts and inspector hide button. | `choice_button.rs`, `workspace/binder_panel/labels.rs`, `inspector/tabs.rs`, `bottom_panel/render.rs` |

## Navigation

History opens in the editor area. Project review and Search occupy the
bottom panel. The [story view map](views/story-switcher.md) records the
current binder, manuscript, menu and picker destinations. Check **Choose
story view…** against that map when moving or adding a view.

## Reproduce the review

Run from the repository root. Each command uses a fresh sample and prints
the paths to the captures. Keep both panels at their default widths.
The click positions assume the default 1280 × 820 window and scale.

```sh
cargo xtask shot --theme 'Longhand Light' scene:untitled-scene view:timeline view:knowledge view:findings manuscript:outline settings:Keyboard welcome
cargo xtask shot --theme 'Longhand Dark' --size 900x640 scene:untitled-scene view:timeline view:knowledge view:findings manuscript:outline settings:Keyboard welcome
cargo xtask shot --theme 'Github Dark High Contrast' --size 900x640 view:timeline view:knowledge view:findings
cargo xtask shot --theme 'Longhand Light' --keys ctrl-shift-h scene:untitled-scene
cargo xtask shot --theme 'Longhand Light' --keys 'click:509,82' view:timeline
cargo xtask shot --theme 'Longhand Light' --keys 'click:509,82 click:652,82 click:395,82' view:timeline
```

These checks use headless renders, source review and automated tests.
They do not cover every dialog, screen reader output or focus traversal
in a native desktop window.
