# Story continuity (milestone 28, done)

In *Harbour*, open *The Audience*. Mara suspects that Hale is her father.
The reader already knows from *The Summer House*. On the corkboard, move
*The Summer House* after *The Audience*. The preview shows that the reader
would now be unaware during the meeting. Cancel to keep the dramatic irony.

This answers [Does Mara know this yet?](novelist-review.md#does-mara-know-this-yet)
from facts the writer or an agent has entered. Longhand makes no inference
from the prose. A difference between the reader and a character may be
exactly what the writer wants.

## In a scene

The inspector’s **Continuity** section (on the **Story** tab) appears once
the novel has facts. It follows the scene selection in other views too. By
default it filters to facts relevant to the scene (changes here, conflicts,
stale or tracked facts, and active knowledge involving the scene’s POV or
mentioned entries), showing up to five at first. The writer can expand to
all facts or collapse the section. Each statement opens its form.

- The POV uses the [knowledge matrix](../ui/views/knowledge-matrix.md)
  at the scene’s step in story order. This includes changes anchored to
  this scene. Events have their own steps, even when a date ties. Without
  a resolved date the POV uses the manuscript order and says so.
- The reader uses the scene’s step in manuscript order, including events
  first depicted here. An unplaced scene has no reader position. A dated
  one can still show the POV. Without a POV only the reader is shown.
- A person with no history for this fact is **Unknown**. Before their first
  placed change they are **Unaware** unless an unplaced change makes the
  answer uncertain. Unplaced changes are counted. Different states
  taking effect at the same step are marked **Conflicting states**. The
  matrix’s last change supplies the displayed detail. A false statement
  is labelled separately.
- The effective change gives the belief, source and links to the scene
  or event. In reading order an event links to its first depiction. In
  story order it links to the scenes showing it. A fact’s tracked scenes
  are separate from the changes in what each person knows.

## Before moving

Dragging, Move to and moving up or down all plan the new structure in
memory first, for sections as well as scenes. Compare each existing
scene by ID in the two orders, including scenes crossed and those hidden
by a filter. Rebuild the timeline too, because reading order breaks ties.

**Check continuity** lists changed answers by scene, with the statement,
whose state changes, and before and after. A different source for the
same answer alone does not interrupt the move. **Cancel** leaves the order
and undo stack alone. **Move anyway** checks the comparison again and
writes the order as one undoable move. A move without changes goes through
immediately. The move never edits facts.

## Reviewing sources

**Track this scene** links the current prose to a fact through its existing
[source hashes](../file-formats/story-records.md). This works
with a manually entered fact and requires no agent. **Stop tracking**
removes that link. Tracking and acknowledging a fact request an immediate
local commit so History can supply the checked prose later.

**Review changes** compares each changed or deleted scene with the version
whose prose hash matches, walking the scene’s history in the background.
It follows [earlier IDs](research-and-history.md#history-across-names).
If the earlier text was never committed or the trail is ambiguous, the writer
sees that it couldn’t be found and, when available, the current opening.
The writer can visit a scene or edit the fact without clearing the warning.
**Still correct** checks that the comparison still applies, then uses
Mark up to date. Neither action changes the fact’s authorship.

The model tests are in `project/story/tests/continuity.rs` in the core,
the window tests in `workspace/tests/manuscript/continuity.rs` in the app.
