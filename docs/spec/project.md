# Project files and manuscript structure

## Opening and creating projects

### PROJECT-001

A folder and its root `longhand.toml` MUST open the same project
in place, including after a move or folder rename. The manifest UUID MUST
identify the project for device-local UI state and backup records. The
manifest title supplies the work’s name independently of its path.

### PROJECT-002

Desktop creation MUST trim the project name, reject an empty
name, `.`, `..` and path separators, and append `.longhand` to the folder
unless already present, ignoring case. Creation MUST refuse a nonempty
destination, assign a fresh UUID, initialize the manuscript and Codex, and
make an initial local Git commit.

### PROJECT-003

**Start writing** MUST create a Chapter 1 folder containing
one empty, untitled document. Configured creation MUST seed the chosen
preset and selected opening and closing documents in reading order.
Presets MUST leave subsequent nesting and ordering editable.

Changing genre or world in **Customize project** MUST update only the
suggested Codex defaults. It MUST preserve custom subtypes and remember
explicit checkbox choices by type ID, including when a suggestion goes
away and returns. If a new suggestion has the ID of a custom subtype,
the writer's definition MUST take precedence. A category's checkbox
controls initial binder visibility. A subtype's checkbox controls creation.

### PROJECT-004

Opening MUST reject an absent or invalid manifest and a
malformed structure file. A missing structure file means an empty order.
An unreadable individual scene MUST be reported by path and left in place.
Other valid scenes MUST remain available. A placement with no readable
file MUST be reported. A readable file without a placement is unplaced.

### PROJECT-005

The project MUST use the following file boundaries. Optional
files and folders can be absent until needed. Opening a live project can run
recovery and refresh generated agent files.

| Path | Authority |
|---|---|
| `longhand.toml` | Format, UUID, title, author, settings, styles, templates and manuscript overrides |
| `manuscript/structure.toml`, `manuscript/scenes/<id>.html` | Placement and order, then individual scene details and prose |
| `media/` | Manuscript images |
| `codex/`, `threads/` | Types, entries including events, calendars, facts and plot threads |
| `annotations/`, `entry-annotations/`, `issues/`, `suggestions/` | Scene and entry feedback, issues and record changes |
| `notes/`, `research/`, `item-links/`, `related.toml` | Pages and reference material, UUID records, attachments and relationships |
| `transcripts/<uuid>/<hash>.json` | Recording transcripts by item and edition |
| `views/`, `assessments/`, `editorial/` | Saved views, assessment evidence and instructions |
| `stats/`, `snapshots.jsonl`, `submissions/` | Sessions and reviews, named revisions and recorded exports |

## Identity and scene files

### PROJECT-006

Slug IDs MUST contain 1–88 lowercase ASCII letters, digits
and single internal hyphens. Generation from a title MUST fold supported
accented Latin letters, join across apostrophes, separate words with hyphens
and distinguish collisions using the first free suffix starting at `-2`.
For example, two scenes titled “Mara’s Café” yield `maras-cafe` and
`maras-cafe-2`.

### PROJECT-007

A scene’s filename stem MUST determine its identity. A
conflicting metadata ID MUST produce a file problem and be corrected in
memory. Editing the scene MUST target its own file. Renaming a scene MUST
preserve its ID and synchronize the title of its single-document section.

### PROJECT-008

**Change ID** on a scene MUST reject occupied destinations,
including another placement with a missing file, and check affected files
for concurrent changes. On success it MUST change the filename and metadata
ID, update the placement and known story and issue references, move annotations
and reviews and retarget related items. Section IDs and scene IDs belong to
separate namespaces.

### PROJECT-009

A scene MUST round-trip as UTF-8, well-formed HTML with prose
in the body and XML-escaped YAML metadata in the `longhand` template.
Prose-only editing MUST preserve the YAML including comments. Editing details
MUST preserve unknown metadata fields. A supported body or article without
details MUST use the filename stem for its initial ID and title. Malformed
or unsupported markup MUST produce a file problem.
Empty or unfinished small caps syntax in the editor MUST survive saving
as literal text. An empty small caps element is invalid in scene HTML.

Newly written scenes MUST use the HTML doctype, `data-longhand-version="1"`
on `head`, semantic body elements,
the project stylesheet and the [static formatting subset](../design/file-formats/scenes.md).
Readers MUST reject unknown HTML profile versions. Unversioned scenes MAY open
if they meet the same rules. Project reads and writes MUST validate elements, attributes, style references,
CSS declarations and resource paths. An incompatible external change MUST
remain on disk, including during autosave. The writer MAY repair and reload
that scene independently of the others.

## Order and membership

### PROJECT-010

Structure MUST store a flat list of `[[section]]` rows with
`id`, `title`, `level` and optional parent `in`. Readers MUST accept parents
listed after children. Writers MUST use preorder, preserving sibling order.
Unknown top-level tables, duplicate section IDs and duplicate placements of a
scene MUST fail loading. Broken parents, children inside documents and
multi-file modern documents MUST be reported as structural problems.

### PROJECT-011

Ordinary new items MUST be folders or documents. A folder can
hold either kind. A document MUST be a leaf naming one scene in `scenes`.
**Convert to folder** MUST retain its original prose as the first child.
Moving a folder MUST carry its subtree, reject cycles and leave prose files
at their existing paths. Applying a previewed move MUST reject a changed
order in memory or on disk.
Changing legacy levels MUST NOT turn a folder with children into a document.

### PROJECT-012

A collation hint MUST guide assembly without restricting
nesting. Resolve an explicit hint first, then a legacy item role, then a
legacy level. A missing hint on an ordinary folder or document allows
automatic inference. Older containers holding scenes directly MUST be
normalized in memory when their levels define a direct nonprinting leaf.

The binder MUST number repeated resolved hints in tree order, counting
folders and documents together, including empty and excluded items.
Each hint has its own count. A singleton has no number. The manuscript
setting `numbering_scope` defaults to `whole_manuscript`. Each explicit
book may override it. With `direct_parent` each immediate parent has
its own count, including the shared root for top-level items. Numbers
are derived and independent of filters and collation choices.
See [numbering tests](../../crates/longhand-core/src/structure/numbering.rs).

### PROJECT-013

A placed document belongs to the active draft exactly when
neither it nor an ancestor is excluded. Saved manuscript totals and default
whole-project collation MUST follow that set in reading order. Moving a document under
an excluded folder MUST preserve its own flag, hint, prose and links. Moving
it back out restores inclusion if no exclusion remains.

### PROJECT-014

Deleting a folder MUST promote its children in order. Any
scenes held directly by the deleted section become unplaced. Deleting a
scene MUST remove its placement, prose file and scene annotations. **Undo
Binder Change** MUST operate separately from text undo and refuse to
overwrite subsequent changes to affected files.

### PROJECT-015

Cutting prose MUST require text on both sides, keep the original
ID on the first half and place the second immediately after it, or leave
both unplaced. The second MUST inherit status, POV, location, author and
template. Anchored feedback MUST follow the text, with spanning passages
retained on the first half. Whole-scene references stay with the first half.
An append without a cut follows [EDIT-030](editor.md#edit-030).

### PROJECT-016

Combining documents MUST check all fragments before writing.
Reject different manuscripts, incompatible nonblank POV, location or timeline
placements, and times relative to fragments being combined. Prepend and
append MUST retain the target’s ID and retarget references. Consolidating a
folder MUST require readable direct documents without subfolders and keep the
first scene’s ID under the folder title.

### PROJECT-023

Folders and documents MUST persist `opening` and `show_in_contents` in
the structure. Missing fields mean edition default and visible. Copies
inherit both choices. Splitting keeps the opening on the original.
Merging keeps the opening of the first text in the result.
Reveal after page turn MUST persist as `opening = "reveal_after_page_turn"`
on the binder item. Changing an opening MUST leave scene HTML untouched.

Scene metadata MUST persist `visible_break` with the following scene.
Missing or false uses the edition default. Copies inherit the choice.

## Works sharing a project

### PROJECT-017

Without explicit manuscripts the project MUST act as one work.
An item’s manuscript role, or its level’s role if the item has none, establishes
a separate work. A title or Book hint alone MUST NOT establish one. **New
manuscript** on an implicit work MUST group the existing order under the
original title, preserve its EPUB identity and add a peer.

### PROJECT-018

Membership MUST follow ancestry. Separate manuscripts MUST
share the Codex, story records and history while retaining separate export
scopes and numbering. For operations using the manuscript destination picker,
use the selected or active manuscript, then the sole choice, and otherwise
ask when several are possible. Ordinary Export follows [IO-013](interchange.md#io-013).

### PROJECT-019

Per-work settings MUST use `manuscript.books.<section-id>`.
Missing goals inherit individually. An absent cover inherits and an explicit
empty cover suppresses it. Changing a manuscript ID MUST carry its overrides
and preserve its EPUB identity. Resolve the first nonblank author in order
from scene, containing section, nearest ancestors, manuscript byline, export
byline and project author.

## Compatibility

### PROJECT-020

New projects MUST start at format 13. The reader MUST accept
formats 4 through 17 subject to validation and reject others. Format 4
excludes manuscript levels with the manuscript role and format 5 requires one.
Opening alone MUST NOT raise the format.

### PROJECT-021

Feature writes MUST raise an older manifest to the necessary
format, retaining a higher version. The historical formats explain files a
reader can encounter.

| Format | Data introduced |
|---|---|
| 4, 5 | HTML scenes, then series |
| 6, 7 | Draft formatting and styles, then templates |
| 8, 9, 10 | Legacy planning fields, Codex events and facts, then item roles |
| 11, 12 | Exclusions and hints, then images and Plate |
| 13 | Issues, suggestions, entry feedback and original suggestion text |
| 14, 15, 16 | Item identities and attachments, transcripts, then related items |
| 17 | Section collation hint |

### PROJECT-022

Before recovery or generating client files, opening MUST reject
populated legacy `findings/` or `proposals/` folders and distinguish a mixed
layout. Populated `issues/`, `suggestions/` or `entry-annotations/` require
at least format 13. The development command `cargo xtask upgrade-review`
MUST stage and validate a separate copy with history and feedback, leave
the source intact and exclude exports, generated desktop icons and local Git
configuration.

## Evidence

| PROJECT | Implementation | Representative tests |
|---|---|---|
| 001–005 | [Creation](../../crates/longhand/src/app/new_project.rs), [project loading](../../crates/longhand-core/src/project.rs) | [refuses_non_empty_dir and broken_files_are_reported_not_fatal](../../crates/longhand-core/src/project/tests/scenes.rs), [project_names_keep_dots_and_only_strip_the_project_suffix](../../crates/longhand-core/src/filename.rs) |
| 006–009 | [Slugs](../../crates/longhand-core/src/id.rs), [scenes](../../crates/longhand-core/src/project/scenes.rs), [HTML](../../crates/longhand-core/src/scene/html.rs) | [a_scene_with_anothers_id_keeps_its_own_file](../../crates/longhand-core/src/project/tests/on_disk.rs), [external_edits_and_unknown_fields_survive](../../crates/longhand-core/src/scene/html/tests.rs), [related_items_survive_split_merge_id_changes_and_archive](../../crates/longhand-core/src/related/tests.rs) |
| 010–014 | [Order](../../crates/longhand-core/src/structure.rs), [hints](../../crates/longhand-core/src/structure/hints.rs), [binder undo](../../crates/longhand/src/workspace/binder_undo.rs) | [ids_and_scenes_appear_once](../../crates/longhand-core/src/structure/tests.rs), [excluded_folder_drops_subtree_from_counts_reading_order_and_collation_while_keeping_hints](../../crates/longhand-core/src/collation/tests.rs), [binder_undo_walks_moves_and_deletion_in_order](../../crates/longhand/src/workspace/tests/quality.rs) |
| 015–016 | [Split](../../crates/longhand-core/src/project/split_merge.rs), [combine](../../crates/longhand-core/src/project/combine.rs) | [passages_follow_their_text_there_and_back and combinations_check_every_fragment_before_writing](../../crates/longhand-core/src/project/tests/split_merge.rs) |
| 017–019 | [Presets](../../crates/longhand-core/src/project/items.rs), [series](../../crates/longhand-core/src/project/series.rs), [author](../../crates/longhand-core/src/project/sections/author.rs) | [the_first_sequel_preserves_the_novel_and_shares_the_codex](../../crates/longhand-core/src/project/items/tests.rs), [two_books_share_mara_and_keep_their_own_exports_after_a_move_and_id_change](../../crates/longhand-core/src/project/series/tests.rs) |
| 020–022 | [Versions](../../crates/longhand-core/src/manifest.rs), [review checks](../../crates/longhand-core/src/project/review_format.rs), [conversion](../../crates/xtask/src/upgrade_review.rs) | [opening_and_refreshing_wait_for_the_first_review_write](../../crates/longhand-core/src/project/review_format.rs), [upgrade_keeps_sources_history_and_feedback](../../crates/xtask/src/review_tests.rs) |
