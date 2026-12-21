# Coming back tomorrow (milestone 26, done)

The [novelist’s review](novelist-review.md#coming-back-tomorrow) asks how
to pick up a train of thought, fix a transition and try another ending.

## Next time

Leave one line at the cursor with `Ctrl+K J`. The scene shows it along
the bottom, with Jump and Dismiss. Saving another reminder replaces the
one shown and moves its point. Every save also appends a dated copy to
the [Inbox](../sections/notes.md#quick-notes), including when it is open
in the other pane. The Inbox is a record the writer can edit separately.
The reminder goes with the scene even if the Inbox moves. Merging two
scenes can bring two reminders together. Dismissing the newest reveals
the other.

## Reading through a change

[Continuous draft](../ui/views/manuscript.md#reading) lends the page to the regular
scene editor between two read-only excerpts. The reading list keeps its
place. Only one scene takes edits, with its own comments, revision marks,
undo history and save checks. The excerpts stop at the edge of the
section being read. A chapter can be read beside a scene already open
in the other pane, in which case that editor takes the keyboard.

## Scene cuts

**Move selection to cuts** saves a standalone Markdown copy with any
emphasis it needs and removes the passage in one undo step. **Save scene
version** keeps all the prose under a name and leaves it on the page.
Both are kept with the scene's [annotations](../file-formats/annotations.md).
They travel with the novel in archives and history. They contribute no
words to the manuscript or its exports.

**Scene cuts…** (`Ctrl+K C`) offers the open scene's copies, newest first.
The comparison shows the change that restoring would make, using the
same diff as History. Go to place follows the marker. Copy uses a selection
in the saved text or the whole copy. If the passage has lost its place or
the delimiters at the cut have changed, Copy still works. Restoring a
version replaces only the prose. The current prose is saved as a version
first. Restoring or undoing leaves the saved copies available.

Write the copy before removing or replacing prose, so a failed save
can never leave the only copy of a passage in the undo stack. Check that
the preview still matches before applying it. Undo and redo remember
annotation positions. A comment whose entire quote is cut stays with the
scene as an orphan. Restoring the passage can place it again. Story
references stay attached to the same scene ID and the usual staleness
checks apply.

The window tests in `workspace/tests/returning.rs` exercise these actions
through the editor and saved files. The core tests in `annotation/cuts.rs`
cover formatted selections and lost anchors.
