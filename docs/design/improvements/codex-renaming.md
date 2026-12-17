# Renaming from the Codex (milestone 38, done)

When Mara Calder becomes Mara Kader, offer **Review mentions…** on saving
the entry. The writer can keep the new name in the Codex without changing
a word of the manuscript. Keep **Change ID** separate.

## Decide which mentions qualify

Use the [links](../editor/entity-links.md) for the old name and aliases
before rebuilding them. Preserve that mapping through autosaves so typing
a name does not trigger a series of partial renames. Offer one review
after the writer finishes the field. An agent’s change can prompt review
but can never apply prose edits.

- Start with the linked full name and each explicitly mapped alias.
  Show old and new spellings together. “Calder” on its own needs its
  own mapping. A removed alias has no automatic replacement.
- Respect manual links, links to other entries and **Don’t link here**.
  Skip ambiguous names. A link with different wording, such as “the
  captain”, conveys identity without promising that wording should change.
- Keep possessives, capitalization, punctuation and emphasis around
  each name. Show context for each proposed change. Group the results
  by book and scene, with unplaced scenes separate. Start with the
  active book selected and show counts in the others.

## Review and apply

Choose individual occurrences or select a group. Show a final count.
Recheck the entry, prose and overrides before making a change. Flag any
stale matches for review. Apply the selected replacements with the save,
annotation, revision pass and checkpoint behavior of
[Replace all](../editor/find-replace.md#replace). Leave notes, other
entries, proposals and saved cuts alone. Offer Find in Project for
checking other uses of the old name.

**Check** two Maras, a shared surname, curly possessives, a suppressed
link, a linked nickname and a formatted mention in the sequel. Cancel,
retry, edit a match in the other pane and accept a subset. Verify history,
annotation positions and the remaining links after reopening.

## Implementation decisions

- Keep each entry’s original spellings and linker in the open workspace.
  Compare the previous cards with the new Codex on every refresh. This
  covers the sheet, binder, accepted proposals and changes on disk.
  Finish a field with Enter, Save or by leaving it. Adding or reordering
  aliases alone needs no review.
- Offer **Review mentions…** and **Keep prose** without taking focus.
  Cancel and Find in Project keep the offer until the project closes.
  Applying a selection finishes the review. A future rename starts
  from the spellings then on the sheet.
- Match with both the original linker and one using the original names
  alongside the other entries as they are now. The same passage must
  link to this entry in both. Map aliases by spelling, never by position.
  The writer can choose any current spelling on the entry.
- Use the active manuscript, falling back to the other pane, recent
  documents and then the first book. Unplaced scenes always start clear.
  Save both panes and check the whole selection before the first edit.
  A stale selection requires a new review. Change open scenes through
  their editors and preserve one undo step per scene.
