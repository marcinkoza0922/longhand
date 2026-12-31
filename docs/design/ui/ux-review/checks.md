# Reproducing the UX review

IDs refer to the [ranked findings](README.md) at `e06163b3`. These checks
describe observed behavior, including suspected defects. For intended behavior
see the [specification](../../../spec/README.md) and [style guide](../style-guide.md).

## Setup and limits

Use a disposable project. The examples below use `cargo xtask shot` with
its generated *Harbour* project, default 1280 × 820 size, scale 1, Longhand
Light and Standard keys. **Keep `--project` off these commands.** Some
sequences change saved text. The command prints the project directory,
so each result can be checked against its own saved history.

The walkthrough combined pointer and keyboard input, screenshots, saved
file comparisons and inspection of source, tests and in-app help. Smaller
windows included 900 × 640 and 640 × 400. We sampled dark and high-contrast
appearances. This was a Linux walkthrough with simulated input. It didn't
cover other operating systems, assistive technology, native file pickers,
remote services or finished export files. The review stopped at confirmation
for deletion prompts.

## Search and replacement

### UX-01

Open the manuscript’s combined **Draft**. Find `ship` across the project,
enable Replace, enter `boat` and confirm **Replace all**. The visible first
sentence still contains `ship`. Click in it, press Home, type `Today, ` and save.

```sh
cargo xtask shot --theme 'Longhand Light' --keys 'ctrl-shift-f "ship" click:275,566 click:366,615 "boat" ctrl-alt-enter click:791,225 click:387,375 home "Today, " ctrl-s' manuscript:reading
```

In the generated *Harbour* directory, inspect the two newest revisions.

```sh
git log -2 --oneline
git diff --word-diff=plain HEAD~1 HEAD -- manuscript/scenes/untitled-scene.html
```

The earlier revision records five replacements in three scenes. The later
one changes “The boat” to “Today, The ship”, “Boats” to “Ships” in the
notice and “boat” to “ship” near the end. The writer only typed the prefix.
[Replacement](../../../../crates/longhand/src/workspace/replace.rs) treats a
standalone scene as open. An inline scene in the combined Draft gets a
direct file update. The [inline editor](../../../../crates/longhand/src/workspace/reading.rs)
can still save its earlier text over that file.

### UX-02 and UX-03

These two runs stop at confirmation. In the first, leave **Entire project**
off and switch to *The Lantern* with the results for *Arrival* still open.

```sh
cargo xtask shot --theme 'Longhand Light' --keys 'ctrl-f "the" click:275,566 click:348,590 "our" click:88,258 click:933,593' scene:untitled-scene
```

Append `click:791,225` inside the quoted key sequence to confirm. History
records 15 replacements in one scene. The saved title is “Our Lantern”.
There is no need to race the search.

In the second, change the scope and immediately ask to replace all.
This one depends on timing. Waiting for results before submitting can hide it.

```sh
cargo xtask shot --theme 'Longhand Light' --keys 'ctrl-f "ship" click:275,566 click:348,590 "boat" click:364,566 ctrl-alt-enter' scene:untitled-scene
```

Append `move:9,10 move:10,11 move:9,10 move:10,11 click:791,225` to
let results settle under the dialog before confirming. Compare the counts
in the prompt, search panel and History. In both cases
[confirmation](../../../../crates/longhand/src/workspace/replace.rs)
reads the previous result count and execution rebuilds the
[search scope](../../../../crates/longhand/src/workspace/search.rs).
[EDIT-024](../../../spec/editor.md#edit-024) covers confirmation and undo.

### UX-04 to UX-06

For UX-04, the pointer moves give search time to return three results.
The first sentence starts with `The  came in`, with two spaces. Append
`escape ctrl-z` to check recovery. Compare the
[Standard bindings](../../../../crates/longhand/keymaps/standard.toml)
with the [search actions](../../../../crates/longhand/src/search_panel.rs).

```sh
cargo xtask shot --theme 'Longhand Light' --keys 'ctrl-f "ship" move:1,1 move:2,2 move:3,3 move:4,4 ctrl-shift-enter' scene:untitled-scene
cargo xtask shot --theme 'Longhand Light' --keys 'click:390,374 ctrl-f "ship"' manuscript:reading
```

The second run shows UX-05. Compare with `scene:untitled-scene`.
[Find](../../../../crates/longhand/src/workspace/search.rs) has no current
file for a combined Draft, even when the caret is in a scene. The scope
of [EDIT-022](../../../spec/editor.md#edit-022) is worth distinguishing
from the empty-result message.

For UX-06, search the standalone scene for `arrival` with Match case off,
replace all with `Home` and close Search. Try `Ctrl+Z` with focus in the
prose, then in the title. Compare the title with History. The
[search tests](../../../../crates/longhand/src/workspace/tests/search.rs)
cover prose undo and renames. The prompt describes one undo step for
the open document, a broader promise than the prose guarantee in EDIT-024.

## Export and collation

- **UX-07.** In a disposable *Harbour*, give both top-level part sections
  `role = "manuscript"` in `manuscript/structure.toml` before opening it.
  Run **Collate manuscript › Whole manuscript › Export collated draft…**.
  Change the book in **Manuscript**. Compare with selecting one book as
  **Scope** before export. The [preview](../../../../crates/longhand/src/export/proof.rs)
  uses the [collation root](../../../../crates/longhand-core/src/manuscript.rs)
  when overrides exist. The book picker alone doesn't supply that root.
- **UX-08.** Open `--export pdf:manuscript`. Compare the font control and
  [recorded font](../../../../crates/longhand/src/export/proof.rs) with
  `manuscript_layout` in the [renderer](../../../../crates/longhand-pdf/src/markup.rs).
- **UX-09.** In *Arrival*, add a TODO to paragraph three, open Word export
  and enter 40 under **Word limit**. The [preview warning](../../../../crates/longhand/src/export/dialog/preview.rs)
  counts TODOs by included scene, even for text beyond the cutoff.
- **UX-10.** The [interchange observation](../../../spec/interchange.md#observations)
  links the desktop export and separate media-copy tests.
- **UX-11.** Collate the whole sample and uncheck both parts. Try the first
  chapter and scene separately, then recheck their parent. Compare how
  [inclusion](../../../../crates/longhand/src/collation.rs) handles excluded ancestors.

## Planning, setup and help

| ID | What to compare |
| --- | --- |
| UX-12 | Open *The Letter*, press `Ctrl+Alt+V G` and compare the [view selection](../../../../crates/longhand/src/workspace/manuscript_doc.rs) with the [binder target](../../../../crates/longhand/src/workspace/binder_panel.rs). Cancel the rename or deletion. |
| UX-13 | Press `D` in Corkboard. Compare the [Display menu](../../../../crates/longhand/src/manuscript/corkboard/options.rs), the [manual](../../../../crates/longhand/manual/planning.md#the-corkboard) and [removal history](../../../spec/planning.md#design-history). |
| UX-14 | In Knowledge Matrix press Home, then Right. Compare the first row’s history with the [inspector](../../../../crates/longhand/src/workspace/story_info.rs), which takes the last recorded change. |
| UX-15 | Choose Admiral Hale’s aliases in **Select fact…**. Check `codex/facts/` for a new file. The [picker](../../../../crates/longhand/src/workspace/fact_groups.rs) distinguishes existing rows from new ones. |
| UX-16 | Open `calendar:calder` and press Tab twice. Compare the [visual editor](../../../../crates/longhand/src/story/calendar_editor/render_visual.rs) and converter at both widths. |
| UX-17 | Select the current dataset again. The [source picker](../../../../crates/longhand/src/workspace/datasets/controls.rs) rebuilds the query and clears the chart. |
| UX-18, UX-19, UX-35 | From Welcome, press Tab and Enter. Compare [focus order](../../../../crates/longhand/src/app/new_project.rs) and [preset changes](../../../../crates/longhand/src/app/new_project/codex_step.rs). Try Backspace and Enter with the project name selected. |
| UX-20 | Search Settings for `startup`. Compare [the instructions](../../../../crates/longhand/manual/settings.md#startup) with `startup_ignores_project_startup_table` in the [settings tests](../../../../crates/longhand/src/workspace/tests/settings.rs). |
| UX-21 | Compare **Remove** on `research:Bells.mp3` with **Remove attachment** on *Ideas*. Read the [deletion warning](../../../../crates/longhand/src/workspace/research/deleting.rs) beside the Related links. |
| UX-22 | Run `cargo xtask shot --theme 'Longhand Light' --size 1024x680 --beside scene:the-lantern manual:planning.md` with the binder open. |
| UX-23 | Go to **Settings › Key bindings › Press keys**. Compare the list of [command namespaces](../../../../crates/longhand/src/commands.rs) with the search bindings used for UX-04. |
| UX-25 | Compare the [AB button and tooltip](../../../../crates/longhand/src/search_panel/render.rs) with the [toggle action](../../../../crates/longhand/src/search_panel.rs). The tooltip ends with “gets the replacement so”. |
| UX-27, UX-28 | Open *Arrival* alone. Compare the [pane controls](../../../../crates/longhand/src/workspace/pane/render.rs) and [manuscript view commands](../../../../crates/longhand/src/workspace/manuscript_doc.rs) after switching to Outline and back. |
| UX-31 | Open *Bells.mp3* beside *Arrival*. Activate the prose pane, search Commands for `play recording` and compare with the audio pane active. |
| UX-32 | Press `Ctrl+Alt+V P` and open Review. Compare cancelling [the goal picker](../../../../crates/longhand/src/workspace/revision/progress.rs) with using Back after following a feedback count, as described in [Progress](../../../../crates/longhand/manual/goals.md#stage). |
| UX-33 | In Reading mode, press `W`. The [picker](../../../../crates/longhand/src/workspace/reading_mode/controls.rs) labels a count of ems as characters. The [layout](../../../../crates/longhand/src/workspace/reading_mode/pages.rs) multiplies by font size, so proportional text can fit many more characters. |
| UX-34 | Follow [copy_revision](../../../../crates/longhand/src/workspace/snapshots.rs) from the folder prompt to switching projects. |
| UX-37 | Compare [Types](../../../../crates/longhand/manual/codex.md#types) and [deleting](../../../../crates/longhand/manual/codex.md#renaming-changing-ids-and-deleting) with [the deletion checks](../../../../crates/longhand/src/workspace/codex/delete_type.rs). |
| UX-38 | Compare [Custom views](../../../../crates/longhand/manual/story.md#custom-views) with the [dataset tests](../../../../crates/longhand-core/src/views/tests.rs) for `custom.tension` and `custom.payoff`. |
| UX-48 | Compare the streak with [the test for three days excluding today](../../../../crates/longhand/src/progress/tests.rs). |
| UX-49 | Run `cargo xtask shot --theme 'Longhand Light' --size 900x640 --panel highlights view:issues` before scrolling the controls. |

## After the fixes

The screenshots and steps above record the original behavior. Repeat those
steps with these expectations.

- **UX-01, UX-05.** Find in the opening scene returns three matches in
  both views. After project replacement and the next save, *Arrival* starts
  with “Today, The boat” and retains the other two replacements.
- **UX-02, UX-03.** Switching to *The Lantern* gives 15 matches and names
  that scene in the prompt. Expanding the ship search to the manuscript
  gives five matches in three scenes even when submitted immediately.
  A changed set of edits invalidates an open confirmation.
- **UX-04.** With Replace unchecked, both shortcuts leave the text alone.
- **UX-06.** The prompt points to History for a title change. Undo applies
  to the prose in each open editor. See [EDIT-024](../../../spec/editor.md#edit-024).
- **UX-07.** From Whole manuscript, changing the book in Export updates
  the preview and output while preserving collation choices.
  See [IO-011](../../../spec/interchange.md#io-011).
- **UX-08.** Choose Tinos and then Courier Prime for manuscript PDF.
  Check the preview, embedded font names and recorded family. Switching
  to Word gives Times New Roman and Courier New respectively.
- **UX-09.** The 40-word sample omits the third paragraph's warning.
  Increase the limit to include that paragraph and the warning returns.
- **UX-10.** Open exported Markdown outside the project and verify the
  sibling `media/` files. Try conflicting media and retry after moving it.
  Check **Embed images** independently of Draft formatting in Word,
  OpenDocument and manuscript PDF.
- **UX-11.** Recheck *Arrival* alone and then *Port Calder*. Check the
  assembled documents after each action, export and reset.
- **UX-12.** Rename and Delete in Threads target *The Letter*. Cancel both
  and repeat with a binder filter hiding the scene.
- **UX-13.** `D` opens Display with no obsolete field picker.
- **UX-14.** The inspector agrees with the matrix at Home and at step eight.
  Switch order and compare again.
- **UX-15.** Cancel fact creation and check the count and disk. Confirm
  once and select the same fact again. Only one file should be added.
- **UX-16.** At 1280 × 820 and 900 × 640 check that AC and 24 are readable
  before and after Tab moves focus. Resize with the day length focused.
- **UX-17.** Choose Scenes again after grouping by Chapter. Keep the four
  groups, filters, column choices and chart.
- **UX-18, UX-19.** Select Series, genre and setting by keyboard. Change
  genre after clearing Main and adding a subtype. Verify both choices
  survive in the created project.
- **UX-20.** Search for startup and check the global setting against the manual.
- **UX-21.** **Delete file…** on *Bells.mp3* warns about the attachment
  and links from *The Crossing* and *Mara Voss*. Cancel. **Remove attachment**
  on *Ideas* should leave the recording in the binder.
- **UX-22.** At 1024 × 680 in a split and 640 × 400 in one pane, use
  **Chapters**, search and Back. Widen the pane and check the location.
- **UX-24, UX-26.** The confirmation excludes documents in Suggesting.
  When none are eligible the app asks the writer to switch to Editing.
  The [manual](../../../../crates/longhand/manual/writing.md#find-and-replace-in-the-project)
  explains the four search areas and the effect of enabling Replace.
