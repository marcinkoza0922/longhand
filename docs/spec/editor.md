# Draft, editing and revision

Draft is the editable manuscript view for one file or a sequence of files. [Reading mode](interchange.md#from-binder-to-book) displays the assembled book. A passage belongs to one scene. Offsets below are UTF-8 byte positions on character boundaries and ranges exclude their end.

## What an edit affects

### EDIT-001

A manuscript document MUST open as one formatted page backed by the scene's HTML file. Supported formatting markers MUST stay concealed during editing. The title edits scene metadata independently of prose. Clearing it MUST preserve the ID and leave the field blank. Navigation labels MAY show up to six opening words, truncated after 60 characters, falling back to Untitled scene.

### EDIT-002

A folder in Draft MUST present its documents together in binder order. Editing a paragraph MUST target its scene, with independent annotation state, undo and file saves. The live folder count MUST include unsaved child edits. Empty folders MUST offer creation. A planning filter MUST NOT remove prose from Draft.

### EDIT-003

The Draft header MUST follow the scene being edited or the scene at the top while reading. Opening a scene separately from Draft MUST offer neighboring excerpts where available and a return to the edited passage. A scene already open beside Draft MUST receive focus there. Previous and Next document buttons MUST start at the adjacent document's beginning and stop at manuscript boundaries.

### EDIT-004

Paging and scrolling to the top or bottom MUST preserve selection and exclude extra typewriter space from the bottom. Typing MUST reveal the caret again. Typewriter scrolling MUST keep the active line near the middle as the caret moves. A shortened blank line between paragraphs MUST remain editable.

### EDIT-005

Ordinary visits MUST resume saved positions. The editor cache MUST retain up to 20 recently left documents, evicting the least recently left first. Unchanged cached scenes, sheets and pages MUST retain selection, scroll and undo. Changed prose or fields MUST invalidate old undo. Restarts MUST restore saved caret and scroll positions independently of in-memory undo.

### EDIT-006

Word counts MUST count whitespace-separated runs containing an alphanumeric character after removing draft formatting instructions, image syntax and spread fences. A lone dash counts zero and `well—maybe` counts once. Working titles, annotations and text stored only in Cuts MUST stay out of scene totals.

## Writing and formatting

### EDIT-007

Enter in scene prose MUST create a paragraph and Shift+Enter a hard line break, including in modal insert mode. Enter in pages and Codex prose MUST insert a newline. Splitting emphasized prose MUST preserve emphasis on both sides. Cutting or replacing across emphasis boundaries MUST balance surviving text in the same undo step.

### EDIT-008

Single-selection scene copy and cut MUST expose plain text without complete hidden markers and carry the balanced source for internal paste. Formatted paste MUST use supported clipboard HTML only when consistent with the plain words. Plain paste MUST omit rich formatting and treat separate dialogue lines as paragraphs. Delayed rich paste MUST require the same text, selections, modal mode and editor focus on delivery.

### EDIT-009

Enabled autocorrect MUST transform straight quotes contextually, two hyphens into an em dash and three periods into an ellipsis in eligible prose. Code and front matter MUST be excluded. Immediate Backspace MUST allow recovery of the typed punctuation. Typing an opening quote, parenthesis or square bracket around a selection MUST wrap it as one undoable edit.

### EDIT-010

Character formatting MUST affect the selected range or subsequent typing at an empty caret. At an empty caret, character choices MUST combine without inserting placeholders or changing the document until typing begins. Paragraph formatting MUST affect touched paragraphs immediately and preserve pending character choices. The editor MUST indicate mixed values and support named styles, family, 6–144 point size, emphasis, underline, strikeout, small caps, foreground and background, alignment, indents, paragraph gaps and line spacing from 1 to 4. Each application MUST undo as one change.

### EDIT-011

Direct formatting MUST override named styles. Clearing direct formatting MUST preserve private highlights. Changing a shared style MUST update its uses. Undoing the first application MUST leave the style available. Missing fonts MUST retain the requested name. Built-in colors MUST adapt to the writing page. Custom shades MUST retain their RGB values. Saving a palette MUST leave pending passage changes unapplied.

### EDIT-012

Inserting supported artwork MUST reuse a project media path or copy original bytes to a collision-free path under `media/`, including when the source is in Research. Insertion on a blank line MUST produce a figure and insertion within prose an inline image. The editor MUST support inline, figure, plate, panoramic and paired spread roles. Removing an occurrence MUST keep the asset.


### EDIT-027

Block quote MUST toggle paragraph indentation across wraps and hard breaks
for each touched paragraph, excluding one starting at the selection end.

### EDIT-028

Tables and grids MUST support inserting 1–32 rows and 1–6 equal columns,
editing, undo and reopening. Structural markers MUST stay hidden.
Rows MUST top-align cells and match the tallest cell’s height. Empty cells
count as one line. Borders, selections, caret movement and hit testing
MUST share this layout. Reading and export MUST preserve cell contents in row order.

## Marks, placement and decisions

### EDIT-013

Hide All Marks MUST suppress Codex links, comments, suggestions, issues and language diagnostics without clearing ranges or individual preferences. Reminders MUST remain visible. Highlights and TODO or Provisional marks MUST follow their own visibility switches. Hovering grouped gutter or ruler marks MUST preview without moving the caret. Activating one MUST focus the indicated passage.

### EDIT-014

Saving a placed anchor MUST keep its quote, start hint and up to 32 bytes of context on each side. Orphans MUST retain their old anchor for recovery and allow manual placement. Replies MUST follow their thread. For an ordinary anchored range, a live edit MUST have these effects.

| Edit | Result |
|---|---|
| Ends before or at start | Shift by the byte length change |
| Starts at or beyond end | Leave range unchanged |
| Wholly inside, including exact nonempty replacement | Include new text |
| Crosses one edge | Trim the affected edge, excluding inserted text |
| Removes the entire passage without an internal replacement | Orphan the annotation. |
| Surrounds a point with deleted text | Orphan the point. Otherwise move it like a range start. |

### EDIT-015

Reopening MUST prefer an exact quote at its hint, then confident exact matches ranked by matching context, proximity and earliest start. Confidence away from the hint requires a quote of at least 32 bytes, absent context on both sides, a complete nonempty side or at least ten matching context bytes. Formatting-aware matching precedes bounded fuzzy recovery, allowing up to one edit per four quote characters. Point anchors MUST use adjacent context where available. Failed recovery MUST leave the passage unplaced.

### EDIT-016

Comment in scene prose MUST use a selection or a word at the cursor. In [Suggesting](review.md#suggesting-and-deciding), an inline proposal MUST keep its own undo and leave source text intact. A relocated anchor MUST NOT change the wording expected by a suggestion. Ambiguity, a changed quote or an unplaced passage MUST block acceptance.

### EDIT-017

TODO and Provisional MUST mark the selection or insert marked text at the caret. Adding one MUST remove overlapping open marks of the opposite kind. Clearing a mark MUST leave the words in the draft. The highlighter MUST allow repeated strokes, recoloring, erasure and one-step undo per stroke. Painting across a gap between same-color highlights MUST join them. Private highlights MUST stay out of Reading mode, manuscript exports and agent annotation lists.

### EDIT-018

Moving a selection to Cuts MUST save it before removal. Undo MUST restore the passage and remove that cut. Restoring a named version MUST first keep the current prose. Stale comparisons MUST NOT replace newer prose. A lost position MUST leave saved text available for copying.

## Splitting and combining

### EDIT-019

**Make scene break visible** MUST toggle the rule under the caret as an
undoable edit. Scene HTML MUST preserve the visible rule as
`<hr data-break="- - -"/>`. Splitting at that rule MUST transfer the
choice to the second scene. Merging MUST restore it between the texts
and retain the first text’s incoming choice.

Split file at cursor MUST require prose on both sides, consume a boundary scene break and open the remainder under the next available numbered title. Split and merge MUST checkpoint before rearranging prose and follow the [project identity and placement rules](project.md#order-and-membership). Writing the destination text MUST precede removing it from the source.

### EDIT-029

The Draft header MUST offer adjacent **New** and **Split** buttons for
the displayed document in a single file or combined Draft. The primary
**New** action and Ctrl+Enter in manuscript prose MUST create an empty
peer directly after that document.
Use its structural hint, then the local majority. An unhinted document
inside a Chapter or Scene without votes defaults to Scene or Section
respectively. Otherwise offer **New document**. The action MUST take
template defaults without prompting. The arrows and manuscript context
submenus MUST offer the same contextual choices for each action. Ctrl+K N
MUST offer both groups together. Ctrl+Shift+Enter MUST remain
an inline scene break.

An ancestor shortcut MUST insert after the entire matching subtree within
the same manuscript. A repeated or inverted path MUST identify the
conflicting items and direct the writer to their collation hints. A new
division or chapter folder MUST contain writable prose. Focus MUST move
to the new text in the same pane, inline within the current Draft when
possible.

### EDIT-030

**Split** and any assigned shortcut MUST use the active editor and create a peer
when the document can have a sibling. For a manuscript stored as one
document, the header MUST open **Split into…** and the menus MUST offer
subdivision and **Reveal after page turn** without a peer action.
The first choice MUST name the result, such as **Split into two chapters**.
The header, manuscript context menu and **Edit** menu MUST offer the
same split choices and disable **Split** without a valid cut in the
target document. A selection or a boundary without prose on both sides
MUST disable splitting while leaving creation available in editable prose.
**Split into…** MUST let the writer choose a child hint or Auto. Subdivision
MUST retain the original binder ID, title, hint, opening, contents flag
and exclusion on the folder. The first child MUST retain the original
document ID. Starting a new child without a cut MUST leave the prose
whole. A new Section beside a Section MUST stay at the same level.
**Reveal after page turn** MUST create a second Section with that opening
at the cursor or append a blank Section at the end. Offer it under
**Split** for a valid cut and under **New** at the end. The action MUST save
both panes and support one binder undo step.

See [drafting actions](../../crates/longhand/src/workspace/drafting.rs),
[desktop tests](../../crates/longhand/src/workspace/tests/drafting.rs)
and [subdivision tests](../../crates/longhand-core/src/project/drafting/tests.rs).

### EDIT-020

Neighbor merges MUST use adjacent scenes in one section or eligible sibling files without headings. The preview MUST offer Prepend, Append or Create folder. Prepend and Append MUST keep the selected file's identity and title and join at a paragraph boundary. Different statuses require a choice. Synopses follow prose order, goals add and threads unite. Create folder MUST keep both files separate.

### EDIT-021

In the second scene after a cursor split, prose Undo MUST exhaust newer text edits first. If the split is the latest binder change, the next Undo MUST reverse it through binder undo and return the caret to the original split point. This applies to standalone and inline Draft editors.

Annotations and issue passages MUST follow their text. A crossing passage MUST stay trimmed to the first half. Each half MUST receive the footnotes it references. Merging MUST disambiguate colliding labels and annotation IDs and keep replies with their root. A current record based on the original scene MUST remain current after splitting. Moving prose MUST earn no writing credit. Binder undo MUST reverse the operation together and refuse to overwrite subsequent changes.

## Finding, replacing and checking

### EDIT-022

Find MUST follow the current file across navigation and pane changes. In a combined Draft this is the scene being edited or, before editing, the scene at the top. Find in Project MUST offer independent Manuscript, Codex, Notes and Research areas. Desktop search MUST include applicable titles, folder names, prose and searchable record fields, with unsaved prose from the active editor and edited Draft children. It MUST exclude annotation threads and skip hidden draft formatting instructions. Showing Replace MUST clear Research until explicitly selected again.

### EDIT-023

Search MUST support case sensitivity, whole words using alphanumeric boundaries and multiline regular expressions. Invalid patterns MUST report why. Empty matches MUST disappear. Results MUST group by document and list at most 5,000 hits while counting all. Regex replacements MUST expand captures. Matching case MUST adapt uppercase and initial capitals only with Match case off.

### EDIT-024

Replacement shortcuts MUST require a visible replacement field. Replace MUST recheck the selected match and advance after success. Replace all MUST count all editable matches in the current scope, including those beyond the display limit. It MUST skip documents in Suggesting. If only one document would change, the prompt MUST show its name when available. If the scope, query, replacement or proposed edits change after confirmation opens, it MUST stop and refresh results.

Replace all MUST checkpoint first, process page renames before deepest-first folder renames, report failed documents and group successful changes in History. Replacements MUST update live scene editors in both panes, including inline Draft children. Replace all MUST be one undo step per open prose editor. For names, titles and other fields, the prompt MUST direct writers to History or say that History is unavailable.

### EDIT-025

Local English checking MUST respect manuscript language settings, project dictionary, Codex names and aliases and Language lexicon forms. After a typing pause, the editor MUST refresh diagnostics against prose, excluding Markdown syntax. Spelling and grammar MUST remain distinguishable without color. The writer MUST be able to navigate problems, apply offered fixes or [ignore a check](review.md#checks).

### EDIT-026

Find MUST seed a nonblank single-line selection or, with an empty selection, the word at the cursor when available. Opening a result MUST navigate to its document and select the passage for prose hits. Enter from results MUST keep keyboard focus in Search. Escape MUST return to the editor.

At the minimum bottom panel height, Search MUST keep the tab bar and a
result row visible. Its options and fields MUST scroll independently of
results and bring focused fields into view. See the [Search tests](../../crates/longhand/src/workspace/tests/search.rs).

## Evidence

| Requirements | Implementation and example tests |
|---|---|
| EDIT-001–006 | [Draft](../../crates/longhand/src/workspace/reading.rs), [editor retention](../../crates/longhand/src/workspace/kept.rs), [counts](../../crates/longhand-core/src/text.rs), [`combined_parent_view_edits_multiple_children_and_saves_each_file`](../../crates/longhand/src/workspace/tests/leaf_and_combined.rs), [`a_document_changed_meanwhile_opens_anew_at_its_cursor`](../../crates/longhand/src/workspace/tests/kept.rs) |
| EDIT-007–012 | [Clipboard](../../crates/longhand/src/editor/clipboard.rs), [formatting](../../crates/longhand/src/editor/draft.rs), [`balanced_cut_and_paste_each_undo_in_one_step`](../../crates/longhand/src/workspace/tests/reliability.rs), [`page_commands_keep_the_selection_and_switch_only_adaptive_ink`](../../crates/longhand/src/workspace/tests/custom_colors.rs), [`insert_inline_vs_block`](../../crates/longhand-core/src/markdown/images.rs) |
| EDIT-013–018 | [Visibility](../../crates/longhand/src/editor/visibility.rs), [anchors](../../crates/longhand-core/src/annotation.rs), [`places_away_from_the_hint_need_context`](../../crates/longhand-core/src/annotation/attach.rs), [`failed_save_keeps_the_input_and_blocks_navigation`](../../crates/longhand/src/workspace/tests/annotations/suggesting.rs), [`a_stale_comparison_cannot_replace_new_prose`](../../crates/longhand/src/workspace/tests/returning.rs) |
| EDIT-019–021 | [Composition](../../crates/longhand-core/src/project/split_merge.rs), [`combinations_check_every_fragment_before_writing`](../../crates/longhand-core/src/project/tests/split_merge.rs), [`binder_undo_reunites_a_split_but_protects_subsequent_edits`](../../crates/longhand/src/workspace/tests/split_merge.rs) |
| EDIT-022–026 | [Scopes](../../crates/longhand/src/workspace/search.rs), [replacement](../../crates/longhand/src/workspace/replace.rs), [confirmation and Draft tests](../../crates/longhand/src/workspace/tests/search/safety.rs), [shortcut tests](../../crates/longhand/src/search_panel/tests.rs), [`replace_all_renames_scenes_sections_notes_and_note_folders`](../../crates/longhand/src/workspace/tests/search.rs), [`listing_stops_at_the_limit_but_counting_doesnt`](../../crates/longhand-core/src/search/tests.rs), [`markdown_syntax_is_skipped`](../../crates/longhand-core/src/language/tests.rs) |

## Observations

[Find in Project](../../crates/longhand/src/workspace/search.rs) adds Research when opening from a manuscript-only selection. [Showing Replace](../../crates/longhand/src/search_panel.rs) clears it again.
