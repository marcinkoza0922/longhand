# Editing, recovery and feedback

These observations come from the [first-use walkthroughs](README.md).
The [session records](attempts.jsonl) give the complete inputs. The
shorter sequences below are independent checks on the same fixture.

## The same search can split the manuscript instead of the window

In `standard-compare` the writer searched “split”, pressed Enter and
picked The Lantern to open beside Arrival. In `standard-note`, they
wanted The ferryman. Searching “go to note” offered **Next comment or
suggestion**, which moved the caret to offset 42. After trying “notes”,
they repeated the earlier “split” shortcut, pressed Enter and typed
“ferry” expecting a picker.

The first result now read **Split file**. Enter immediately divided
Arrival. The new scene **Arrival 2** started with
`ferry<em>nobody</em> was waiting.` in the saved HTML. It also had a
new entry in the manuscript order and its own annotation file.
The label changed on screen. A writer reusing the previous sequence
could easily miss that change.

Repeat on disposable data with `cargo xtask ux run standard note`.
Compare these inputs with the same run omitting the first line.

~~~text
key right
key ctrl-shift-p
text split
key enter
text ferry
done
~~~

Moving one character is enough to select **Split file** in place of
**Split pane…**. The new paragraph now starts “ferryhe ship”. Make
the first result for “split” stable, offer **Split file at cursor**
for a specific query and show how to undo a file split immediately.
Test search ranking at the start, middle and end of a scene. In a
navigation task check that the manuscript and its order are untouched.

## Formatting drops the last selected character

The Vim tester used `w v e` to select “ship” in the first sentence of
Arrival. Ctrl+I tried to navigate forward. Choosing **Italic** in the
command palette styled **shi**. The tester noticed the error, undid the
change and extended the selection one character to compensate. Standard
and mouse saved the correct word immediately.

I reproduced the error in Vim without pressing Ctrl+I. Start
`cargo xtask ux run vim selection` and enter these lines.

~~~text
key w v e
key space ?
text italic
key enter escape ctrl-s
done
~~~

Repeat with `helix selection` and change the first line to `key w e`.
Check `book/manuscript/scenes/untitled-scene.html` in each run. Both
files start the paragraph with `The <em>shi</em>p came in`. The expected
result is `The <em>ship</em> came in`. Existing italics on “nobody” survive.
The Helix tester independently used `/ship` to select the search match
and formatted the entire word. The bad result depends on how the
selection was made.

In `crates/longhand/src/editor/modal.rs`, a forward motion stores the
range up to the head of the selection. The passage helper includes
the character under the block cursor. In `editor/formatting.rs`,
`toggle_inline` reads the underlying range directly. The Vim tester's
**Suggest change** correctly included the final character of “The”.

Test the saved output of **Italic** and **Bold** in both presets, in
both directions and for a single selected character. Include a word
ending in a multibyte character. Verify undo, the visible selection,
and unselected text on each side. Keep the ordinary insertion caret
case separate.

## A move can look undone while it is still pending

In `standard-order` the tester searched “move down” and pressed Enter.
Frame 0003 shows **Check continuity** asking whether Arrival should move.
The tester immediately tried to run “move item up”. Frame 0005 still
shows the original warning after that text was typed. After the last
Enter, The Lantern was **still first** in the binder and in
`manuscript/structure.toml`. Arrival stayed active throughout. The tester
reported success. This run demonstrates a missed confirmation. It
doesn't establish that the inverse operation failed.

The mouse tester dragged The Lantern, explicitly chose **Move anyway**
and clicked the confirmation's **Undo**. The file returned to its exact
original state. Vim and Helix confirmed both moves and restored the reading order,
though the file now represented each scene as its own section. Confirm
each change visibly and offer the same discoverable undo after both
pointer and keyboard moves. Check what happens to the next command while
a continuity warning is open.

## The status control hides the choices

The [open status menu](status.png) shows “Dr…” on the active cell.
Two choices in the menu read “Ou…” and “Re…”. The Vim tester guessed
correctly based on position between Draft and Final. The choice is
truncated even at 1280 × 820 with room beside the pop-up. Size the menu
to its contents independently of the cell. Test with longer custom
statuses. Keep the selected value legible when the column is narrow.

All three keyboard testers searched for “status” in the scene and missed.
Standard then tried the outline, found no Status column in the default
layout and recovered via the inspector. Mouse found the inspector
immediately. Helix searched for the inspector. All four saved
`status: revised` and preserved Arrival's
prose. Offer a scene status action that focuses this inspector field.

## Finding a flag a second time

Mouse, Vim and Helix marked the opening sentence as a TODO. All expected
to find it in Issues. The saved annotations have the correct quote and
all three preserved the manuscript text. Mouse went back, found a
matching warning triangle in the gutter and opened **Draft marks**.
Vim searched “todo” in the palette and stopped. There was no evident
jump from that list to the newly added mark. Helix went back and
recognized the gold outline and triangle in the prose. Standard
instead used a comment, which appeared at the top of Issues.

Offer **Show draft marks** for “TODO”, “flag” and “provisional” when a
scene is open. After marking a passage, show where it went and offer a
keyboard route to that list. Retest after reopening with several marks,
to distinguish finding a specific flag from seeing the original selection.

## A visible Resolve button and an unavailable command

Mouse chose **Resolve** directly in Issues and used the status filter
to find the closed comment. In the same view, Standard and Vim
searched for “resolve”. The corresponding command required a comment
in the editor. Helix tried tabbing to **Resolve** but Enter opened the
comment instead. All three keyboard testers ended up opening the
passage, using the editor command and returning to Issues to switch
to Closed. The same comment was still attached and marked resolved.

Check keyboard focus on the actions in the Issues detail pane and
provide the same **Resolve comment** command there when possible.
Verify which comment will be affected when the editor and Issues
have different selections.

## What else changed on disk

Removing and restoring the opening sentence left the original scene
HTML intact in all four runs. It also rewrote some
annotation and issue files, including surrounding text used to relocate
quotes. We checked the prose separately. A raw file count would have
made those reversals look like lost text. A useful follow-up is to
compare attachment targets after undo in a project with duplicate
phrases and existing orphaned comments.

## Other visual checks

- The top of Arrival was already clipped when opening the sample.
  At 110% zoom the entire first line and caret could disappear.
  Resetting zoom restored the original text size but still left the
  opening out of view. Compare `vim-zoom` frames 0000 through 0002
  and `mouse-zoom` frames 0004 and 0008. Keep the active line visible
  when reflowing text.
- In The Letter, mouse and Helix saw literal `[E. V.]{.smallcaps}`
  in the text. Standard saw asterisks around “nobody” in the Issues
  excerpt. Compare editing, feedback and reader views before deciding
  which forms of source markup to show.
- Selecting a dark theme moved it to the first row. The mouse tester
  clicked the old position for Light, then had to open the list again.
  Check whether the current theme needs to move when the list reopens.
- In `mouse-person` frame 0003, the **Believes otherwise** badge in
  Tobin's Knowledge section extended into the first fact's column.
  Helix saw it too. Allow space for the widest badge before wrapping
  the text.
