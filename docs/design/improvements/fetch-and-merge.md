# Fetch and merge (milestone 40, planned)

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
