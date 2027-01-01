# Splitting and merging scenes (milestone 21, done)

A scene that turns out to be two, or two that turn out to be one. By cutting
and pasting, the comments and marks on the moved text were orphaned.

## Split file

**Split** moves the text after the cursor into a new scene, right after
this one in its section. An unplaced scene stays unplaced. The original
**Split file at cursor** command is now the primary action in the
[Draft header and Split menus](../improvements/drafting-actions.md).

- The new scene has the status and the POV, and the first one's title with
  the next free number: "Arrival 2". It opens, with the cursor at its start.
- A scene break at the cursor goes, since the scenes' own boundary takes its
  place. There must be text on both sides of the cursor.

## Merge with previous or next file…

Edit and the binder menu open the same preview as [dropping a document onto another](../ui/binder.md#dragging). The selected file keeps its identity. Prepend puts the neighbour first and Append puts it last. Both join the text at a paragraph boundary. Create folder keeps both files separate.

- The commands use adjacent files in the same section or sibling files without headings. On the corkboard or in the outline the writer stays there.
- Synopses are joined in reading order, goals added up and threads united. The writer chooses one status when they differ.
- Each nonblank POV, location and saved timeline placement must agree. Resolve any time relative to a fragment in the selection first.
- Story → Manuscript → Combine Folder into One File… stays visible. It opens the binder’s consolidation preview when the selection is a nonempty manuscript folder containing only compatible documents.

## What goes with the text

[Planning fields](../improvements/manuscript-fields.md) stay on the first
scene on a split. References in other scenes and sections follow the remaining scene.

- **Annotations and findings' passages** go to the scene their text is in,
  anchored anew. One over the split stays with the first scene.
- **Footnote definitions** go with their references, to both scenes if both
  refer to one. On a merge, labels that clash are renumbered.
- **What refers to a merged scene** refers to the selected one afterwards:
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
- **Undo Binder Change** reverses a split or merge as a unit. The
  confirmation offers **Undo** immediately. Refuse to overwrite later
  edits to the affected files. Editor undo stays within one buffer.
- Words that moved between scenes count as neither written nor removed in the
  [session](writing-aids.md).

The files are `longhand-core`'s: `scene/compose.rs` cuts and joins the text
and says where each place went, `annotation/scenes.rs` takes the annotations
along, and `project/split_merge.rs` the rest. `workspace/split_merge.rs` and `workspace/binder_panel/combine.rs` have
the commands.
