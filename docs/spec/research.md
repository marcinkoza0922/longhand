# Notes and Research

An editable **page** owns text. A **reference** represents a local file or a device-authorized external file. Either section can hold both kinds at any folder depth. An attachment connects a page to a reference. A related item connects a manuscript document or Codex entry to either kind.

## Pages

### RESEARCH-001

Discovery MUST distinguish paths by section, skip hidden entries and symbolic links, and recognize UTF-8 `.md` and `.txt` files without NULs as pages unless explicitly recorded as references. Invalid text MUST stay out of text operations. Opening a page MUST leave its bytes unchanged. Plain text MUST show punctuation literally.

### RESEARCH-002

New note MUST start in Notes. Contextual creation MUST use the selected folder or the selected file's parent. New pages MUST reject invalid filenames and number collisions. Folders MUST precede pages in name order. Moving a folder MUST keep unlisted contents and update descendant identities. Neither section contributes manuscript words or Codex mention counts.

### RESEARCH-003

A note template MUST expose the corresponding Codex fields, preserve stored values through template changes and leave fields read-only if the type is missing. Foreign front matter without a template MUST remain text. Moving to the Codex MUST require a type and no attachments. Conversion MUST keep prose and fields. Moving back to Notes MUST warn before leaving references unresolved. Returning an entry MUST respect any intervening use of its ID.

### RESEARCH-004

Prepend and Append MUST combine full page text in the chosen order. Consolidating a folder MUST require only pages, check its actual contents again and use binder order. Combining MUST reject bookmarks and attached pages. Creating a folder from two pages MUST preserve separate identities even with matching names.

### RESEARCH-005

Quick note MUST keep a cancelled draft within the open project. Saving or sending a nonblank selection MUST append to `notes/Inbox.md` under the date and available scene title, creating Inbox if needed. It MUST preserve the source selection and stop if open Inbox edits cannot be saved. Saving a reminder MUST leave an independent Inbox copy. Dismissal MUST clear the reminder alone.

## Files, identity and authority

### RESEARCH-006

Adding files MUST target the selected folder or a selected file's parent, avoid overwrites and retain completed additions on batch cancellation. The following choices MUST have these effects.

| Choice | Source | Project |
|---|---|---|
| Copy | Retained | Independent file. Ordinary Markdown and text copies become pages. Attach file keeps them as references. |
| Link | Retained | Linked reference with a device grant |
| Move | Remove only after separate confirmation, durable copy and verification of source identity and contents | Local reference. Binder undo cannot return the external original. |
| Convert to editable page | Retained | Markdown preview and warnings for DOCX, ODT or RTF. Optionally attach the reviewed original or existing reference. |

### RESEARCH-007

Rich document imports MUST default to conversion in Notes and the configured Copy or Link preference in Research. Invalid conversions MUST block publishing those pages. Creating a page or starting a manuscript import from a reference MUST leave the reference intact.

### RESEARCH-008

Link access MUST require a device-local grant keyed by project ID, canonical project root and item ID. Resolution MUST reject nonregular files, symbolic links, paths inside the project and conflicts at the binder path. Project data alone MUST NOT authorize external reads. Renaming or deleting a link MUST leave its original untouched. Copy into project MUST preserve identity and uses.

### RESEARCH-009

Format 14 and later MUST store identified items in `item-links/` by UUID with project-relative paths including the section name. History MUST track page text and records, excluding ordinary reference contents from new snapshots and pushes. Existing cover paths are exempt from that exclusion. Upgrading MUST checkpoint first. External grants MUST stay outside the project.

### RESEARCH-010

A page MUST own an ordered list of distinct reference IDs. Multiple pages MAY share a reference. Removing an attachment MUST affect only that association. Binder undo MUST check the owner and current list before restoring the previous IDs, including missing ones. Record edits MUST preserve unrelated fields and reject stale writes.

### RESEARCH-011

A confirmed deletion MUST leave surviving attachments unresolved even if the path is reused. Locate MUST reconnect all uses through the same ID. A local replacement MUST be an eligible unassigned reference in either section. Folder repair MUST preview matches and revalidate them on confirmation. Unmatched links MUST remain unresolved.

### RESEARCH-012

Deletion MUST count hidden contents, require confirmation for unrecoverable project references, block unrelated ignored or held-back files and check History coverage of affected annotations, views and transcripts. Interrupted item changes MUST check the expected disk and record states before completing recovery.

The viewer MUST distinguish **Delete file…** for a local copy from
**Remove link…** for an external original. Confirmation MUST report surviving
attachments and related links that will lose their targets, including links to
items inside a folder. A [changed set of links](../../crates/longhand/src/workspace/research/deleting.rs)
MUST require a fresh decision, even if its size stays the same.

## Connections and sources

### RESEARCH-013

Link Note or Research MUST accept either endpoint first and promote the eligible other pane once. The owner MUST be a whole scene or Codex entry regardless of selection. Targets MUST distinguish a whole page or file from a saved image or PDF mark, named view or recording observation. Bookmark moments and transcript cues use the whole item.

### RESEARCH-014

Creating a relation MUST validate endpoints and requested detail before upgrading to format 16. `related.toml` MUST contain at most one row per owner kind, owner ID, item ID and optional detail ID. Both directions MUST expose the same link. Splitting MUST leave links on the first scene. Merging MUST unite them without duplicates.

### RESEARCH-015

The inspector MUST show all forward links in a collapsible **Related Material** section on the scene’s **Details** tab or in the Codex entry inspector. The section MUST start collapsed by default and remember the writer’s choice across both kinds of item. It MUST be absent when there are no links. Notes and research MUST show reverse links under **Related**.

Opening a related item MUST use the other pane and prefer the requested available [detail](arrival.md#ui-023) over ordinary resume. Missing targets MUST remain identifiable and removable. Removing a link MUST preserve both endpoints.

### RESEARCH-016

Page links MUST accept complete HTTP or HTTPS addresses without credentials, malformed escapes or more than 8,192 bytes in either input or browser form. Copy MUST retain the supplied spelling. Ordinary clicks MUST place the caret. Opening MUST require an explicit action. Editing a shared Markdown destination MUST target its definition.

### RESEARCH-017

A bookmark MUST keep its source, optional attribution and excerpt locally, apart from editable observations. Source edits MUST checkpoint the previous version first. Failed checkpoints MUST leave edits available to retry. Project replacement MUST exclude protected source data and skip damaged bookmark bodies. Saving MUST NOT fetch the site.

### RESEARCH-018

YouTube moments MUST identify one video and at most 100 distinct times. A Wikipedia revision MUST identify the same article and language edition with an explicit revision ID. Switching targets MUST require clearing incompatible details first.

## Viewing and playback

### RESEARCH-019

Selecting a reference MUST keep the writer in Longhand. File details and notes MUST remain available when preview fails. Open file MUST use the checked current path and system application. File notes MUST leave source bytes unchanged.

### RESEARCH-020

Images and PDF pages MUST support fit, zoom, pan, pins, rectangles, arrows and named views. PDFs MUST also support region highlights. Saved marks MUST stay tied to their edition, remain readable after replacement and stay off mismatched images or pages. Saving a rectangle as a crop MUST create a separate PNG with source information, omitting display rotation and marks. Image viewing MUST reject files exceeding 128 MiB, 40 million pixels or 65,536 pixels on either side.

### RESEARCH-021

Find in a PDF, EPUB or rich document preview MUST ignore case and wrap next and previous match navigation. PDF and EPUB resume MUST be device-local and edition-specific. Changed books MUST start at the beginning. Readers MUST follow these limits and navigation rules.

| Reader | Required behavior |
|---|---|
| PDF | Page navigation, outline when present, copyable page text, local English OCR when available. Up to 256 MiB input, 2,048 pixels on the longer rendered edge and 8 MiB cached OCR text per open reader. |
| EPUB | Unprotected EPUB 2 and 3 up to 128 MiB, reflow in reading order, contents, section navigation, selection and adjustable text size. No scripts or external resources. |
| DOCX, ODT, RTF | Markdown preview with highlighted search results |

### RESEARCH-022

Selecting a supported recording with playback available MUST load it paused. Starting playback MUST pause the other player. Focus changes MAY leave playback running. Media commands MUST target only the active recording pane. Closing or replacing the recording MUST stop playback. Unsupported playback MUST leave saved text accessible.

### RESEARCH-023

Playback MUST support seeking, five-second skips, speed and volume. Position, volume and speed MUST stay device-local. Restoring a saved position or jumping to a saved observation MUST require a verified matching edition. A seek during verification MUST take precedence over a pending jump. A volume or transport change MUST prevent automatic resume. A position at the end resumes at zero.

### RESEARCH-024

Timed observations MUST capture the command-time position before text entry, allow correction and require a verified edition for new marks. Selecting a matching observation MUST pause at its start. Replay MUST play the selected range once. Loop MUST require at least 500 milliseconds. Other editions' text MUST remain accessible without seeking.

### RESEARCH-025

Transcript import MUST preview plain UTF-8 SRT or WebVTT up to 2 MiB and 10,000 cues, permitting overlap. Confirmation MUST store one searchable transcript per recording edition in `transcripts/` at format 15 or later. Observations and transcripts MUST remain project data even when an archive omits the recording.

### RESEARCH-026

Native Linux playback MUST use the isolated decoder with approved runtime plugins. Source validation MUST detect replacement and invalidate stale playback. A pending seek MUST preserve the last confirmed resume point and prevent capturing an observation until a fresh position arrives.

## Evidence

| Requirements | Implementation and example tests |
|---|---|
| RESEARCH-001–005 | [Discovery](../../crates/longhand-core/src/items.rs), [combining](../../crates/longhand-core/src/project/notes/combine.rs), [capture](../../crates/longhand/src/workspace/notes/quick.rs), [`to_notes_and_back_restores_the_entry`](../../crates/longhand-core/src/project/notes/tests.rs), [`quick_note_keeps_the_page_and_the_draft`](../../crates/longhand/src/workspace/tests/quality.rs), [`reminder_follows_edits_and_leaves_a_copy_after_dismissal`](../../crates/longhand/src/workspace/tests/returning.rs) |
| RESEARCH-006–012 | [Import](../../crates/longhand/src/workspace/research/documents.rs), [`moving_across_volumes_preserves_bytes_and_never_overwrites_a_collision`](../../crates/longhand-core/src/items/links.rs), [`undo_detach_keeps_missing_identity_after_path_reuse`](../../crates/longhand-core/src/project/references.rs), [`interrupted_delete_preserves_incoming_references_and_path_reuse`](../../crates/longhand-core/src/items/records/recovery.rs) |
| RESEARCH-013–015 | [Relations](../../crates/longhand-core/src/related.rs), [`related_items_survive_split_merge_id_changes_and_archive`](../../crates/longhand-core/src/related/tests.rs), [`other_pane_page_is_first_and_listed_once`](../../crates/longhand/src/workspace/tests/panes/related.rs) |
| RESEARCH-016–018 | [Bookmarks](../../crates/longhand-core/src/note/bookmark.rs), [`checks_both_byte_lengths_without_truncating`](../../crates/longhand-core/src/web/tests.rs), [`every_source_edit_has_a_recoverable_predecessor`](../../crates/longhand/src/workspace/tests/notes/bookmarks.rs) |
| RESEARCH-019–021 | [Reader search](../../crates/longhand/src/workspace/research/view/search.rs), [`image_details_from_keyboard_and_pointer_and_folder_navigation`](../../crates/longhand/src/workspace/tests/research.rs), [`pdf_reader_annotations_follow_page_and_edition`](../../crates/longhand/src/workspace/tests/research/pdf.rs), [`epub_reader_navigates_finds_and_resumes_the_same_edition`](../../crates/longhand/src/workspace/tests/research/epub.rs) |
| RESEARCH-022–026 | [Player](../../crates/longhand/src/workspace/research/view/player.rs), [isolation](../../crates/longhand/src/playback/isolation.rs), [`related_jump_yields_to_a_seek_during_verification`](../../crates/longhand/src/workspace/research/view/player/tests.rs), [`recording_metadata_survives_move_archive_and_missing_source`](../../crates/longhand-core/src/research/media/tests.rs), [`pending_seeks_keep_the_last_confirmed_resume_point`](../../crates/longhand/src/playback.rs) |

## Observations

The [manual](../../crates/longhand/manual/files.md#playing-recordings) still suggests controlling playback while writing. Change `4701fbec` narrowed [command dispatch](../../crates/longhand/src/workspace/research/view/player/commands.rs). [`recording_in_other_pane_ignores_commands`](../../crates/longhand/src/workspace/tests/research.rs) verifies that an inactive player ignores the command.
