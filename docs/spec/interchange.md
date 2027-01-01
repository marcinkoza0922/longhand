# Import, collation, reading and export

Import plans describe additions. Collation plans interpret binder items. Samples select part or all of a collated book. Archives carry project files independently.

## Bringing material in

### IO-001

Import document MUST recognize DOCX, ODT, RTF, Markdown and text. Welcome import MUST propose a new project named from the file, require a new or empty destination and publish only the reviewed plan. Cancelling the folder chooser MUST return to preview. Existing projects MUST route by the focused destination, asking when necessary. Notes and Research use [file choices](research.md#files-identity-and-authority).

### IO-002

A manuscript drop MUST append inside a folder, insert after a document or use the indicated gap. Preview MUST show placement and inherited exclusion. Appending at the manuscript root, a manuscript folder or a Part MUST default to chapter splitting. Other positions MUST start with one document per file. The writer MAY change titles, divide files into scenes or chapters, reorder files and remove them.

### IO-003

Changes to split rules MUST update the proposed structure, openings, counts and warnings. Unreadable batch entries MUST block confirmation until removed. Cancellation MUST add nothing. Confirmation MUST resolve the parent and any neighboring item by identity. A changed destination MUST require renewed placement and confirmation.

In a narrow pane, **Preview** and **Edit rules** MUST switch between
full-width views of the same import plan. Switching MUST preserve field
values, warnings and both scroll positions. Scrolling keys MUST act on
the visible surface. A focused rule MUST stay visible if the pane narrows.
Import and Cancel MUST remain
available on either view. See the [Import tests](../../crates/longhand/src/workspace/tests/import.rs).

### IO-004

A chapter rule MUST support first- or second-level headings or a pattern such as `Chapter #` with decimal, Roman or spelled-out numbers. Scene boundaries MAY use break lines, subordinate headings or page breaks. Consumed delimiters MUST leave the prose. Disabled heading and break rules MUST retain the corresponding text. Empty splits MUST drop out. Footnotes MUST be renumbered by scene.

### IO-005

Higher headings above second-level chapters MUST supply parts where supported. A single unnumbered heading over the whole book MUST be treated as a title with a warning. Prose before the first chapter MUST be kept. Missing structural levels or other omitted material MUST be reported in the preview.

### IO-006

Office readers MUST retain supported paragraph and character formatting, headings, breaks and footnotes, converting endnotes to footnotes. They MUST warn about detected unsupported content, retain insertions, omit deletions and comments and flatten table cells into paragraphs. RTF MUST preserve paragraphs and emphasis and warn about dropped content. Document import MUST leave the source intact.

### IO-007

Scrivener import MUST build a new project from the binder and available version 2 or 3 files. Draft order MUST govern chapters and scenes. Folder text precedes its children. Folder-only groupings can supply parts. Flattened levels and unreadable documents MUST produce warnings. Import MUST retain synopsis, label, status and compile exclusions as metadata, collect document notes and research text in Notes, copy research files and skip Trash.

### IO-008

Applying a plan MUST check destinations before writing, allocate distinct IDs and avoid overwriting existing notes, research or prose. Successful in-project import MUST separate prior changes from the import in History when commits succeed and open the first new scene if present. On a later write error the app MUST report failure and show completed additions in the binder.

## From binder to book

### IO-009

Collate MUST save both panes first, retain binder order, omit unplaced scenes and offer the whole binder or one top-level folder. Descendants MUST inherit exclusions, including the chosen root's. **Include** MUST override even temporary inherited exclusions for that folder or document without changing siblings, ancestors or the binder. Designation overrides outrank hints, which outrank grouping rules.

### IO-010

Auto MUST resolve structure using the following rules. A document scoped as the root itself defaults to a scene. Explicitly plain legacy folders and files default to groups and scenes respectively.

| Input | Result |
|---|---|
| Group | Transparent container |
| Volume, Book, Part, Act | Nested division, heading depth capped at four |
| Chapter | Numbered opening |
| Special section such as Prologue | Unnumbered opening. Plate suppresses the title. |
| Scene | Join the open chapter or an untitled run |
| Section | Document continues preceding prose like Continue. Folder is transparent like Group, including for automatic depth and height. |
| Continue | Join the previous scene in that run or chapter without a separator when possible |
| Unhinted within a chapter or special section | Folder becomes a group, document becomes a scene |
| Other unhinted document or innermost folder | Chapter |
| Higher unhinted folder | Part above chapter folders, Book at greater heights |

A Scene folder MUST start a new scene at its first surviving prose even
when its first document is a Section. This boundary MUST survive empty
files, exclusions and export filters. Subsequent Sections MUST continue
without an ornament in Draft and assembled output unless an explicit
visible break intervenes. A temporary designation MAY change the folder's
role for the current collation.

### IO-011

Collate MUST also offer chapters and scenes, a division above chapters, one chapter per document and a single run. Reset MUST clear overrides and restore Auto. **Export collated draft** MUST pass choices to Export without changing the binder or ordinary Reading mode.

For a series' **Whole manuscript**, Export MUST preview and write the selected **Manuscript**, initially the active or first available book. Changing books MUST retain collation choices including inherited exclusions. Explicit folder scopes MUST remain fixed.

### IO-012

Reading mode MUST save both panes, refresh and compile the chosen book with default selection. It MUST omit empty and excluded scenes, allow selection and copying without editing, support paging, scrolling, contents and footnote return, and restore the previous workspace on exit. Position and display choices MUST be local per book. A disk refresh MUST attempt to resume the updated text and report compilation failure.

### IO-029

After selection, each explicit opening MUST apply to the first surviving
heading or text in its subtree. The nearest explicit choice wins at a
shared boundary. Joined scenes MUST retain interior openings and source
IDs. Print editions MUST allow continuous flow, start a fresh page or
advance to recto as requested, reusing eligible empty pages. Reveal after
page turn MUST start on a later physical spread than the preceding text
in facing editions and on a fresh page in single-page editions. Preview
MUST check physical placement after pagination. EPUB MUST request a page
break for New page, Recto and Reveal after page turn and explain in preview
that the reader controls parity. Reading mode MUST flow continuously.

Generated print contents, bookmarks and EPUB navigation MUST omit hidden
entries and promote visible descendants. The full reading order, headings
and link targets MUST remain available. See the
[collation tests](../../crates/longhand-core/src/collation/tests.rs).

### IO-030

An explicit visible break MUST override Continue, including temporary
joins, after filtering. The first included scene MUST omit its incoming
break. A generated heading may serve as the transition. Reading mode
MUST show an ornament. Editions MUST use the separator or a visible
asterisk when blank. Standard manuscripts MUST use a centered `#`.
Paged output MUST keep the mark with the following prose.

## Selection and delivery

### IO-013

Ordinary Export MUST start with the active manuscript or the first available book, validate book boundaries and use that book's order, title, byline, cover and templates. The byline defaults to the author. The language follows the spelling dialect. Cover changes MUST persist independently of export cancellation. Removing a cover MUST leave the picture on disk.

### IO-014

Manuscript MUST start with the whole book subject to the status filter. Submission MUST default to standard Word. Beta reader MUST start without contact details in Book PDF or draft Word where PDF is unavailable. Saved presets MUST keep separate local choices per project.

### IO-015

Chapter selection MUST interpret comma-separated one-based positions and inclusive ranges in the collation plan, deduplicate and retain reading order. Blank selects all. Invalid positions, descending ranges and nonpositive or malformed word limits MUST block export. For example, `3, 1-2, 2` selects positions 1 through 3 once.

### IO-016

Export MUST filter by minimum scene status before counting, omit empty scenes and unused containers and stop before the first complete paragraph that exceeds the remaining allowance. A limit excluding the first paragraph MUST block export. Authored headings count. Generated titles, breaks and footnotes do not. The sample MUST retain reachable notes numbered across the book.

### IO-017

Preview MUST identify the selection, exclusions, counts, first and last passages, partial chapters and included scenes in reading order. Non-PDF pagination is approximate. Manuscript outputs MUST omit private highlights, review records, unsupported annotations, cuts, scene metadata, Codex and story records. Text backgrounds MUST require opt-in and a supporting layout.

Preview MUST count open TODOs and provisional marks overlapping sampled text, including reachable footnotes, once each. **Continue** MUST preserve source scenes for preview and recording.

### IO-018

The following format rules MUST apply. Template layouts use authored chapter openings and scene separators. Scene labels alone do not create printed headings.

| Format | Output |
|---|---|
| Standard DOCX, ODT or manuscript PDF | Letter or A4, one-inch margins, double-spaced 12-point type, cover, running header, chapter titles and centered `#` separators. Retain emphasis and small caps. Omit draft colors, underline and strikeout. Default to image placeholders. **Embed images** includes the artwork without requiring Draft formatting. |
| Draft DOCX, ODT or manuscript PDF | Template layout with supported draft styles and embedded artwork |
| EPUB 3 | Chapter navigation, linked endnotes with return links, optional cover and embedded artwork including unsplit panoramic spreads |
| Markdown | Title, author and language, hierarchical headings, bracketed style spans and relative references to the sample's images in a sibling `media/` folder |
| Book PDF | Reading layout or print edition with bundled fonts and embedded artwork |

Reading exported Markdown back MUST preserve the words in bold and italics,
including where the two meet inside a word. Paired spreads MUST keep each
side's blocks together in left-to-right order and retain image fit and bleed.

Times and Courier MUST select bundled [Tinos and Courier Prime](../../crates/longhand-pdf/src/tests/files.rs)
in manuscript PDF, Times New Roman and Courier New in DOCX and ODT.
Dialog, preview, file and record MUST agree.

### IO-019

Saving a print edition MUST persist named, book-specific settings independently of prose, other editions and submission presets. The designer MUST support trim, mirrored margins, gutter, bleed, spread handling, typography, chapter openings, running heads, folios, ordered front and back matter and named style overrides. Direct formatting takes precedence. Extra matter stays out of writing goals.

### IO-020

PDF preview MUST distinguish physical pages from folios, support facing pages and chapter navigation and flag stale previews. Print checks MUST report missing artwork and low effective raster resolution. Export MUST require the successful current render and save those PDF bytes, including unsaved layout changes.

### IO-021

Manuscript and archive export MUST save both panes before starting and recheck after destination selection. Conflicts MUST stop the write. A changed manuscript proof, cover or settings MUST require refreshed confirmation. An added extension MUST NOT bypass overwrite confirmation. A copy containing contact details MUST go outside the project or under ignored `exports/`. Output MUST replace the destination atomically.

Markdown export MUST copy referenced images first, reuse identical files and leave the Markdown destination untouched on missing artwork, media path symlinks, conflicts or copy failures.

### IO-022

Optional snapshots MUST cover the whole project. Records MUST preserve exported passages, order, options and output fingerprint, excluding contact text. Recording MUST follow a successful write. Retries MUST leave the file untouched. Export MUST NOT send files. Only **Mark as sent** records sending.

## Returned Word drafts

### IO-023

Compare returned draft MUST require a recorded Word export with available History. Preview MUST compare sent passages, returned DOCX and current prose without writing, count overlapping tracked and plain edits once and warn about unsupported content. Missing chapters or text beyond a sample MUST NOT imply deletions.

### IO-024

Ambiguous placements MUST require an explicit match. Conflicting or unmatched edits MUST stay out of automatic replacement. Comments MAY be placed independently, including on a preselected passage. Already applied or previously imported items MUST NOT create duplicate feedback.

### IO-025

Add to Issues MUST save both panes and validate the baseline, choices, scene membership, prose, ranges and disk state before writing selected annotations. It MUST leave manuscript text unchanged. Success MUST open Issues for this import. On partial failure it MUST report progress and allow retry without duplicating saved items, even closed ones.

## Project archives

### IO-026

A `.longhand.zip` MUST include current project files including ignored or oversized local references and recorded samples. It MUST exclude root `exports/`, its own output, generated folder icons and nested Git directories, and report skipped symbolic links and special files. Include history MUST be off by default.

### IO-027

Include linked research files MUST be independent of history. When enabled, packaging MUST resolve live grants, reject occupied destinations and package each linked original as local under its existing ID without changing the source project. Omitted references MUST be reported. Device grants MUST stay local.

### IO-028

Extraction MUST require a new or empty destination, one project root and a manifest. It MUST reject traversal, absolute paths, symbolic links and special files, omit Git hooks, replace inherited Git configuration and clean up failed extraction. The project ID MUST survive. Without history, extraction MUST initialize fresh history. Snapshot names alone cannot recover earlier versions.

## Evidence

| Requirements | Implementation and example tests |
|---|---|
| IO-001–008 | [Import](../../crates/longhand-core/src/import.rs), [placement](../../crates/longhand/src/workspace/import.rs), [`a_removed_destination_requires_a_new_position_and_confirmation`](../../crates/longhand/src/workspace/tests/import/documents.rs), [`footnotes_are_renumbered_per_scene`](../../crates/longhand-core/src/import/split/tests.rs), [`tracked_changes_and_tables`](../../crates/longhand-core/src/import/docx/tests.rs), [`nested_folders_flatten_in_order`](../../crates/longhand-core/src/import/scrivener/tests/crafted.rs) |
| IO-009–012 | [Collation](../../crates/longhand-core/src/collation/plan.rs), [handoff](../../crates/longhand/src/workspace/collate.rs), [reader](../../crates/longhand/src/workspace/reading_mode.rs), [`ephemeral_overrides_and_continue_joins_do_not_mutate_structure`](../../crates/longhand-core/src/collation/tests.rs), [`collating_the_whole_series_follows_the_book_chosen_in_export`](../../crates/longhand/src/workspace/tests/series.rs), [`disk_edit_auto_refreshes_reading_mode`](../../crates/longhand/src/workspace/reading_mode/tests.rs) |
| IO-013–018 | [Sample](../../crates/longhand-core/src/manuscript/sample.rs), [`capped_sequel_filters_before_counting_and_remaps_reachable_notes`](../../crates/longhand-core/src/manuscript/sample/tests.rs), [`epub_bundles_media_and_renders_all_forms`](../../crates/longhand-core/src/export/images_tests.rs), [Desktop export](../../crates/longhand/src/workspace/tests/export/selection.rs) |
| IO-019–022 | [Write checks](../../crates/longhand/src/workspace/export/write.rs), [media conflicts and links](../../crates/longhand-core/src/export/images_tests.rs), [`bleed_matter_plates_and_dpi_warnings_apply_to_edition_preview`](../../crates/longhand-pdf/src/tests/editions.rs), [`cancelled_and_failed_writes_publish_nothing_and_record_retry_never_rewrites`](../../crates/longhand/src/workspace/tests/export/submissions.rs) |
| IO-023–025 | [Placement checks](../../crates/longhand-core/src/import/returned/write.rs), [`compare_cancel_review_reopen_reject_apply_undo_and_repeat`](../../crates/longhand/src/workspace/tests/export/returned.rs) |
| IO-026–028 | [Archives](../../crates/longhand-core/src/export/archive.rs), [linked sources](../../crates/longhand-core/src/export/archive/linked.rs), [`a_full_disk_at_sync_leaves_the_previous_archive_intact`](../../crates/longhand-core/src/export/archive/tests/packing.rs), [`git_hooks_are_never_unpacked`](../../crates/longhand-core/src/export/archive/tests/unpacking.rs) |

## Observations

Previously, [desktop export](../../crates/longhand/src/workspace/tests/export/selection.rs)
skipped the [Markdown media copy](../../crates/longhand-core/src/export/images_tests.rs)
and tied embedding to Draft formatting. IO-018 and IO-021 describe the corrected behavior.
