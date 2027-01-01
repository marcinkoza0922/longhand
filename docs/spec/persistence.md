# Saving and external edits

An editor can hold changes ahead of the project model. The model records the last
loaded or saved version of a file. Disk can change independently. A local save
concerns project files. [History](history.md) covers commits and backups.

## Save transitions

### SAVE-001

The workspace MUST track save status per pane. A document in the
other pane can be in conflict while the active document is saved.

| State | Meaning | Next action |
|---|---|---|
| Saved | Last operation succeeded or no outstanding edit | Edit or follow a disk change |
| Pending | Local changes await a write | Save, or wait for autosave where enabled |
| Conflict | Longhand detected a competing change | Resolve or discard |
| Failed | Validation or writing failed | Correct the cause and retry, or discard |

### SAVE-002

Editing ordinary scene prose, a note or an autosaved Story record
MUST schedule a save after 800 ms of quiet. A further edit restarts the delay.
Editing a Codex entry’s fields or body MUST mark it pending without scheduling
autosave. Explicit **Save** on an edited entry MUST use the Codex save flow
and return to viewing after success. A pending entry MUST defer the
[idle commit](history.md#history-003) in either pane.

### SAVE-003

**Save** MUST finish active manuscript cell edits, flush typed
suggestions and accept pending inspector text as applicable. A suggestion that
cannot be saved MUST retain its input and block navigation. Changing the source
externally during a typed suggestion MUST mark that draft stale.

### SAVE-004

For each modified scene, including each edited document in a
combined Draft, the workspace MUST save prose first, annotations against that
prose next and issue passages last. It MUST update pending scene metadata after
the document save succeeds. A metadata write failure MUST leave the affected
edit pending for retry.

### SAVE-005

A save MUST report a competing disk change as Conflict and other
write or validation errors as Failed with the reason. A failed scene write MUST
leave the old saved prose in the model so retrying the same change writes again.
A successful scene write MUST refresh word counts and mentions and reattach
anchored feedback. Separate files can succeed independently.

## File boundaries

### SAVE-006

Atomic replacement MUST create a new temporary file beside the
target, write and sync it, then rename it over the target. A failure MUST
report the error and attempt to remove only the temporary file it created.
Checked replacements MUST also verify the expected file text or absence after
syncing, rejecting links and other nonregular destinations.

### SAVE-007

Before replacing changed scene prose through an ordinary save, the
project MUST compare the existing file with the last loaded or written text.
A mismatch or missing file MUST stop the write even if the watcher has
yet to report it.

### SAVE-008

Changes to goals, language and versioning settings MUST edit the
latest valid manifest text, retain unrelated settings and comments, and reject
concurrent changes to keys being updated. Palette edits MUST check the whole
palette. Saving manifest text MUST reject a different project UUID.

## Following the folder

### SAVE-009

With a working watcher the app MUST follow the project recursively
and coalesce relevant events until a quiet 200 ms interval. It MUST ignore
reads, Git internals and exports. Ordinary hidden, build and editor scratch
paths are filtered, with special handling for Research and `.gitignore`.
Watcher startup failure MUST be logged and allow editing to continue.

### SAVE-010

Refresh MUST distinguish changed contents from notifications of
Longhand’s own matching writes. It MAY skip stable files using their metadata.
Reformatting equivalent manifest TOML alone MUST NOT count as a settings change.
When an existing scene or manifest becomes unreadable or invalid, refresh MUST
report the file problem, keep the last usable version in memory and accept a
subsequent repair. New and removed documents MUST update the affected views.

### SAVE-011

When a typed suggestion is in progress, [SAVE-003](#save-003) takes
precedence over the reload and conflict rules in SAVE-011, SAVE-012 and SAVE-019.

An externally edited open document with no unsaved changes MUST
reopen in place, retaining the cursor where possible. A saved sheet MUST also
follow changes to its type or an inherited type. A clean document that
disappears MUST close with a notice.

### SAVE-012

If the open file still exists and changes while locally edited,
Longhand MUST cancel its pending autosave, mark Conflict and suppress ordinary
saves until resolution. An inspected scene with pending metadata MUST also
conflict when its file changes, even from a Story view.

### SAVE-013

For a conflicting scene, **Reload from disk** MUST reread the
scene and its annotations and discard local changes including the inspector’s.
**Keep mine** MUST explicitly replace the prose, still process annotations and
passages, and apply pending inspector edits. A resolution failure MUST be
reported.

## Concurrent scene annotations

### SAVE-014

A three-way merge MUST match annotations by ID against the last
read set. Preserve independent additions, take one-sided changes and remove
unchanged records deleted on the other side. Merge position separately from
content so moving a comment through typing can coexist with an external
resolution. Preserve disk order and append local additions.

### SAVE-015

When folding a watcher update into the active scene editor, the
merge MUST prefer the local record when both sides edited it and discard replies
whose parent disappeared. A conflicting change first discovered **during
save** MUST stop the write if the same record changed differently on
both sides. A newly malformed or unexpectedly removed previously populated
annotation file MUST also block that write. Once the annotations save, the
editor MUST receive the merged result even if writing issue passages then
fails. The failure MUST still be reported and retrying MUST preserve the
merged annotations. This applies to a single document, each edited document
in a combined Draft and **Keep mine**.

## Leaving and recovering

### SAVE-016

Before switching documents the app MUST try to finish the current
edits. For a missing file, [SAVE-019](#save-019) applies. Otherwise pending
Codex edits MUST offer **Save**, **Discard** and **Cancel**.
Unresolved conflicts and failed saves MUST require explicit discard to proceed
without saving. Cancel MUST leave the writer with the current document.

### SAVE-017

Closing or replacing a project, closing its window and user-initiated
Quit MUST check both panes, returning to any unresolved document and repeating
the check after each decision. Export and snapshot creation MUST stop if either
pane cannot finish saving. Deleting a document MUST check its unsaved changes
and recheck before deletion.

### SAVE-018

Normal shutdown MUST attempt to finish the writing session, persist
UI state and commit. On reopening, a nonempty session left in local UI state
after interruption MUST be submitted to the session log. These records contain
writing statistics. They do not recover unflushed prose.

### SAVE-019

If an open file disappears with unsaved edits, Longhand MUST keep the
editor open and pause ordinary saves whether refresh or save detects it
first. **Recover edits…**, **Save** and attempts to leave MUST offer
**Save a copy**, **Discard** and **Cancel**. Cancellation or a failed
copy MUST keep the edits available. Discard MUST drop them. Neither
choice may recreate the original.

**Save a copy** MUST write the pane’s current edits in a uniquely named
`Recovered-` folder at the project root, show the location and only then
allow leaving. Include edited scenes in combined Draft, pending scene
metadata and scene annotations. The folder MUST travel in project archives.

### SAVE-020

Opening or refreshing a project MUST generate a missing `manuscript/longhand.css`
from project styles. A style change MUST update an unchanged generated copy.
Longhand MUST report and preserve an externally modified stylesheet until
the writer moves it aside or restores the expected content. Background
snapshots MUST leave the stylesheet alone.

## Evidence

| SAVE | Implementation | Representative tests |
|---|---|---|
| 001–005 | [Save](../../crates/longhand/src/workspace/save.rs), [combined Draft](../../crates/longhand/src/workspace/reading.rs), [inspector](../../crates/longhand/src/workspace/inspector.rs) | [typing_autosaves_after_a_pause](../../crates/longhand/src/workspace/tests.rs), [editing_a_sheet_requires_save_and_marks_it_human](../../crates/longhand/src/workspace/tests/codex.rs) asserts explicit save, [failed_save_keeps_the_input_and_blocks_navigation](../../crates/longhand/src/workspace/tests/annotations/suggesting.rs) |
| 006–008 | [File operations](../../crates/longhand-core/src/fsutil.rs), [scenes](../../crates/longhand-core/src/project/scenes.rs), [settings](../../crates/longhand-core/src/project/settings.rs) | [saving_again_after_a_failed_write_writes](../../crates/longhand-core/src/project/tests/scenes.rs), [settings_follow_fresh_text_and_refuse_conflicting_or_broken_edits](../../crates/longhand-core/src/project/tests/settings.rs) |
| 009–013 | [Refresh](../../crates/longhand-core/src/project/refresh.rs), [watcher](../../crates/longhand/src/workspace/external.rs) | [broken_files_are_reported_and_the_old_version_kept](../../crates/longhand-core/src/project/refresh/tests/external.rs), [the_document_beside_can_be_in_conflict](../../crates/longhand/src/workspace/tests/panes.rs), [keep_mine_writes_the_inspectors_edits](../../crates/longhand/src/workspace/tests/leaving.rs) |
| 014–015 | [Merge](../../crates/longhand-core/src/annotation/merge.rs), [save checks](../../crates/longhand-core/src/project/annotations.rs), [editor updates](../../crates/longhand/src/workspace/save.rs) | [moving_in_our_prose_is_not_a_change](../../crates/longhand-core/src/annotation/merge/tests.rs), [an_annotation_written_between_refreshes_merges_on_save](../../crates/longhand/src/workspace/tests/external.rs), [partial saves, combined Draft and Keep mine](../../crates/longhand/src/workspace/tests/stateful/failures.rs) |
| 016–018 | [Leaving](../../crates/longhand/src/workspace/leave.rs), [window](../../crates/longhand/src/app/leave.rs), [sessions](../../crates/longhand/src/workspace/writing.rs) | [closing_with_unsaved_edits_asks_first](../../crates/longhand/src/app/tests.rs), [a_conflict_found_at_the_last_moment_stops_it](../../crates/longhand/src/workspace/tests/deleting.rs), [a_session_left_by_a_crash_is_written_on_open](../../crates/longhand/src/workspace/tests/writing.rs) |
| 019 | [Recovery](../../crates/longhand/src/workspace/save/recovery.rs) | [deleted_scene_keeps_edits_until_recovered and autosave_before_refresh_also_requires_recovery](../../crates/longhand/src/workspace/tests/external.rs) |
| 020 | [Project styles](../../crates/longhand-core/src/project/settings.rs) | [External edits and background snapshots](../../crates/longhand-core/src/project/tests/on_disk.rs) |
