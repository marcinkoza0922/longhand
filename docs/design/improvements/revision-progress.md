# Revision progress (milestone 35, done)

[Unified review](unified-review/progress.md) supersedes the pass workflow and counting rules below.

A writer cuts 800 words, checks three scenes for dialogue and resolves
a plot hole. [Progress](../editor/writing-aids.md) shows what they
accomplished, even on a day the manuscript became shorter.

## Count the work

- Keep word goals as the default. In Progress offer **Revision** and
  choose a [pass](../revision-tools.md), scope and daily goal, such as
  three scenes reviewed or two findings resolved. Reflect that choice in
  the status bar. Let the writer hide streaks and finish projections.
- **Finish scene review** records an explicit decision for this pass,
  including for a scene that needed no edits. Show the reviewed count
  and the remaining scenes with a way to visit the next one. Reopening
  a review removes it from the completed count. Accepting revision marks
  leaves the review decision alone.
- Count a resolved [finding](../ui/views/findings.md) once by ID, even
  when several passages belong to different books. Show it when filtering
  to either book. Reopening removes its credit. Dismissals count separately.
- Show added, removed and net words side by side. The existing session
  totals measure changes between saves. Label them accordingly. A move,
  split or merge earns no words. Scope results to a manuscript only where
  the recorded data supports it.

## Decisions

**Words** and **Revision** share the Progress header. Revision uses
the editor’s active pass. Choosing one starts marking edits, as the
view explains. Stop the pass to see findings across passes. Switching
back to Words leaves a running pass alone. Each device keeps the view,
book filter, daily revision metric and target, and the visibility of
streaks and projections in the project’s local UI state. The word
goals in `longhand.toml` remain independent.
Deleting a pass saves its ID in `[revision] retired_ids` so a later
pass with the same name cannot inherit its work.

**Finish Scene Review** saves the open scene first. It appends one
decision to `stats/reviews/<scene>.jsonl`. The last line for a pass
decides, including when several decisions share a second.

```json
{"pass":"dialogue","at":"2026-12-16T17:00:00Z","decision":"finished","hash":"b3:36f5773b00a8a32a"}
{"pass":"dialogue","at":"2026-12-16T17:09:00Z","decision":"reopened"}
```

Finishing unchanged prose twice keeps the original date. A change to
the prose hash flags **Changed** and returns the scene to **Next scene
to review**, retaining its credit. Finishing the new text replaces that
credit with one for today. Reopening removes the credit. The log keeps
the earlier decisions. A title change leaves the hash alone. Changing
the ID moves the log. A split leaves the first scene changed and the new
one pending. After a merge, check the combined scene. Only existing
scenes count. The queue follows reading order, wrapping at the end,
with unplaced scenes last in Whole project.

A finding stores `status_pass` with `status_changed` in its own file,
so resolving or dismissing it needs only one write. A status repeated
under another pass keeps its credit where it was. The scope follows
the current locations of its passages.

New sessions add a `changes` array. Each entry totals `added` and
`removed` for one `scene` and optional `pass`, even if the net is
zero. The previous totals and `scenes` map remain. Sessions still
belong to the local day they started. Decisions use their own local
days. Book filters use the current membership of the recorded scene
IDs. Missing IDs make the affected book breakdown unavailable.
**All saves** includes changes with no pass. For earlier sessions
keep the project totals and the net by book where recorded. Show a
dash for a missing breakdown, including in a day with both kinds of line.

## Check the change

Check a day like the one above, a review with no typing, reopening
and finishing the same review twice, a renamed scene and a finding
spanning two books. Close and reopen the project between actions. Confirm
word goals and earlier session totals still agree with the original data.
