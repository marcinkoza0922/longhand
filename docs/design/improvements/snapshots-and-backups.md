# Snapshots and backups (milestone 31, planned)

“Show me the draft I sent Jo in April” should work a year and several
thousand automatic commits later. Build on [History](../version-control/milestone-9.md#history)
and [project archives](../import-export/export.md).

## Name a draft

Offer **Save snapshot…** in History and when exporting a manuscript.
Save both panes and commit outstanding edits first. Give the resulting
commit a durable name and date, even when the text hasn’t changed.
Keep the snapshot list independent of History’s 1,000-commit limit.
Existing checkpoints and automatic commits continue to work.

Use a project file for the list of names, stable snapshot IDs and commit
IDs. Commit the list after the draft so the reference always points back
to a complete tree. Check for unavailable history on opening. Explain
that archives without history omit older versions. List any held-back
or ignored files the snapshot cannot recover.

- **Compare with current draft** groups added, moved, changed and removed
  scenes in reading order. Open a scene to see the diff. Show changes to
  the rest of the project separately.
- **Open as a copy** restores that revision into a fresh folder with its
  own project ID, local state and history, and no remote configured.
  Preserve the internal IDs and references. Leave the working project
  alone. Check the destination and validate the copy before opening it.
- A snapshot covers the whole project. After [milestone 32](multiple-manuscripts.md)
  allow filtering the comparison by manuscript. Keep the shared Codex
  with the copy.

## Where is my backup?

Show the last local save, last successful archive and last successful
push separately. Include time, destination and what each covered.
Keep this information local to the device. An archive beside the project
may be on the same disk. A push only includes committed files. Show
omissions and subsequent failures alongside the last success.

Guide a first backup through choosing a destination, deciding whether
to include history and opening the archive in another folder. Explain
the difference between recovering a project and making an independent
copy of a draft.

**Check** by naming two drafts at the same revision, making more than
1,000 commits, moving a scene and recovering the earlier text and
annotations. Test failed saves, an unavailable commit, a full destination,
a held-back image and archives with and without history. A failed export
must never be recorded as sent.
