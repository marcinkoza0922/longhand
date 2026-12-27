# Splitting and merging scenes (milestone 21, done)

A scene that turns out to be two, or two that turn out to be one. By cutting
and pasting, the comments and marks on the moved text were orphaned.

## Split scene here

The text after the cursor becomes a new scene, right after this one in its
section (an unplaced scene's stays unplaced). In the Edit menu and the
editor's context menu; no key, as it is rare.

- The new scene has the status and the POV, and the first one's title with
  the next free number: "Arrival 2". It opens, with the cursor at its start.
- A scene break at the cursor goes, since the scenes' own boundary takes its
  place. There must be text on both sides of the cursor.

## Merge with next scene…

Joins a scene with the next one in its section, with a scene break between
them or without (it asks, in a [picker](../ui/keymaps.md)). In the Edit menu,
and in the binder's menu on a scene; it also works on the scene selected on
the [corkboard or in the outline](../ui/views/manuscript.md), and stays
there.

- The first scene's details stay. The second's fill in what it lacks;
  synopses are joined in reading order, goals added up and threads united.
  The writer chooses one status when they differ.
- **One scene.** Across all fragments, each nonblank POV, location and
  saved timeline placement must agree. A time relative to a fragment in
  the selection needs resolving first. The same rules apply to [binder
  combinations](../ui/binder.md#dragging). Grouping keeps separate metadata.
- **Only within a section.** The next scene over a chapter's boundary would
  move text between chapters, which is better done by moving the scene first.

## What goes with the text

[Planning fields](../improvements/manuscript-fields.md) stay on the first
scene on a split. When both scenes have different values for one field,
the writer chooses one answer before the merge. Escape cancels the merge.
References in other scenes and sections follow the remaining scene.

- **Annotations and findings' passages** go to the scene their text is in,
  anchored anew. One over the split stays with the first scene.
- **Footnote definitions** go with their references, to both scenes if both
  refer to one. On a merge, labels that clash are renumbered.
- **What refers to a merged scene** refers to the first one afterwards:
  events shown in it, changes of knowledge anchored to it, times relative to
  it, link targets.
- **After a split, they stay with the first scene**, and so does a passage
  whose text is gone: their text doesn't say which half they meant.
- **Nothing becomes [stale](../ui/views/README.md).** The words are the same,
  so records that were up to date with a scene are stamped for both.

## History, undo and words

- What is unsaved is saved first and committed, then each split or merge is
  one commit of its own ("Split “Arrival”: the rest is “Arrival 2”"), so
  either can be taken back from History.
- **Undo Binder Change** reverses a merge as a unit. Editor undo stays
  within one buffer. A split can be reversed from History.
- Words that moved between scenes count as neither written nor removed in the
  [session](writing-aids.md).

The files are `longhand-core`'s: `scene/compose.rs` cuts and joins the text
and says where each place went, `annotation/scenes.rs` takes the annotations
along, and `project/split_merge.rs` the rest. `workspace/split_merge.rs` has
the commands.
