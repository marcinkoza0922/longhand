# Removing Previous Edits

Implemented. See the [current requirements](../../spec/README.md).
This replaces the approach to
[outstanding revision marks](unified-review/progress.md#outstanding-revision-marks).

## Decision

Retire Previous Edits completely. The old revision passes changed the
manuscript as the writer typed. Their marks let the writer keep or revert
those changes later. Ordinary editing today creates no such marks. In the
sample, a deletion beside “She let him” looks like a second cursor and
“Gulls quarrelled” looks like a problem to fix. Both changes are already
in the prose.

Leave the manuscript as written. Remove the marks and their decisions from
the editor, Review and Issues. Add no replacement panel, preference or
History category. Writers can still undo recent changes, compare saved
drafts in History, save cuts and scene versions, and use Suggesting for
changes that need a decision.

## Project files and breaking changes

- Retire the annotation kind, review type, actions and setting. Custom
  bindings to retired actions follow the usual unknown-command handling.
  Ignore obsolete mark settings. Leave unrelated bindings and layout
  choices intact. Provide no aliases.
- Let old `"kind":"revision"` rows load through the existing
  [unknown annotation kind](../../../crates/longhand-core/src/annotation/record.rs)
  and extra fields. Preserve IDs, authorship, dates, `original`, `pass`
  and other stored metadata on ordinary saves. Generic anchor handling
  still applies. Accurate placement and individual Keep or Revert are
  no longer supported. Original words may exist only in the annotation
  file, even if the project has Git history.
- No format bump, conversion, bulk acceptance, deletion on open or new
  recovery workflow. Do not convert records to suggestions, cuts or
  commits. Project archives keep the files. Manuscript exports and agent
  listings continue to exclude private records.

## Implementation order

The following steps form one change. Update
affected tests and numbered requirements with the behavior they cover.

### 1. Protect shared editing behavior

Keep shared undo behavior in [feedback history](../../../crates/longhand/src/editor/feedback_history.rs),
including step boundaries, [lost passage restoration](../../../crates/longhand/src/editor/feedback_history/passages.rs)
and replay of ignored proofreading decisions. Verify grouped undo and redo
with repeated text, a comment, a suggestion and an issue passage. Restore
the exact occurrence and leave earlier orphans alone.

Keep scene review progress actions registered independently of the marks
toggle. Preserve the Revision stage, review goals, older review logs,
document revision identifiers and returned DOCX tracked changes.

### 2. Remove all ways to see or act on a mark

- Remove the deletion bars, underlines, gutter and ruler marks, hover
  cards, click targets, previews and picker rows. Remove Previous Edits
  from View › Marks, the palette, settings, command availability and
  saved mark preferences. Retire `ToggleRevisionMarks`,
  `AcceptRevisionMark` and `RevertRevisionMark`. Keep the existing
  suggestion shortcuts and route them only to suggestions.
- Remove the [feedback query](../../../crates/longhand-core/src/project/feedback/query.rs)
  mapping and `PreviousEdit` review kind. Remove the Review fold,
  Issues filter, stage priority, detail views, placement and decision
  branches specific to that kind. Preserve placement for supported
  feedback. Check counts, badges, selection, navigation and empty states.
- Exclude unsupported kinds before building unplaced rows in
  [the inspector list](../../../crates/longhand/src/inspector/annotations.rs).
  A missing range can otherwise turn a retired record into an unnamed
  item. Check both placed and unplaced records with all marks visible.

### 3. Delete the tracking machinery

Remove mark snapshots, touched IDs, pending reverts and mark-only undo
steps. Delete the core revision helpers, `Kind::Revision` and the typed
`Annotation.pass` field. Keep `original` for cuts and scene versions.
Simplify `apply_edit` and its callers, attachment, split and merge,
cut restoration, collation and agent matches. Keep ordinary point anchors,
including reminders and insertion suggestions. Check entry validation
and agent permissions after removing the enum variant.

Replace obsolete fixture constructors in core, desktop, MCP and fuzz
targets. Use literal JSONL for the old-file test so no production code
needs to understand the retired kind.

### 4. Clean up the sample and documentation

Remove only the four revision rows in
[the sample scene](../../../crates/longhand-core/sample/annotations/untitled-scene.jsonl).
Leave its HTML and other annotations unchanged. Replace the sample test
that expects two passes with a check that no revision records ship.

Update the manual, help keywords, Review tooltip and export preview. Remove
links to the old section and direct ordinary draft comparisons to History.
Update [revision tools](../revision-tools.md), [sample novel](../sample-novel.md)
and active menu, editor and file format descriptions. Preserve milestone
history and link superseded plans to this decision.

| Requirements | Change |
|---|---|
| [EDIT-013](../../spec/editor.md#edit-013), EDIT-014, EDIT-018 | Drop visibility, special deletion anchors and Keep/Revert. Keep the rules for cuts and versions. |
| [REVIEW-002](../../spec/review.md#review-002), REVIEW-003, REVIEW-022, REVIEW-029 | Remove membership, decisions and stage ordering. Exclude unsupported records from feedback counts. |
| [AGENT-014](../../spec/agents.md#agent-014), [IO-017](../../spec/interchange.md#io-017) | Retain privacy guarantees for unsupported annotations. |

## Release checks

1. Open the sample with marks visible and hidden. Inspect
   the quay paragraph with the cursor elsewhere using `cargo xtask shot`.
   Confirm there is no bar, underline or corresponding gutter target.
   Other feedback remains visible and interactive.
2. Open an older project with a deletion, replacement, insertion and
   unplaced record. Check that opening leaves files untouched. Edit a
   nearby passage, save, reopen and verify the current prose, original
   strings and unrelated annotations. Check a project archive round trip.
3. With only old records, expect zero feedback from them. Mix in a real
   suggestion at the same location. Verify the count, keyboard acceptance,
   rejection and undo. Test old preferences and a custom keymap. Verify MCP
   cannot list or add retired records and exported prose contains no
   deleted words.
4. Exercise split and merge, cuts, scene version restore, scene reviews,
   proofreading undo and returned drafts. Run `cargo nextest run --profile agent`,
   `cargo xtask lint` and `cargo lint-rs`. Audit remaining references by
   meaning so unrelated revision and history features stay intact.
