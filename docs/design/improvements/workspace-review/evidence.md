# Evidence for the workspace review

These checks support [Working in the manuscript](README.md). I used
Longhand `bebe67fa1c15`, the Standard keymap and the headless window on
Linux. The default size was 1280 × 820. I checked the rendered screens,
read the relevant handlers and compared the files for the write and
recovery cases. This was a task walkthrough, without participants or
timing measurements.

**Use disposable sample projects only.** Each command below creates its
own copy of Harbour. Leave off `--project` because several cases change or
delete files. The tool prints the screenshot and project paths. The
default scene, *Arrival*, has the ID `untitled-scene`. Coordinates depend
on the font and window size. For keyboard sequences, the quoted words in
`--keys` are text input. Separate keys such as `2 0 x` simulate typing.

Source paths below are relative to `crates/longhand/src/` unless specified.
The checks in italics describe proposed regression tests.

## Binder targets and recovery

~~~sh
cargo xtask shot --keys 'ctrl-1 home'
cargo xtask shot --keys 'ctrl-1 home delete'
cargo xtask shot --keys 'click:17,544 delete'
cargo xtask shot --keys 'ctrl-1 ctrl-f "corkboard" enter f2'
cargo xtask shot --keys 'ctrl-1 ctrl-f "corkboard" enter delete'
cargo xtask shot --keys 'ctrl-1 ctrl-f "corkboard" enter delete ctrl-z'
~~~

Home highlights Project. The click expands Editorial. In both cases
Delete removes *Arrival* immediately. With an empty result list, F2 opens
**Rename scene** for *Arrival* and Delete also removes it. I checked
`manuscript/scenes/untitled-scene.html` and `manuscript/structure.toml`.
After Undo, the manuscript and annotations directories matched a fresh
copy byte for byte. The filter was still active and the editor was empty.

`workspace/binder_panel.rs` resolves `Workspace::target` through
`BinderRef::parse` in `binder/refs.rs`. If the selection is absent or
cannot be parsed, it falls back to the open document. Group rows and
Editorial children can take that route. `workspace/structure.rs` uses
this target in `on_delete`, `on_rename` and `step`. A saved scene qualifies
for immediate deletion with [binder undo](../../ui/binder.md#undo).

*Test group, Editorial child, zero results and a valid scene with a
different document open. Assert which files, order and undo entries
change. Test the tree, context menu, palette and planning views separately.
Leave the text editor’s Delete key alone.*

## Editing and saving

~~~sh
cargo xtask shot manuscript:outline --keys 'right right right right space 2 0 x'
cargo xtask shot manuscript:outline --keys 'right right right right space 2 0 x enter'
cargo xtask shot --keys 'click:1065,359 ctrl-a 2 0 x click:595,203'
cargo xtask shot manuscript:outline --keys 'space "Test" escape'
cargo xtask shot manuscript:outline --keys 'right space'
cargo xtask shot manuscript:outline --keys 'right space enter'
~~~

The starting scene file contains `goal_words: 1500`, `title: Arrival`
and `status: draft`. The first three runs ended with `goal_words: 20`.
Escape after editing the title left `title: Test`. Status labels Draft
as “Now” while highlighting Idea, which Enter saved as `status: idea`.

In `manuscript/outline/editing.rs`, `typed` applies each valid intermediate
value. `finish` drops the input and its error. `inspector/editing.rs` also
applies every valid goal during typing. The outline’s `pick_status` adds
“Now” to the label without moving selection to that row.

*Pause past autosave between keystrokes, try invalid Enter, blur, Escape
and a corrected value. Check the saved file, inspector, other pane and
undo. Include dates, intentionally clearing a goal and a sorted row.*

## Finding views and opening panes

~~~sh
cargo xtask shot --keys 'alt-v'
cargo xtask shot --keys 'ctrl-1 ctrl-enter'
cargo xtask shot --keys 'right-click:110,221 escape'
cargo xtask shot manuscript:outline --keys 'ctrl-enter'
cargo xtask shot --size 940x640 manuscript:outline --keys 'ctrl-enter'
cargo xtask shot --size 940x640 manuscript:outline --keys 'ctrl-enter f6'
~~~

View lists Corkboard, Outline and Open to the Side. On the initial
*Arrival* row Ctrl+Enter reports that the scene is already open.
Cancelling the menu on *The Lantern* leaves it open in place of *Arrival*.
From Outline the split works at full width. At 940 px the two panes look
like one document being replaced until F6 switches back.

`binder.rs` builds the Project branch from matching sections and scenes.
Story Tools also matches view names. The context menu in
`workspace/binder_panel.rs` selects its row first, triggering preview.
`workspace/pane.rs` uses Back for an already open target. With both
sidebars up, `workspace/panels.rs` allows 160 + 220 px for their minimums
and 320 px per editor. `workspace/pane/render.rs` omits both headers when
only one fits.

*Start with no history. Choose a companion and cancel. Then split, resize
below and above 1,020 px, switch sides, close one pane and reopen the
project. Verify the cursor, selection, undo and focus in each pane.*

## Editorial and search

~~~sh
cargo xtask shot --keys 'click:17,544 right-click:90,571'
cargo xtask shot --keys 'click:17,544 click:89,570 "Mara" ctrl-s'
cargo xtask shot --keys 'click:17,544 click:89,570 "Mara" ctrl-enter'
cargo xtask shot --keys 'click:17,544 click:89,570 "Mara" escape escape'
cargo xtask shot --keys 'click:17,544 click:61,652'
cargo xtask shot --keys 'click:17,544 click:64,679'
cargo xtask shot --keys 'ctrl-t "style sheet"'
cargo xtask shot --keys 'click:17,544 click:89,570 "harbourguide" ctrl-enter ctrl-shift-f "harbourguide" alt-s alt-s'
~~~

The first menu offers manuscript creation actions. Only Ctrl+Enter
created `editorial/style.md` in the three “Mara” runs. A single Escape
displayed a warning in a separate run. Checks displayed two checked
rows for *Arrival* and counted one scene. Rules offered text templates.
Go to anything returned manual sections. The last run saved
“harbourguide” in the sheet and found zero matches under Everything.

`workspace/editorial.rs` dispatches row IDs directly to dialogs.
`workspace/checks.rs` and `workspace/rules.rs` open the other two.
`workspace/binder_panel/menu.rs` falls through to manuscript actions.
`workspace/pickers.rs` omits these destinations from Go to anything.
`crates/longhand-core/src/search/corpus.rs` defines Everything as
manuscript, Codex and notes. Planning fields also have their own scope.

*Open the guide beside prose. Edit, preview, save, edit again and switch
panes. Try an external edit, a broken generated block and closing a
project with a draft. Return to a selected sentence from Checks. Verify
its quote and scope before recording a finding.*

## Planning and tables

~~~sh
cargo xtask shot manuscript:outline --keys 'c'
cargo xtask shot manuscript:outline --keys 'right right right right right right right s'
cargo xtask shot manuscript:corkboard --keys 'f "mara" enter f'
cargo xtask shot --keys 'ctrl-shift-p "explore manuscript datasets" enter click:314,139 enter click:314,139'
~~~

The second run sorts by Threads out of sight. In the last run,
**Columns › Show all columns** followed by **Columns** shows no checks.
Choosing POV next leaves a single data column.

- `manuscript/outline/columns.rs` sends two presets, seven visibility
  actions, fourteen moves, sixteen width changes and eight wrap actions
  to the [picker](../../ui/keymaps.md). `picker.rs` opens a dialog.
- `manuscript/outline.rs` changes the selected column without scrolling
  horizontally. `manuscript/outline/render.rs` gives the table horizontal
  scrolling and draws a vertical scrollbar. The fixed-height toolbar in
  `story/toolbar.rs` scrolls independently.
- `manuscript/controls.rs` opens a picker per filter choice.
  `manuscript/corkboard/details.rs` uses Show and Hide for custom fields
  by code inspection. The sample lacked custom card fields.
- `workspace/datasets/controls.rs` checks explicit keys only.
  `crates/longhand-core/src/dataset/evaluate.rs` treats an empty column
  list as all available columns up to the limit for ordinary rows.

*Change three checkboxes in one opening, including the sorted column.
Return by keyboard, reopen the project and compare the displayed
columns with the checkboxes. Repeat with a moved custom field, enough
fields to scroll and two different card sizes.*

## Small windows and export

~~~sh
cargo xtask shot --size 940x640 --panel review
cargo xtask shot --size 1024x690 --keys 'ctrl-shift-h'
cargo xtask shot --size 1024x690 --export docx
~~~

Review and History reserve at least 260 px for the list
(`bottom_panel/review.rs`, `bottom_panel/history_view.rs`). Review at
940 px has about 120 px left for the proposal. Export has two separate
scroll areas in `export/dialog/render.rs`. The count explanation follows
the ending in `export/dialog/preview.rs`. The [export counting
convention](../submissions.md#implementation-decisions) can differ from
project progress. The observed totals alone give no evidence of lost text.

*With both sidebars visible, read the full proposal before accepting it,
compare a revision with the current draft, then identify included scenes
and the word-count convention without resizing the window.*
