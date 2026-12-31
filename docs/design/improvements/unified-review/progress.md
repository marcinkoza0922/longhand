# Progress and previous revisions

[Specification](README.md) · [Stage effects](stages.md) · [Previous progress design](../revision-progress.md)

## Remove the pass requirement

Retire the entire named Revision Pass workflow. Remove active-pass state,
pass selection, creation, color settings, automatic edit marking, pass
management, bulk acceptance, special pass navigation, palette entries,
default bindings, startup restoration, status bar indicator and pass filters.
Remove the choose-a-pass prerequisite from all scene review and goal paths.
No invisible default pass. No new marks on ordinary edits.

Keep the ability to see what changed through [History and snapshots](../snapshots-and-backups.md),
experiment through scene cuts, review proposed changes through Issues and
record a completed read even if a scene needed no edits. A writer can use
each independently.

## One current decision per scene

Use **Mark scene reviewed**, **Reopen scene review** and **Next scene to
review** in Story, the palette and the scene’s Review inspector. In
Continuous draft these commands use the active scene.
An entry’s existing **Approve agent item** confirms provenance. Keep these
actions scoped and distinguish them in palette results.

Extend `stats/reviews/<scene>.jsonl` with pass-free decisions. Preserve
historical lines verbatim. Store UTC timestamps using the existing helper,
and the existing saved prose hash on finish. Illustrative records follow.

```jsonl
{"at":"2026-12-26T15:30:00Z","decision":"finished","hash":"b3:36f5773b00a8a32a"}
{"at":"2026-12-26T16:45:00Z","decision":"reopened"}
```

Use the last valid decision in file order, including any earlier records
with a pass key. Ignore the key for current state. This deterministic
rule collapses earlier independent decisions. Do not require a matching
pass definition. Unknown or malformed lines must survive and be reported.

| Last decision | Current state | Next scene to review |
|---|---|---|
| None or reopened | Pending | Include |
| Finished, saved hash matches | Reviewed | Skip |
| Finished, prose differs | Changed since review | Include |

Save the active scene first and check disk before recording. If saving
fails, leave the decision unchanged. Repeated Finish on the same saved text
keeps the original date, including across midnight. Reopen removes completion.
Finishing changed prose replaces that scene’s completion date. Show dirty
prose as changed while it differs. Undo to the reviewed text restores
Reviewed. Changes to title, scene status, stage, comments or pending
suggestions do not invalidate a review. Accepting a prose change does.

Use the current Progress scope and reading order. Include unplaced scenes
last for Whole project. Start after the current scene, wrap once, and
explain when only that scene or none remains. Never auto-finish a scene
at the last page. Follow ID changes. On split recheck the first scene’s
hash and start the new scene pending. On merge recheck the survivor and
drop the removed scene from current totals.

## Progress dialog

Keep Progress in its existing dialog. Preserve keyboard dismissal, the
selected manuscript and **Words** detail. Rename the secondary detail
**Review**. Replace the pass picker with the independent **Stage** control
and show one compact summary above the selected detail. Avoid duplicate
metrics when the selected detail already leads with them.

- Keep goals for **Scenes reviewed** or **Issues resolved** per day. The
  local metric and target remain independent of Stage. Session counts,
  words added, removed and net, streak and projection preferences survive.
  Stop writing pass IDs on sessions and issue decisions.
- Count each scene’s latest completed review on its local day, including
  changed scenes as historical work. Show current reviewed, changed and
  pending separately. Calculate remaining as changed plus pending. Reopening
  removes current credit. Do not count each historical pass.
- Count each resolved issue once by ID on its latest resolution date.
  Dismissed is separate. Reopening removes that credit. Match the page’s
  book membership, including an issue once in each affected book and once
  project-wide. Include an entry-only issue in Whole project.
- Count accepted and rejected suggestions as decisions. Count a resolved
  comment by root. Show totals in scope, with dated activity only where
  a decision time exists. Never use creation date as a guessed decision
  date. Keep automatic results separate and label partial coverage.
- For Plan count nonblank scene synopses and current Idea or Outline
  scenes against all scenes in scope. For Complete show project snapshot
  scope explicitly. A click on a feedback count opens the matching Issues
  scope and outcome. Close Progress first and preserve the document in Back.

## Outstanding revision marks

The following design was superseded by [Removing Previous Edits](../remove-previous-edits.md).

Keep former marks with their original text, placement, author and date.
A mark already changed the manuscript. Converting it to a pending forward
suggestion would reverse the meaning of acceptance.

Show **Previous edits** only where these marks exist, in Issues and Review.
The card compares **Before** and **Current**. **Keep change** removes the
mark and leaves the current text. **Revert change** restores the original
and removes the mark. Reuse the existing undo snapshots for both. Validate
that the reviewed location and text still match before reverting, including
zero-width deletions. An unplaced mark exposes its original text for
copying and allows manual placement. Never apply it to a nearby match
without confirmation. No new pass machinery or permanent empty section.

## Tests

Check a scene with no edits, a changed scene, reopen and finish on the same
second, two old passes, a split, a merge and an issue spanning two books.
Check a day with negative net words. Ensure unplaced marks and prior
deletions are recoverable after restart. Keep regression coverage for undo
of retained marks, inspector choice, progress keyboard shortcuts and
`stats/reviews` refresh from another process.
