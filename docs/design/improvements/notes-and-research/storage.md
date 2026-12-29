# Phase 1 storage and recovery

Part of the [Phase 1 implementation proposal](phase-1.md). These are
proposed changes to [Notes](../../sections/notes.md) and
[Research and history](../research-and-history.md). Current projects
must open without migration writes.

## Discovery and routing

In `longhand-core` introduce a section enum for Notes and Research and a
validated item path containing the section and nonempty relative path.
Represent a root destination separately. Serialize project paths with
forward slashes. Keep the section as part of equality and hashing.
Provide conversions from existing `NotePath` and research paths at the
boundaries. Continue reading the existing binder keys for both roots
and folder kinds. Avoid widening `research::valid_path` for callers
that only accept Research, such as cover handling.

Share one walker between `project/notes.rs` and `research/browse.rs`.
Merge disk entries with [linked and unavailable items](files.md#binder-and-repair).
Reserve their binder paths even without physical files. Derive missing
ancestor folders from records. Reject collisions without silently binding
a different file. Skip hidden entries, temporary writes,
Git internals, symlinks, special files and non-UTF-8 names. Report
inaccessible directories without treating them as deleted. Validate
each component including the root at operation time. Reject absolute
paths, traversal, empty components, alternate separators and reserved
names. Recheck source and destination before reading, writing, revealing,
restoring or deleting. Never follow a substituted link.

| On disk | Handling in both roots |
|---|---|
| Folder | Enumerate children, including empty directories. Git alone cannot recover empty folders. |
| Regular `.md` or `.txt`, case insensitive | Candidate page. Validate UTF-8 and reject NULs before editing. Use the existing note parser and serializer. |
| Supported raster image | Existing probe and bounded preview, falling back to file details on failure. |
| Everything else, including unreadable page content | Keep original bytes. Show details and a read error where applicable. Exclude from text operations. |

An explicit reference record takes precedence over extension detection.
Linked text packaged as a local reference keeps its role and attachments.
Read text only for editing or indexing, with the existing editor limits.
Keep unfamiliar frontmatter verbatim. Do not add headers, normalize line
endings or rewrite a file on discovery, preview or open. Unknown fields
and malformed typed data retain existing note safeguards. Preserve
unlisted contents on folder moves and include them in deletion checks.

## Persistent identity and attachments

Use a new top-level project directory `item-links/` with one UTF-8 TOML
record per identified file. This keeps metadata outside the two visible
trees, arbitrary binary files and the writer's Markdown. Use a random
UUID v4 in canonical lowercase form as the filename stem. Example pair
after attaching a recording to a page, with each comment naming its file.

```toml
# item-links/3dc30c85-d183-4a70-b778-4d8a877c99c6.toml
path = "notes/Interview.md"
attachments = ["612c7b5e-8d98-4217-a2c8-7d88a708fb61"]

# item-links/612c7b5e-8d98-4217-a2c8-7d88a708fb61.toml
path = "research/Audio/Harbour.ogg"
storage = "linked"
```

- Give every reference file an ID at import or migration, including
  standalone items. Record its binder path and storage (`local` or
  `linked`). Keep external locations device-local. For files discovered
  on disk create records before the next commit. Assign editable pages
  IDs on first persistent use. Until then a page rename needs only the
  existing History move record. Folders have
  no persistent IDs. Never derive identity from a title or file contents.
- Resolve IDs through a project index rebuilt from records. Keep both
  path-to-ID and incoming page references. Store each attachment only
  on the owning page, once, in display order. Omitted lists are empty.
  Only editable pages can own lists. Targets must be non-page files.
  Do not chain attachment lists. Keep IDs after the last detach.
- Write target records before the page record. A failure can leave a
  valid unreferenced identity. Retrying reuses it. Use atomic file
  replacement with checked prior contents and preserve comments and
  unknown keys. Never overwrite malformed records. Reject duplicate
  paths, invalid IDs and conflicting ownership. Keep unaffected items
  usable and surface the exact conflicting records in project diagnostics.
- On first metadata write, save both panes, checkpoint and upgrade the
  manifest to the next free format after the existing formats (currently
  13 is in use). Add a named constant and support older accepted formats
  in `manifest.rs`. Persist the upgrade before publishing records so
   older clients refuse projects whose links they cannot maintain. Follow
   the [migration rules](files.md#history-and-backups). A failed upgrade
   leaves no new records. Plain page edits need no format change.
  Older clients can overlook files in Notes or show Research pages as
  files. Document that limitation.
- Include records in project history, archives and independent copies.
  Keep generated indexes, view state and recovery journals outside
  versioned content. Report coverage of source bytes separately from
  metadata. An archived address cannot recover an omitted recording.

## Changes and recovery

Centralize mutations in project operations. Serialize them with saves,
watcher refresh and automatic commits. Refuse to proceed on unresolved
metadata conflicts affecting the operation.

1. Flush affected buffers in both panes and checkpoint before a move,
   conversion or deletion. Abort on save or checkpoint failure. Reject
   root moves, existing destinations, descendant cycles and invalid
   components. Use collision numbering for imports only. For a folder
   prepare a component-wise prefix replacement for every descendant
   record. Include references from outside the folder through their IDs.
2. Before a multi-file change persist a local recovery journal in project
   Git administrative storage. Record the operation, old and new paths,
   expected states and before/after metadata. Validate it like any other
   project input. Use a no-overwrite rename within the project. If the
   filesystem cannot perform it, stop without copying and deleting.
   For virtual rows and folders change only records. External imports
   follow the separate [Move safeguards](files.md#adding-files).
3. Apply record changes atomically per file. Refresh once, remap both
   panes, retained editors, selection, expanded folders, Back/Forward,
   search targets and history paths. Record the existing `Longhand-Move`
   pair for the file or folder in the same commit as its metadata.
   **Create folder** on two pages records both moves in one journal and
   both pairs in one commit so binder undo restores both pages together.
   Keep the journal until completion. If a commit fails after disk changes,
   show the saved state with a retry and prevent a second move.
4. Recover before normal project refresh or automatic commits. For an
   untouched source and absent destination discard an unstarted move.
   For a completed rename with matching expected state finish outstanding
   records, checking for an already completed commit. For divergent
   contents or ambiguous paths preserve both copies, report the paths
   and block affected writes pending repair. Never overwrite unrelated
   edits to complete a journal. Apply the same before/after checks to
   interrupted deletes and conversions.

Before deleting a folder count all descendants, including hidden files.
Block deletion of unrelated ignored or held-back content under the existing
Notes rules. For managed local references explicitly confirm the count
and paths and warn that History cannot recover their contents. Count
links separately and remove only their records. Show incoming attachment
counts and explain that surviving pages will show missing files.
Check that History saved any visual details, crop origins, recording
observations and transcripts that would be removed with their records.
Remove deleted page records and unreferenced
target records in the deletion commit. For referenced targets retain the
last path and set `missing = true`. A new file at that address gets a
new identity. Exclude missing records from live path uniqueness. Resolve
attachment actions by ID, including when undoing a detach after path reuse.
Retire an unattached page's record on conversion to the Codex.

For local files refresh by path. Treat in-place edits as the same item.
On observed disappearance show the last path and suspend resolution.
Reserve the persisted missing flag for confirmed removal. Never infer
a move from matching names or bytes. A replacement
at the same path entirely between scans is indistinguishable from an edit.
Device-local absence alone never marks a record deleted across machines.
Use [link repair](files.md#binder-and-repair) for external originals.
For local items **Locate…** accepts an eligible file under either root. Confirm
all affected uses, update the missing record and clear the flag. Refuse
to merge two assigned identities. A missing record itself shows the
unresolved ID with an option to detach. Preserve dirty buffers for recovery
when files disappear.

## Search and restore

Extend desktop `search/corpus.rs` with section-aware page and folder
targets. Include Research pages in desktop project search and both roots
in Go to anything. Show paths for files, never index binary bytes.
Keep existing explicit Notes scopes restricted to Notes. Require explicit
Research scope for bulk replacements there, with the usual preview and
checked text edits. Restrict MCP corpus construction to existing scopes
before matching or returning snippets. Test this independently of the UI.

Follow moves across roots in History. Compare page text and show
record changes for references. A single-page restore replaces only
the selected content at its current path and preserves current links.
For deleted identities or conflicting historical links offer an independent
project copy. Restore a consistent set of records with a whole-project
snapshot. Preserve unversioned files through restore and merge. Match
by ID, preview any path changes and stop on collisions. Keep unmatched
files safe and report them. Show unavailable sources for repair. Rebuild
indexes after restore, merge or external refresh.

## Verification

- Core fixtures for old formats, same relative path in both sections,
  malformed text, foreign frontmatter, typed fields, identical binaries,
  invalid paths, replaced symlinks and held-back files. Check byte equality
  and a clean working tree after read-only use.
- Round-trip metadata through the files fuzz target. Test missing,
  duplicated and externally edited records, repeated attachment, deletion
  followed by path reuse and explicit repair.
- Inject failures at each journal stage. Reopen twice, verify idempotence,
  no overwritten files and one History move. Exercise undo, restore,
  archive extraction, a merged conflict and a snapshot without media.
- Verify a desktop Research-only text hit is absent from MCP search.
  Move the page into Notes and verify existing Notes semantics apply.
