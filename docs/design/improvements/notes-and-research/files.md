# Phase 1 file handling

Part of the [Phase 1 proposal](phase-1.md). Apply the same rules in Notes
and Research, including files added through a page's attachment picker.

## Adding files

See [Adding documents to the project](../adding-documents.md) for
conversion to editable pages and read-only previews of rich documents.

Show the destination and the effect on the original in the chooser and
on external drops. Offer these actions by keyboard and pointer.

| Action | Result |
|---|---|
| **Copy** (default) | Keep the original and add an independent project copy. |
| **Link** | Leave the original in place. Open it through a binder item. |
| **Move** | Put the original in the project and remove it from its previous location. |

Allow a preferred Copy or Link action and an option to ask on large drops,
using the project's single-file threshold as the prompt threshold only.
Always make the alternatives available before import. Require an explicit
**Move** confirmation each time. List affected paths, destination and
count. Explain that binder undo cannot put originals back outside the project.
Reject Move and Link for sources already inside the project. Dragging
within the binder always reorganizes items.

Only Copy offers image conversion. Move preserves every byte. Stage a
collision-safe copy, verify its contents, durably publish the file and
record, then check that the original is still the same unchanged regular
file before removing it. Apply this across volumes too. On cancellation,
failure or uncertain identity, keep the original. Report any completed
copies and any originals left behind per file. After a crash never retry
external deletion automatically.

## Binder and repair

Distinguish web pages, text, structured pages, PDFs, EPUBs, pictures, audio,
video and other files with binder icons. Show format, location, size and
**Notes** alongside available previews. When there is no preview, centre
the details and notes in the same rounded, content-sized card used for
[bookmarks](bookmarks.md). Enlarge the binder’s file type icon beside the
file name. On this card, **Open file** hands the checked local copy or
linked original to the system’s default app. Disable it for unavailable
files. Selecting a binder row never launches another app.
For pictures, audio and video, group file actions and the notes button with the
filename. Let format, dimensions, size, location and snapshot coverage share a line
and wrap in narrow panes. Show saved notes below these details.
Open PDFs and EPUBs straight in the reader
with **File details and notes** collapsed. Store file-wide notes in the
item record's optional top-level `notes` string. Keep them independent of
image marks, page annotations and recording timestamps. Check for concurrent
edits before saving and preserve unrelated record fields.

Keep the file-type icon for project files. Add a persistent chain badge
for linked items, visible even in narrow rows and without hover. Give
unavailable items a distinct warning and retain their location cue.
Expose **In project**, **Linked**, and availability in accessible names,
tooltips and details. Show the actual location when known. Use the same
cues in attachment rows and pickers. A link badge always means external
storage, independent of whether a page has attached the item.

Moving or renaming a link changes only its binder location or label.
**Remove link** and deleting a containing folder leave originals untouched.
**Copy into project…** converts an available link to a local item with the
same ID and attachments. Keep the link on failure. Linked text opens
read-only as a reference. Offer a separate editable copy for a page.

Keep missing items visible after a clone, restore or disconnected drive.
**Locate…** reconnects a file for all its uses. Allow selecting a folder
to repair several missing locations, preview relative-path matches and
require confirmation. Leave ambiguous or unmatched items unresolved.
Keep page text and observations readable throughout.

Store external locations and access grants per device outside the project,
keyed by project instance and item ID. Only read a regular file explicitly
selected or confirmed by the writer. Revalidate before preview, opening
or packaging. Never follow a path supplied by a project, archive or merge
to read outside the project. Keep local paths and grants out of Git,
archives and agent tools.

## History and backups

Use the [storage records](storage.md#persistent-identity-and-attachments)
to decide coverage by role in both roots, regardless of file size.

| Item | What goes into Git |
|---|---|
| Editable project pages, including textual notes | Text and any attachment records |
| Other reference files, copied, moved or linked | Identity, binder path, storage choice and relationships only |
| Manuscript images and covers | Project artwork under the [manuscript image rules](../manuscript-images/data-and-formats.md), including existing size safeguards |

Preserve existing cover references under Research. When using a reference
as new manuscript artwork, copy the available source into `media/`.
Keep the research item independent.

Exclude reference bytes before staging, size checks and **Large files…**.
Apply this to discovery, imports, subsequent changes, merges and archive
initialization. Ensure normal Git adds respect exclusions too. Avoid a
blanket ignore that hides pages or covers. Record additions, moves,
renames, link conversions, attachments and removals in History. Changing
only the source bytes creates no revision.

For existing projects preview the change before enabling the new format.
Create records for existing references and stop tracking their contents
in a migration commit while retaining working files. Preserve old commits.
Warn about other checkouts before migration and protect their copies
before applying incoming removals. Never silently untrack a cover.

Show what a push or snapshot can recover, with a count of references
whose contents are outside History. In backup status distinguish the
last push, last archive and last archive containing all research.
Offer **Export project archive…** when a complete backup is needed.

## Portable archives

**Export project archive…** includes local research even when Git ignores
it. Offer **Include linked research files** when links exist, independently
of **Include history**. Show file counts, estimated bytes and which external
files will be shared before export. With the option off, retain link
records for later reconnection.

With it on, stream each available linked item once into its reserved
project location in the archive. Rewrite only the packaged record to
local storage, preserving IDs and relationships. Keep the source project,
originals and device mappings unchanged. With history included, reconcile
the packaged records in the extracted project's own commit so reopening
or pushing it cannot revert the conversion or stage the media.

List missing, changed or unreadable sources. Offer **Locate…**, retry,
cancel or explicitly continue with omissions. Keep unresolved records.
Report exclusions and failures in the summary. Count an archive as
complete for research only if every current source was included.
Retain existing archive path checks and support large streamed files.

## Acceptance checks

- Exercise all actions from drops, chooser and attachments in both roots.
  Test same-name collisions, conversion preferences, cross-volume Move,
  cancellation, full disk, changed sources and failed removal.
- Check badges at narrow widths, keyboard access, high contrast and
  missing links. Rename, relocate, unlink and delete a parent folder.
  Verify external originals remain untouched.
- Inspect Git trees after import, edits, migration, restore and merge.
  Include a tiny image, large recording, page and legacy cover. Clone
  elsewhere, repair a folder and verify all attachments.
- Round-trip all four history and link inclusion combinations on a device
  without the originals. Verify IDs, contents, backup status and a clean
  Git state. Test interrupted export, missing media, duplicate filenames,
  untrusted records and a source replaced by a symlink.
