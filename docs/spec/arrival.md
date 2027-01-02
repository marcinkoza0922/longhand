# Arrival highlights

### UI-023

The following actions MUST cue a unique visible destination with a brief
themed tint. The cue MUST stay off when the action does not identify one
of several visible copies. The tint starts immediately and eases out
over 450 ms. Reduced motion MUST hold it still for the same interval and
then clear it.

- A passage jump that marks a passage in the editor.
- **Show in folder** in Corkboard or Outline.
- Structural binder undo and its **Reveal** action through a filter.
- A Timeline order switch that moves the retained selection.
- An existing fact chosen in the Knowledge Matrix.
- A specific issue opened in Issues.
- A saved research detail opened from a relation or picker.

The underlying navigation owns selection, focus and scrolling. Ordinary
selection, refresh, view restoration and automatic following MUST NOT
start a cue. A new selection, an edit to the target or a superseding jump
clears it.

Evidence includes the [shared fade test](../../crates/longhand/src/arrival.rs),
[planning](../../crates/longhand/src/workspace/tests/manuscript/overview.rs),
[binder](../../crates/longhand/src/workspace/tests/binder.rs),
[Timeline](../../crates/longhand/src/story/timeline_view/tests/view.rs),
[Issues](../../crates/longhand/src/workspace/tests/review.rs)
and [related research](../../crates/longhand/src/workspace/tests/research/pdf.rs).
