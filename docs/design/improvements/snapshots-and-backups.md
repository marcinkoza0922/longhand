# Snapshots and backups (milestone 31, done)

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

## Decisions in the app

- History and File › Version Control both offer **Save snapshot…** and
  **Snapshots and backups…**. The project’s `snapshots.jsonl` holds one
  record per name, with a UUID, a Unix timestamp in seconds, the full
  commit ID and lists of ignored and held-back paths. The draft precedes
  the catalogue commit. Two names can refer to the same tree even though
  the catalogue changed between them.
- Export takes an optional name each time. Freeze the saved revision
  before writing the manuscript. Commit the name only after the file is
  written successfully. Later edits stay out of that revision. A name
  records the entire project even when a filter limits the manuscript.
- Compare the revision with the saved files in the background, without
  committing. Match scene IDs and their containing sections in reading
  order. A common subsequence keeps an insertion from counting every
  following scene as moved. Show edited moves once under Moved, with
  the same field and word diff as History. Removed scenes follow the old
  order. List changes to annotations and other files separately.
- A copy requires a new folder outside the project. Extract only ordinary
  files from the tree, replace the project UUID, leave out the old
  catalogue and validate the project before starting fresh history.
  Clean up the new folder if recovery fails. Opening an archive instead
  keeps the original project ID. An archive without history keeps the
  names and identifies the missing revisions as unavailable.
- Keep the latest success and any later failure for each operation in
  `backups.toml` alongside the device’s UI state. A local save describes
  the document. An archive covers the working files, including ordinary
  ignored and held-back files outside `exports/`. A push covers committed
  files through the pushed revision. List differences still on disk.
