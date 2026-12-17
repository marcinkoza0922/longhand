# Fetch and merge (milestone 40, done)

After editing on a second computer, a writer sees a rejected
[push](../version-control/milestone-9.md#remotes). Offer **Check for
changes** and show what happened on each computer before asking the
writer to combine anything. This has its own milestone because a merge
can affect the whole project.

## Check, compare and apply

1. Fetch from the configured remote on request, using the existing system
   Git support. Report missing Git, a missing remote or an unreachable
   server. Fetch leaves the open files alone. Compare the two histories
   and identify local-only work, remote-only work and changes on both
   sides. Refuse unrelated projects.
2. Show incoming and local commits, additions, edits, moves and removals.
   For an update with no local divergence, offer a fast-forward after
   preview. Otherwise prepare a three-way merge in isolation. Display
   the proposed result by document with both versions available.
3. Require a decision for overlapping prose edits, conflicting scene
   order, changes to the same annotation and binary conflicts. Preserve
   independent changes. Validate IDs, references, schema, templates and
   styles together. Never put conflict markers in live project files.
4. Before applying, save both panes, make a [snapshot](snapshots-and-backups.md)
   and recheck that the preview still matches the files and revisions.
   Stop on unexpected local edits or a destination occupied by untracked
   work. Keep a recovery path through interruption. Refresh the binder,
   editors and agents after success. Keep automatic pushes paused until
   the writer has finished resolving the merge.

**Check** with two local copies and a temporary remote. Cover a simple
update, independent changes, edits to the same paragraph, an incoming
deletion of an open scene, cancellation, a failed write and an interrupted
apply. Verify that retrying preserves both sets of work and that ordinary
offline writing still works.

## Decisions in the app

- **File › Version Control › Check for Changes** fetches the current
  branch of `origin` with the same credentials and terminal restrictions
  as Push. It requires a single common ancestor and matching project
  UUIDs. Show commits reachable from only one tip and compare each side
  with that ancestor. Include saved work between commits. Fetch leaves
  HEAD, the index and the open documents alone.
- The preview lists conflicts first. It shows each side's changes,
  the diff and the full text of the two versions and the result.
  The four tabs have keys 1 to 4. Scenes show the details and prose.
  Binary files show size and blob ID. Either version can be saved to
  a new file outside the project for inspection.
  Use arrows to move, L or I to choose local or incoming for the disputed
  changes in that document, and Ctrl+Enter to confirm. Closing the
  preview drops the choices and releases the pause on automatic pushes.
- Combine independent lines of text, including separate paragraphs in
  scene HTML. Compare annotations and named snapshots by ID. Keep the
  two computers' appended session and review records. Compare manuscript
  sections by ID and treat a chapter's reading order as a unit. Preserve
  separate additions even when choosing which group comes first. Show
  scene moves with the snapshot comparison's reading-order rules. Follow
  unambiguous moves of notes and research when the other side edited
  the old path.
- Before installing, open the proposed tree in a temporary folder and
  check the combined structure, IDs, references, templates and styles.
  Check the remote tip again, save both panes, and verify the local
  branch, tracking ref, index and working files. Refuse occupied or
  linked destinations. A merge has both parents, with the writer's
  saved draft first. A fast-forward ends exactly at the incoming commit.
- Record **Before update from origin** in `.git/longhand-recovery.jsonl`.
  These automatic names appear with the project snapshots locally. They
  avoid an extra catalogue commit after every fast-forward, which would
  leave the other computer behind again. The pre-update revision remains
  an ancestor in both cases.
- While applying, exclude MCP calls and ordinary commits. Write the two
  revision IDs and branch to `.git/longhand-update.json` before replacing
  files. Atomically advance the branch only from the expected parent.
  On failure or reopening, roll back partial file writes if the branch
  did not advance, otherwise finish the index. Refuse to overwrite an
  intervening edit. Recovery works offline. Both panes and the binder
  use the folder watcher's refresh path. The next agent call refreshes
  the same project.
