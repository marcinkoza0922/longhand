# Planning a long novel (milestone 27, done)

The [novelist’s review](novelist-review.md#where-did-the-subplot-go) asks
how far a reader goes between glimpses of a subplot. The
[corkboard and outline](../ui/views/manuscript.md#filtering-scenes)
answer the same question with cards or rows.

In *Harbour*, open the corkboard and pick **Draft** from Filter. Between
*Arrival* and *The Summer House* there is one other scene of 86 words.
Add Mara’s POV. Now the gap runs through *The Summer House* too. Switch
to the outline to see the same gap and sort by word count to compare the
matching scenes. Return to manuscript order to see the distances again.

- The project stays intact. The views filter the list they draw, keeping
  each scene’s place in the full book for moves, editing and undo.
- The filters are shared while this project is open. Compact cards,
  the choice of columns and each view’s legend are personal preferences
  stored in the project’s local UI state. There is no format change.
- An event can put a scene in a thread. Choosing the thread by its name
  in the legend or in the picker finds those scenes too.

The model test in `manuscript/model/filtering.rs` spans three parts and
over a hundred scenes. The window tests in
`workspace/tests/manuscript/planning.rs` cover switching views, working
side by side, editing, moving a filtered card and reopening a project.
For a look at the sample, run
`cargo xtask shot --keys 'c t f "mara" enter' manuscript:corkboard`.

Chapter synopses remain a proposal. [Story continuity](story-continuity.md)
checks what a move would change about the POV’s and reader’s knowledge.
