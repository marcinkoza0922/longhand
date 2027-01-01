# History, snapshots and remote updates

## Local revisions

### HISTORY-001

Longhand MUST open or initialize a Git repository at the
project root and create the default `.gitignore` only when absent. Local
history MUST work without a system Git executable. If version control cannot
start on an existing project, the workspace MUST report the failure and
allow ordinary file editing.

### HISTORY-002

A whole-project commit MUST take eligible working files,
including additions and removals, compare against HEAD and skip an unchanged
tree. A successful commit MUST advance HEAD and synchronize the index. Use
the configured Git identity, falling back to the project author and then
Longhand. Include a change summary or the supplied checkpoint message and a
file list.

### HISTORY-003

The workspace MUST restart a five-minute idle commit timer
when scheduling an autosave, attempt a commit on project shutdown and offer
**Checkpoint** with an optional message. A commit failure MUST be visible
separately from [local save status](persistence.md). If either pane has an
unsaved Codex entry when the timer expires, the entire idle commit MUST
wait until the writer saves or discards the edits. The timer MUST NOT
save the entry.

### HISTORY-004

With version control available, a failed protective commit
MUST stop the pending deletion, Replace All, document restore or agent task
undo. For changes of ID and tracked binder moves between paths, Longhand MUST
save the old state first and attempt a separate revision recording the move.

### HISTORY-005

Agent task commits MUST identify the agent as author and
restrict changes to its recorded paths, leaving other paths at their parent
revision. Starting a task MUST attempt to commit any prior agent work and,
if that succeeds, outstanding writer changes. A failure leaves the task
active and prior uncommitted agent work can go with it, as defined in
[AGENT-023](agents.md). Outside a task the server MUST attempt a commit
after 120 seconds of idle time by default. Closing the server MUST attempt
to commit remaining work.

## What travels with a commit

### HISTORY-006

Whole-project scans MUST respect ignore rules and skip links,
special files, nested Git metadata and untracked generated folder icons.
Eligible ordinary files inside a nested repository MAY enter History. The
default rules exclude exports and temporary files. At format 14 and later,
track editable pages and item records while excluding registered reference
contents, except files designated as covers.

### HISTORY-007

The default per-file limit MUST be 10 MiB and the combined
binary limit 200 MiB. Files already in HEAD or explicitly allowed are exempt
and their binary sizes count first. Admit remaining eligible binaries smallest
first while they fit. A NUL in the first 8,000 bytes identifies binary data.

### HISTORY-008

Held-back files MUST remain on disk and appear largest first
with the reason. **Commit anyway** adds the path to `allow_large`.
**Leave out** adds an ignore rule. The dialog MUST explain that ignored
files remain eligible for [project archives](interchange.md#io-026). **Shrink** MUST be offered only for
supported images. Later shrinking cannot remove an earlier committed version.

## Inspection and recovery

### HISTORY-009

History MUST list up to 1,000 matching commits newest first,
identify agent commits and follow external changes to HEAD while open.
**Whole project** shows files added, changed and deleted against the first
parent. **This document** MUST support comparison with that parent or the
current version. In a narrow pane the comparison MUST use the available
width and provide a way back to the list. History MUST use its own pane
width in a split and retain the selected commit, scope and comparison
when that width changes. See the [split test](../../crates/longhand/src/workspace/tests/panes/motion.rs).

### HISTORY-010

Document history MUST follow recorded ID and folder moves
through earlier paths. Inference across a deletion and addition in the same
commit requires a compatible match unique in both directions. Ambiguity MUST
stop inference and be indicated. Reusing a previously deleted path starts a
new history.

### HISTORY-011

**Restore this version** MUST require confirmation, saved
panes and an unchanged target selection. After the protective commit it MUST
recheck the path history and require current bytes matching HEAD. Restore
under the current path and ID. If identity or checked reference fields are
incompatible, leave the file alone and offer **Open as a copy**. Success
MUST refresh the project and attempt a new commit. Report a failed final
commit separately from the completed restore.

### HISTORY-012

For a broken manifest in open settings, **Restore from
History** MUST search the last 200 matching revisions for the newest
deserializable manifest, replace the file and refresh, or report failure if
none can be read.

### HISTORY-013

Undoing an agent task MUST require an agent commit, preview
the effects and recompute them on confirmation. Compare each current path
with its before and after versions. Skip already reversed changes, reverse
unchanged results and keep later incompatible edits. For mergeable scene and
entry feedback, preserve independent later changes and reattach scene marks
to the resulting text. Report retained files and commit the reversal.

## Named drafts and backup status

### HISTORY-014

**Save snapshot** MUST require a nonblank single-line name
and saved panes. Commit eligible files first and require a manifest and
structure in the revision. Append a UUID, name, Unix time in seconds, full
commit ID and any ignored and held-back paths to `snapshots.jsonl`. Commit
the catalogue separately. Multiple names MAY refer to the same revision.
Malformed records and duplicate IDs MUST fail catalogue reading.

### HISTORY-015

An export with a snapshot name MUST freeze the whole project
revision before writing, even for a limited export. Publish the name only
after a successful export, keeping later edits out of that revision. Report
catalogue failures and avoid leaving an uncommitted name when the catalogue
can safely be rolled back.

### HISTORY-016

**Snapshots and backups** MUST list named drafts, local
update recovery points and submissions independently of the History limit,
newest first. Retain names with unavailable commits and indicate that the
revision cannot be recovered here.

### HISTORY-017

Comparing a snapshot MUST use saved working files without
committing. Match scenes by ID and distinguish additions, moves, edits and
removals. Compare relative order and placement so an insertion alone does
not mark subsequent scenes as moved. Show edited moves once, survivors in
current order and removals in old order. Report other file changes separately,
excluding the catalogue and submission records.

### HISTORY-018

**Open as a copy** MUST require a new destination outside the
project under an existing parent. Extract only safe ordinary files, omit the
source catalogue and submission records, give the copy a fresh project UUID
and preserve internal IDs. Require a manifest, structure and successful load
without file problems. Start fresh history without the source remote. On
failure attempt cleanup only of the new directory.

### HISTORY-019

Device-local `backups.toml` MUST distinguish a document save,
a project archive with or without history, and a push of committed files.
Each operation retains its latest success and any later failure, including
time, destination, scope and known omissions. A new success clears the
corresponding failure. Retain a separate last complete archive when another
archive skips files or has missing references.

## Push and check for changes

### HISTORY-020

Remote configuration MUST support adding, replacing and
removing `origin`. Network operations MUST use system Git and the writer’s
credentials with terminal prompting disabled. Use batch SSH unless a custom
SSH command is configured. Report missing Git, missing remote and connection
failures. A rejected non-fast-forward push MUST direct the writer to **Check
for changes**.

### HISTORY-021

**Push** MUST send the current branch’s committed revision to
`origin` and set its upstream. Run in the background with at most one queued
repeat. Automatic push defaults off. When enabled with a remote, workspace
commits MUST request a push unless paused for update review.

### HISTORY-022

**Check for changes** MUST fetch the corresponding branch
without changing HEAD, the index or live documents. Require one merge base
and matching project UUIDs across base, both tips and saved files. Include
eligible saved changes since HEAD. Use the first matching row below.

| Condition | Result |
|---|---|
| Tips equal and saved tree matches HEAD | Current |
| Incoming tip equals base | Local changes only |
| Local tip equals base and saved tree matches HEAD | Offer fast-forward |
| Otherwise | Prepare a three-way merge |

### HISTORY-023

Preview MUST show commits unique to either side, local and
incoming versions, differences and the proposed result. Require a local
or incoming decision for each unresolved document before applying. Closing
the preview MUST discard choices and release the push pause. A version MAY
be saved to a new file outside the project.

### HISTORY-024

The merge MUST keep independent text edits, including separate
paragraphs in one scene. Merge annotations and snapshot records by ID, retain
both appended statistics logs and combine independent issue replies. Match
sections by ID and retain competing additions when choosing their order.
Follow unambiguous page moves. Treat bookmark headers as units and conflicting
transcript editions or binary replacements as whole-file choices.

### HISTORY-025

Before installation Longhand MUST validate the proposed
project in isolation, including structure, story references, styles, templates,
review records and transcript ownership. Recheck the remote tip, save both
panes and verify origin, branch, HEAD, tracking revision and saved files.
Reject staged changes, unfinished Git operations, unsafe paths, intervening
edits or destinations occupied by untracked work. Live files MUST NOT
receive merge conflict markers.

### HISTORY-026

Installation MUST exclude concurrent Longhand commits and MCP
calls. Commit outstanding local work, record **Before update from origin**
in `.git/longhand-recovery.jsonl` and journal branch and both revision IDs in
`.git/longhand-update.json` before replacing files. Advance the branch only
from the expected local revision. A fast-forward ends at the incoming tip.
A merge has the saved local revision first and incoming tip second.

### HISTORY-027

After interruption, recovery MUST work offline. If the branch
still points at the prior revision, roll back partial replacements. If it
advanced to the new revision, finish the index. Refuse an unexpected branch
or revision and preserve intervening file edits during rollback. Clear the
journal after index recovery. A successful live update MUST refresh both
panes and the binder.

## Evidence

| HISTORY | Implementation | Representative tests |
|---|---|---|
| 001–005 | [Commits](../../crates/longhand-core/src/vcs.rs), [workspace](../../crates/longhand/src/workspace/commit.rs), [server](../../crates/longhand-mcp/src/server.rs) | [commits_after_idle_time](../../crates/longhand/src/workspace/tests.rs), [nothing_is_deleted_if_the_commit_before_fails](../../crates/longhand/src/workspace/tests/commit_first.rs), [tasks_commit_the_writers_changes_then_the_agents](../../crates/longhand-mcp/src/tests/tasks.rs) |
| 006–008 | [Limits](../../crates/longhand-core/src/vcs/large_files.rs), [reference paths](../../crates/longhand-core/src/project/references.rs) | [holds_back_large_files_until_allowed and reused_reference_paths_and_new_covers_enter_history](../../crates/longhand-core/src/vcs/tests.rs) |
| 009–013 | [Path history](../../crates/longhand-core/src/vcs/history/trail.rs), [restore](../../crates/longhand-core/src/vcs/history/restore.rs), [undo](../../crates/longhand-core/src/vcs/undo.rs), [settings](../../crates/longhand/src/workspace/novel_settings.rs) | [restore_across_id_changes_reloads_the_open_scene and undo_keeps_a_file_changed_while_the_dialog_was_open](../../crates/longhand/src/workspace/tests/history.rs), [a_broken_file_is_read_only_until_restored_from_history](../../crates/longhand/src/workspace/tests/novel_settings.rs) |
| 014–019 | [Snapshots](../../crates/longhand-core/src/vcs/snapshot.rs), [copy](../../crates/longhand-core/src/vcs/snapshot/copy.rs), [backup records](../../crates/longhand/src/workspace/snapshots/backups.rs) | [names_outlive_the_log_and_the_copy_has_its_own_identity_and_history](../../crates/longhand-core/src/vcs/snapshot/tests.rs), [last_success_and_later_failure_survive_reopening_and_stay_local](../../crates/longhand/src/workspace/tests/snapshots.rs) |
| 020–023 | [Remote](../../crates/longhand-core/src/vcs/remote.rs), [fetch](../../crates/longhand-core/src/vcs/merge.rs), [dialog](../../crates/longhand/src/workspace/remote/update.rs) | [settings_set_the_remote_and_pushing_follows_commits and merge_from_the_palette_requires_a_choice_and_resumes_automatic_push](../../crates/longhand/src/workspace/tests/remote.rs) |
| 024–027 | [Merge](../../crates/longhand-core/src/vcs/merge/combine.rs), [validation](../../crates/longhand-core/src/vcs/merge/validate.rs), [installation](../../crates/longhand-core/src/vcs/merge/install.rs) | [conflicting_edits_require_choices_and_keep_uncontested_changes and reopening_recovers_interruption_but_never_overwrites_subsequent_edits](../../crates/longhand-core/src/vcs/merge/tests.rs) |
