# Review, Issues and manuscript stages

## Scope and identity

### REVIEW-001

**Issues** MUST combine project feedback, stale records,
spelling and grammar. The **Review** inspector MUST show feedback for
the current scene or Codex entry. Review MUST be available without a
stage choice, prior review or agent. Open items MUST NOT prevent ordinary
editing or export.

In **Review**, a collapsed item with a quoted passage MUST show a short
line beside the quote in the color of its group icon. The line MUST sit
under the right edge of that icon. Separators between items MUST start at
the same inset. The quote, feedback, metadata and expanded details MUST
align with the group label, including on rows without a quote.
An item without a quote MUST omit the short line. The expanded item MUST show only the
full-height selection line and a highlighted header.
Hovering anywhere over a Review item or tabbing to its header MUST preview
its passage without scrolling the document or changing the selection.
Hover MUST preserve focus. The preview MUST highlight visible text and
connect the item to it with a faint line in the group color. For a passage
wholly above or below the viewport, the line MUST end in a directional
arrow at that edge, aligned horizontally with the passage when known
or estimated from its position on the line. Items without a located passage omit the preview.
Only the latest preview MUST appear. It MUST clear on pointer exit or
keyboard blur of its source, closing Review, switching documents or editing
the prose. Opening the item MUST remove the connector, jump to the passage
and keep the destination highlighted while the item is selected in Review.
The selected item MUST stay free of connectors on hover and keyboard focus.
The highlight MUST clear on collapse, closing Review, switching documents
or editing the prose.

### REVIEW-002

Each root MUST produce one item with its own identity,
outcome and availability. Replies and locations MUST stay with that item.
An annotation ID is local to its document. A scene and an entry sharing
an ID MUST remain distinct. The Issues list MUST be derived from these
sources.

| Item | Identity | Source |
|---|---|---|
| Scene comment or text suggestion | Scene ID and root ID | `annotations/<scene>.jsonl` |
| Entry comment or text suggestion | Entry ID and root ID | `entry-annotations/<entry>.jsonl` |
| Issue | Issue ID | `issues/<id>.toml` |
| Record suggestion | Suggestion ID | `suggestions/<id>.toml` |
| Spelling or grammar | Document, slot, rule, range and revision | Session check |
| Stale record | Record kind and ID | Source hashes |

### REVIEW-003

The binder count MUST include each open Feedback root
once and exclude automatic checks. Private highlights, cuts, versions,
reminders, link overrides, TODO and provisional marks and unsupported
annotation kinds MUST stay out of Issues and feedback counts. Unsupported
scene annotations MUST remain hidden in the editor and Review, even when
unplaced. Ordinary saves MUST retain their stored metadata, including the
original wording of legacy `revision` records. Generic anchor rules apply.
Entry **Notes** belongs to its entry. Separate Notes and Research
documents are outside the review scope.

### REVIEW-004

The page MUST combine search with scope, type, author
and status filters. A section includes descendant scenes. An issue
with any matching location MUST appear once. A missing scope MUST yield
no matches. Collapsing a group MUST preserve its count. **Clear filters**
MUST restore open project items and preserve the chosen order.

### REVIEW-005

Selection MUST follow item identity across refresh and
navigation while that row remains available. The page MUST support
reading order, newest first and stage priority within groups. A source
jump MUST prefer the first available location in scope. The writer MAY
preview individual locations, open a source beside the list or return
with Back.

### REVIEW-006

Preview MUST follow live text without moving the source
cursor and distinguish a recorded excerpt from a located passage.
Narrow panes MUST allow switching between list and detail. Wider panes
MUST show both, with a separate source column when space permits.
Read-only review MUST permit inspection and disable acceptance.

## Evidence and discussion

### REVIEW-007

A comment MUST have nonblank text and target a passage,
whole entry or field. From scene prose the writer MAY select text or
place the caret on a word. Replies MUST carry their own ID, author,
date and nonblank body, inherit the root target and require an open
comment or issue. Resolving and reopening a comment MUST affect the
thread together.

### REVIEW-008

An issue MUST include a nonblank summary of at most
400 characters, one kind and at least one distinct passage or entry
location. Kinds are contradiction, plot hole, loose end, unexplained,
continuity and other. Locations MUST have unique IDs within the issue.
Evidence, uncertainty, related records and per-location notes are
optional. A Codex-only issue is valid.

### REVIEW-009

Whole-entry evidence MUST capture a digest of reviewable
content. A whole field MUST use the schema key and record its value or
absence. An absent answer MUST remain distinguishable from a missing
definition. **Name** is addressable. Only Notes and string-valued text
fields support passage targets on entries. A structured field MUST be
addressed as a unit.

### REVIEW-010

Text locations MUST use UTF-8 byte boundaries in the
source slot and remember the quote, context and position. Edits before
the passage MUST move it. Typing at its boundaries MUST stay outside.
Replacing just the passage MUST attach it to the replacement. Removing
the entire passage MUST retain its original anchor as unplaced.

### REVIEW-011

After external edits, placement MUST prefer an exact
match at the hint, then use quote and context and allow a confident
close match. Uncertain placement MUST remain unplaced. **Place at
selection** MUST keep the document, slot and a suggestion's original
expected text. A changed, missing or unplaced source MUST NOT by itself
close an item.

### REVIEW-012

New issues MUST be open. **Resolve** and **Dismiss**
MUST retain the issue and record the decision. Dismissal MUST capture
available evidence at decision time and MAY include a reason. Other
decisions MUST NOT retain a reason.
**Reopen** MUST clear the current decision. **Delete** MUST remove the
issue. Only the writer decides issues. [Agent rules](agents.md)
separately govern withdrawal and repeated reports.

### REVIEW-013

Each suggestion MAY link to one issue. Several suggestions
MAY link to the same issue. Creating a link MUST check the referenced
issue. Adding evidence, discussing an issue or deciding a linked
suggestion MUST NOT resolve it. Removing a link MUST preserve the
suggestion.

### REVIEW-014

Independent replies MUST survive refresh and reopening.
Scene annotation saves MUST merge independent additions by ID and detect
competing edits to the same record. Parsing MUST preserve unknown
annotation keys, kinds and malformed lines. Unreadable feedback MUST
be reported and its unsafe actions blocked until recovery.

## Suggesting and deciding

### REVIEW-015

Each editor MUST start in **Editing**. **Suggesting**
MUST apply locally to editable scene prose, the active scene in Draft
or editable entry Notes. A replacement MUST stay within one source.
Typing at a point proposes insertion. Backspace and Delete at a point
MUST respect grapheme boundaries. The unchanged source MUST continue
to supply the draft and exports until acceptance.

### REVIEW-016

A typing session MUST update one proposed change, including
its optional reason. Composition, undo and redo MUST stay in that input.
A pause, leaving the input, saving or turning off Suggesting MUST flush
changes. Escape MUST discard unsaved input. Returning to the original
MUST withdraw any saved proposal from that session. Failure MUST keep
the input available for copying or retry and block navigation that
would lose it.

### REVIEW-017

A new text suggestion MUST retain an expected anchor
separately from its moving location and specify different replacement
text. An empty replacement deletes the quoted text. Applying a suggestion
MUST require an open, placed, unambiguous match to the expected quote.
Repeated quotes MUST have unique matching context. Insertions MUST match
both sides. Returned nonempty passages MUST additionally match at least
one side of the original context.

### REVIEW-018

The writer MUST be able to compare a change before accepting.
Review and Issues MUST show the original and proposed wording of text
suggestions under **Before** and **After**, including insertions and
deletions. A replaced suggestion MUST require renewed review. Missing
or conflicting targets MUST block acceptance and allow rejection of
readable open suggestions. Rejection MUST leave the source unchanged.
Accepted and rejected suggestions MUST retain their decisions and
leave the open list. A suggestion MUST NOT be applied again while closed.

### REVIEW-019

The desktop MUST save open edits before accepting a record
suggestion and stop on save failure. With History available it MUST
checkpoint the original before applying a record edit and stop if the
checkpoint fails. Acceptance MUST recheck the saved suggestion and
target. A failed decision write after a successful source write MUST
be reported. Recovery of an already applied insertion MUST avoid
inserting it twice.

### REVIEW-020

Entry acceptance MUST validate identity, type, field
definitions and changed values against the current sheet. It MUST
compare name, each affected field, timed changes and Notes independently.
For each proposed difference the current value MUST equal either the
base or the proposal. Any other value blocks the whole change.
Unrelated fields and unknown metadata MUST survive. The writer MUST be
able to accept an explicit suggestion on an unreviewed entry. A substantive
edit from acceptance MUST make that entry `human`.

### REVIEW-021

Other story records and schemas MUST match the saved
base or the already applied proposal. Story edits MUST revalidate
references and supporting scene hashes. Proposed [views](datasets.md)
MUST have an unchanged base and pass a fresh preview against saved
data before installation.

For a route, custom unit, travel mode or coordinate frame deletion,
acceptance MUST reread the saved file, verify the base and derive the
removal again from the named target. Missing, changed or ambiguous targets
and mismatched proposals MUST block acceptance. Other definitions MUST
survive. Rejection MUST leave the travel data untouched.

### REVIEW-022

In the scene editor, accepting or rejecting a suggestion
and resolving a comment MUST support undo.

### REVIEW-032

After a successful text suggestion decision, a visible suggestion underline
SHOULD fade out over 180 ms on the replacement for acceptance or the original
wording for rejection. The text, decision and commands MUST update immediately.
Hidden, stale or conflicting marks, empty ranges and reduced motion MUST leave
no lingering underline. Edits, undo and a later decision MUST clear the fade.

[Editor tests](../../crates/longhand/src/editor/annotations/tests/dissolve.rs)
inspect the animated underline. [Review inspector tests](../../crates/longhand/src/workspace/tests/review/inspector.rs)
exercise a rejection saved from the inspector.

## Checks

### REVIEW-023

Background checks MUST use the manuscript's effective
style for scenes and project defaults for Codex Notes, summaries and
long text. Whole project includes unplaced scenes. Live values MUST
take precedence over saved ones. Spelling MUST be separate from
Grammar, which includes punctuation and style.

### REVIEW-024

Checks MUST report coverage, publish partial results and
support stop, resume and retry. Closing the last dependent view MUST
stop the scan. The session MAY reuse current results. Cancelled work or
older revisions MUST NOT replace newer results.

### REVIEW-025

A named fix MUST verify the diagnostic and current source
and edit directly even in Suggesting. A matching open checker suggestion
MUST suppress duplicate display in the general list. Rejection MUST
leave the live check available if the problem persists.

### REVIEW-026

**Ignore here** MUST persist one anchored occurrence in
its slot, allow **Stop ignoring** and cease matching changed wording.
Project-wide ignores MUST match rule and flagged text. Dictionary
additions MUST apply across the project. Disabled rules MUST take
precedence over enabled rules.

### REVIEW-027

Stale records MUST remain a separate group. Reviewing
source differences MUST leave stale status untouched. **Mark up to date**
MUST refuse to certify a source changed since the comparison.

## Stage and progress

### REVIEW-028

Stage MUST resolve from manuscript override, project
default, then Draft. Reset MUST remove the selected override or default.
Changes MUST save immediately and preserve progress detail, goals,
scene status, review decisions, editing mode and export choices.

### REVIEW-029

Stage priority MUST put issues first in Plan and Revision.
Editing MUST order suggestions, comments and issues.
Proofreading MUST put spelling and grammar before feedback. Draft and
Complete MUST preserve ordinary feedback order.

### REVIEW-030

Marking a scene reviewed MUST save it first and record
the time and prose hash in `stats/reviews/<scene>.jsonl`. The last valid
decision in file order wins. Repeating the same decision MUST preserve
its date. No decision or a reopen means Pending. A finished review
means Reviewed while the hash matches and Changed since review
otherwise. Returning to identical prose MUST restore Reviewed.

### REVIEW-031

**Next scene to review** MUST seek pending and changed
scenes in scope after the current one, wrapping once. Whole project
includes unplaced scenes last. A changed scene MUST keep credit on its
latest completion day. Reopening MUST remove credit. Each closed issue
MUST count once project-wide and once per book containing a referenced
scene, with dismissals separate from resolutions.

## Evidence

| IDs | Implementation and named tests |
|---|---|
| 001–006 | [List](../../crates/longhand/src/story/issues_view/model.rs), [workspace tests](../../crates/longhand/src/workspace/tests/review.rs) `issues_lists_all_open_roots_and_preserves_selection`, [preview tests](../../crates/longhand/src/workspace/tests/review/split.rs) `preview_tracks_unsaved_prose_without_moving_the_editor` |
| 007–014 | [Targets](../../crates/longhand-core/src/project/feedback/targets.rs), [operations](../../crates/longhand-core/src/project/feedback/operations.rs), [tests](../../crates/longhand-core/src/review_tests.rs) `threads_and_locations_survive_reload_and_follow_ids`, [annotations](../../crates/longhand-core/src/annotation/tests.rs) `edits_that_remove_all_of_a_range_orphan_it` |
| 015–022 | [Typing](../../crates/longhand/src/workspace/suggesting.rs), [tests](../../crates/longhand/src/workspace/tests/annotations/suggesting.rs) `failed_save_keeps_the_input_and_blocks_navigation`, [text validation](../../crates/longhand-core/src/annotation/suggestion.rs) `saved_anchor_moves_but_the_expected_text_survives`, [record decisions](../../crates/longhand-core/src/record_suggestion.rs), [tests](../../crates/longhand-core/src/review_tests.rs) `independent_fields_merge_and_overlapping_changes_stay_pending` |
| 023–027 | [Checks](../../crates/longhand/src/workspace/review/checks.rs) `cancelled_and_old_answers_cannot_overwrite_current_results`, [tests](../../crates/longhand/src/workspace/tests/diagnostics.rs) `proofreading_unopened_sources_and_folding_suggestions` |
| 028–031 | [Decisions](../../crates/longhand-core/src/project/reviews.rs), [counts](../../crates/longhand-core/src/stats/revision.rs), [tests](../../crates/longhand-core/src/stats/revision/tests.rs) `last_valid_decision_wins_across_old_passes`, [stage tests](../../crates/longhand/src/workspace/tests/review/stage.rs) `stage_priority_reorders_feedback_without_losing_selection` |
