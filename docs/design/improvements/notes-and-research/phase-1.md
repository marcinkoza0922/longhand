# Phase 1 implementation — shared pages and files

**Proposed for review before implementation.** Read with the
[storage contract](storage.md), [file handling](files.md) and
[roadmap](README.md). A writer can link a recording in either section,
attach it to a page, move the folder and open the recording on a second
computer from an archive that includes linked files.

## Scope

Keep the existing Notes and Research trees. Use the same content handling
in both. Preserve the current note editor, including its formatting limits,
typed fields, views, undo, spell checking and literal punctuation in plain
text. Keep the current image preview and file details. A page can gather
several files in an ordered attachment list. Rich inline objects, arbitrary
page links, annotations, specialized viewers and URLs
each need later specs. Keep book artwork in the separate
[manuscript image workflow](../manuscript-images/README.md).

## Entry points

| Where | Action and result |
|---|---|
| Section or folder **+** | **New page…**, **New folder…**, **Add files…**. Use the chosen folder even when another pane has focus. |
| Binder item context menu | Offer the same creation commands beside the item. Add **Rename…**, **Move to folder…** and **Delete…** for the selection. |
| File and palette | Keep **New note** and **Add research…** as direct shortcuts to their existing roots. Offer the shared creation commands in context. **New page…** outside either root defaults to Notes. |
| Empty Research | Keep the existing hidden empty root. **Add research…** still opens the file chooser. Include Research as a destination in **Move to folder…** and offer **New research page…** in the palette and File menu for the first page. |
| File drop | A section or folder accepts files there. A file row targets its parent. Keep scene image insertion and the current fallback for drops outside these targets. |
| Internal drag | Move within or between roots. Use the same destination validation and result as **Move to folder…**. Never import a second copy on an internal drag. |

Show Research once it contains a visible folder, file or link, including an
empty folder created this session. Keep section headers out of normal
document selection. Preserve the Notes separator, expansion and temporary
filter expansion. Sort folders first, then files in natural name order.
Filter on folder and file names. Disambiguate repeated names with their
section and parent path in pickers.

Reuse action identifiers and existing bindings where the action is the
same. Keep **New note from template…** available in both sections. Let
Ctrl+Shift+M move a selected file or folder. In the destination picker
show both roots even when absent on disk, allow creating a folder and
disable the current parent, the item itself and descendants. Escape
cancels without changing files. Return focus to the moved row and reveal
its ancestors. Keep the current filter and report the destination if it
hides the result.

## Creating and opening

- **New page…** uses the note naming dialog and creates Markdown. Choose a
  template only through the template command. Open the result with focus
  in the editor. Reuse current filename validation and show conflicts at
  submission. Preserve file extensions on rename. Keep the filename as
  the visible title, hiding the page extension as in Notes.
- **Add files…**, **Add research…**, attachments from disk and drops share
  [Copy, Link and Move](files.md#adding-files). Use the same binder
  indicators in both roots. For **Copy** reuse Research's conversion
  dialog, settings and collision numbering. Default new
  installations to keeping original images and honor explicit preferences.
  Preview the resulting filename and any loss of resolution before
  conversion. Process each input independently off the UI thread. Report
  failed paths and keep successful items. Cancel leaves unstarted files
  alone. Never convert an internal move.
- Enter or click opens in the active pane. Support the existing other-pane
  command, Back and Forward. Project pages use the note editor in either root.
  A supported image uses the existing oriented preview. All files have a
  path, size, history coverage and **Show in folder**. Put these under
  **More** for editable pages. Keep current cover indicators.
- A recording, PDF, unknown type or failed preview opens file details.
  Explain preview failure without blocking access to the file. Never
  execute an attachment on open. Switching files cancels stale preview
  work. Avoid reading entire media files to populate the binder.

## Attachments

On an editable page choose **More → Attach file…** or the palette command.
Offer **Choose from project…** and **Add files…**. The picker lists
non-page files under both roots with paths and supports multiple selection.
Adding from disk uses the page's folder and the same import flow. Attach
only successful imports. If association fails, keep the items visible
and offer to retry by choosing them from the project.

Show **Attachments** in the existing inspector for a page with at least
one attachment. Reveal it on explicit attach. Respect a hidden inspector
on subsequent opens. **More → Show attachments** brings it back.
An ordinary empty page gets no new permanent controls or empty group.

List filenames in insertion order with parent paths for ambiguous names.
Selecting a row and pressing Enter opens the viewer in the other pane
through normal save and navigation checks. Keep the page's selection.
Offer **Open here**, **Show in folder** and **Remove attachment** in row
actions. Removal only unlinks this page and offers undo. Suppress
duplicates by identity and select the existing row. Show missing targets
by last known path with **Locate…** and **Remove attachment**. Explain
that locating a file repairs all uses before confirmation.

A file can appear on several pages and once in the binder. Moving a page
alone never moves its attachments. Moving a folder moves its actual
contents once, including any files used elsewhere.

## Existing workflows

- Keep Quick Note, Send selection to notes and Next time writing to
  `notes/Inbox.md`. Moving Inbox moves the old content. The next capture
  creates a fresh Inbox. Refresh open panes as today.
- Reuse template fields, timed changes, unknown-template handling and
  Codex conversion in either root. Preserve **Move to Notes…** from an
  entry. To place the result in Research use the shared move command.
  Block **Move to Codex…** for a page with attachments and explain how
  to remove the associations while retaining the files. Codex sheets
  cannot yet represent them. Preserve existing snapshot and reference
  warnings. Keep `codex_id` independent of attachment identity.
- Preserve existing cover locations. Block renaming or moving a referenced
  cover or ancestor until the writer changes the cover. Name affected
  books in the message. Retain existing cover deletion protections.
- Keep both sections out of manuscript counts, exports and mention
  totals. Opening a Codex name from prose keeps existing note semantics.
  No new agent tools or implicit access to Research text. Explain that
  moving a page into Notes makes it available to existing agent search.
- Keep the binder's Undo behavior for supported moves. Invert the mapping
  through the same checked operation. Refuse an occupied destination
  and keep the current files. Retain editor undo across a successful move.

## Delivery order and acceptance

1. In `longhand-core` build the shared discovery and path layer, then the
   metadata reader, writer and recovery operations. Run the
   [storage checks](storage.md#verification) before exposing mutations.
2. Adapt `binder/refs.rs`, binder construction and `workspace/doc.rs` to
   resolve section and content separately. Reuse `NoteDoc` and
   `ResearchView` by capability. Add paired tests opening identical trees
   in each root, including typed pages, unsupported files and nested
   Scrivener content. Reopen saved pane references from an older project.
3. Route creation, imports, landing targets, keyboard moves and binder
   undo through shared project operations. Test two dirty panes, a moved
   parent, filter changes, Quick Note after moving Inbox and a failed
   save. Verify no stale path receives a subsequent autosave.
4. Add attachment commands and inspector rows. Attach one recording to
   two pages, move it across roots, restart, open from both pages and
   detach once. Verify that the other page still opens the same bytes.
   Exercise a missing file, canceled repair and a failed import.
5. Run the [file handling checks](files.md#acceptance-checks). Verify
   search, History, restore, archives and MCP boundaries. Check
   narrow split panes, keyboard-only operation, focus after cancel and
   light, dark and high-contrast renders with `cargo xtask shot`. Compare
   a plain note before and after with the inspector hidden.
6. At implementation time update the section, project layout, file format
   and history docs, manual chapters on Notes, files, export and keyboard use,
   and generated guidance where affected. Run `cargo nextest run --profile agent`,
   `cargo xtask lint` and `cargo lint-rs`. No later roadmap phase ships
   under this spec.
