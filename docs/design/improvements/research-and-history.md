# Research and history (milestone 39, done)

Find the harbour map beside the notes and find the chapter as it was
before its file changed names. These finish two parts of
[milestone 9](../version-control/milestone-9.md).

## Research in the binder

In either pane, Find searches the open reference. Use Ctrl+F in Standard
or / in Vim and Helix. F3 and Shift+F3 or n and N cycle through the
matching pages in a PDF, passages in an EPUB, or matches in a DOCX, ODT
or RTF preview. Each pane keeps its own results.

Show **Research** below Notes when `research/` contains files. Keep
**Add research…** in File and the palette for the first one. Mirror the
folder tree, including files imported from Scrivener. Let the binder
filter match file and folder names. A folder’s **+** adds files there
through the existing copy and image conversion dialog.

Open an image beside the draft with its dimensions and size. For other
files show details and offer **Show in folder**. Keep unknown formats
intact. Keep browsing inside the project and avoid following links
outside the research tree. Show when a file is used as a cover, held
back by size limits or excluded from history. Explain what a snapshot
can recover. External additions and moves refresh the list.

**Check** an empty project, a nested Scrivener import, an image sharing
another’s name, a held-back PDF and a missing cover. Reopen after moving
a folder outside Longhand. Verify that browsing leaves the files alone.

## History across names

A title change already leaves the path alone. Follow changes of ID,
note moves and research file renames through earlier paths. Record known
moves when Longhand performs them. For older commits, follow unique,
confident matches. When two candidates fit, show where the trail stops.
Avoid joining unrelated histories just because a name was reused.

Show both paths at the change. Compare an earlier version with today’s
document under its current identity. A restore must keep current IDs
and references valid. If that cannot be established, offer a separate
copy to inspect. Share the lookup with
[changed source review](story-continuity.md#reviewing-sources).

**Check** a scene with two ID changes and a tracked fact, a note moved
through three folders, identical files in different folders and a path
reused after deletion. Verify diffs and the restored project’s links.

## Decisions in the app

- Research mirrors ordinary files and folders with UTF-8 names. It skips
  symbolic links, special files, Git metadata and temporary writes. Opening
  a file, revealing it, restoring it and copying into a selected folder
  check the path again. Moving or deleting an open file externally closes
  that view. The binder shows **cover** on the project and book covers and
  **missing cover** on Research if a file it should contain is gone.
- Preview the first frame of a supported raster image in its display
  orientation, at most 2,048 pixels on the longer side. The dimensions
  describe the original. Unknown files and failed previews still have a
  size, a path and **Show in folder**. The coverage message uses the same
  ignore rules and limits as a new snapshot. History compares research
  files by size and byte equality.
- A move made in the app gets a commit with a `Longhand-Move` line. Its
  JSON pair holds project-relative paths, with one pair for a whole
  folder. No extra catalogue or format change is required. History checks
  the old file disappeared and the new one appeared. It can follow the
  recorded conversion between Notes and the Codex.
- Without a recorded move, match a deletion to an addition in the same
  commit, within the same kind of document. Accept identical bytes or a
  file matching exactly after changing its embedded ID. Require a unique
  match in both directions. An addition without a match starts a new
  history. Compare the change with its first parent, and walk each
  parent's own earlier path. Source review uses the same walk without the
  History panel's limit and still requires the recorded prose hash.
- Before restoring, save both panes and commit. Recheck the selected
  revision against the current history and compare the file on disk with
  the committed one. For a typed document, check IDs and fields that
  can contain references. If they no longer agree or the document
  changed between note and entry, offer the same independent project
  copy as [Snapshots](snapshots-and-backups.md). The copy needs no
  snapshot name.
