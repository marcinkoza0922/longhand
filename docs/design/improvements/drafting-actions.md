# Creating and splitting while writing

## The writing experience

Finish a chapter, press `Ctrl+Enter` and type the first line of the next
one. Keep the same editing mode, with the caret in the prose. This should
take the same effort in a book of single-file chapters as in a chapter
made up of half a dozen scenes.

The [binder](../sections/manuscript-levels.md) already lets a Chapter be
a document or a folder. Apply that principle throughout Draft. A hint
describes the item's role in the book. A folder lets the author divide
the item as the writing grows.

Use adjacent **New** and **Split** buttons in the Draft header. Give each
action and its arrow separate accessible names.
The label follows the document the header identifies, including when the
author moves between inline editors. Show the action in a tooltip when
only the icons and arrows fit.

| Writing in | Main action | Result |
|---|---|---|
| A Chapter document | New chapter | Another chapter directly after this one |
| A Scene in a chapter | New scene | A new scene before any later scenes |
| A Section in a scene | New section | A new section in the same scene |
| A Prologue beside chapters | New chapter | A chapter after the prologue |
| A document with no clear pattern | New document | An unhinted peer |

`Ctrl+Enter` in manuscript prose invokes the main **New** action. Each
arrow opens its own choices. The context menu offers both submenus,
**Edit** offers **Split**, and `Ctrl+K N` opens both groups together.
Keep `Ctrl+Shift+Enter` for an inline
scene break. Preserve the binder and picker meanings of `Ctrl+Enter`.
Keep these actions reachable in Focus mode and through the palette.

**New** always leaves the existing prose intact. Take template defaults
without opening a picker. Let document titles wait and use the established
title suggestions where a heading or folder needs a name. Retain the
configurable creation commands for planning and the binder's **New
document…** and **New folder…**. Use **New division…** for the existing
choice of parts, acts, books, chapters and manuscripts.

## Implementation order

### 1. Make placement independent of storage

Share the inference rule between [the creation dialog](../../../crates/longhand/src/workspace/items/hint_prompt.rs)
and the drafting commands. Count the direct children of the destination,
using [resolved hints](../../spec/project.md#project-012) for files and
folders together. Consider Volume, Book, Part, Act, Chapter, Scene and
Section. A strict majority among those votes suggests the default.
Special items, Group and missing hints abstain. On a tie leave the choice
open. A writer's explicit selection survives destination changes.

For Draft, use the current structural hint first. A command for a higher
level places a peer after the corresponding ancestor's whole subtree.
Preserve the position of other items, including those hidden by filters.
Look through Group folders for the logical hierarchy and preserve the
actual parent when inserting a peer. Stay in the same manuscript and
respect exclusions. A Book hint alone never establishes a manuscript.

Check the relevant path for repeated or inverted levels. If a requested
act could refer to either of two nested acts, point out both items and
offer a way to inspect their hints. Leave clear local actions available.
Different acts may use different arrangements. An Act with Chapters
containing Scenes and one with Chapters containing Sections can coexist.
The shortcuts don't impose a schema on [Collate](../sections/collation.md).

Test the first document beside Chapter folders and the reverse. Include
three acts alongside a prologue, denouement and epilogue. Vary each
special item's placement independently between the root and its act.

### 2. Resolve and focus the right editor

Share one target between [the header](../../../crates/longhand/src/workspace/pane/prose.rs),
keyboard, palette and context menu. Distinguish the displayed document from
a live editor with a caret. The old [split command](../../../crates/longhand/src/workspace/split_merge.rs)
looked up the standalone document ID even when the context menu belonged
to an inline editor. Use the active document and its editor together.
Preserve creation in an empty folder.

Return to the new document in the same pane. When it belongs to the
current Draft, refresh the sequence and focus the new inline editor
without losing the preceding passage. When creating outside that scope,
make the destination visible and keep a route back. Preserve the other
pane's selection and unsaved work. Escape returns to the original caret.

Test with *Harbour*. While editing *Arrival* inside *Port Calder*, create
a scene and type immediately. Check that the scene precedes *The Lantern*
and the surrounding chapter is still open. Repeat with a standalone
chapter, multiple templates, a narrow pane, a hidden binder and a second
open book.

### 3. Separate a peer split from subdivision

| Action on a Scene document | Before and after the caret |
|---|---|
| Split into two scenes | Two sibling Scene documents |
| Split into sections | One Scene folder containing two Section documents |
| Reveal after page turn | The same two sections with the reveal opening on the second |

Generalize subdivision to any document. For a Chapter offer Scenes and
Sections. Allow a different child hint or no hint. At the end, creating
a child keeps the original prose whole and adds a blank second child.
Inside a Section, another Section belongs beside it. Avoid adding another
folder on every split. Disable **Split** unless the active editor has
an empty selection and prose on both sides. Offer **Reveal after page turn**
under **Split** for a cut and under **New** at the end.

Reuse [conversion](../../../crates/longhand-core/src/project/items.rs)
and [prose composition](../../../crates/longhand-core/src/project/split_merge.rs).
The parent keeps the binder ID, title, role, opening, contents visibility
and exclusion. The first child keeps the original document ID and path.
Keep file metadata and whole-document references with their established
owners. Preserve formatting, visible breaks, comments, issue passages and
footnotes under [EDIT-019](../../spec/editor.md#edit-019) through
[EDIT-021](../../spec/editor.md#edit-021). Moving words earns no credit.

### 4. Verify what the reader sees

Use a chapter with a Scene, a Scene folder holding two Sections, then
another Scene. The assembled chapter has three scenes. The first surviving
section starts the middle scene. Otherwise a continuation could attach to
the previous scene. Later sections flow together unless an explicit
visible break intervenes. Repeat with an empty, excluded or filtered first
section and with a temporary collation override.

Check the [assembly pass](../../../crates/longhand-core/src/manuscript.rs),
continuous Draft and Reading mode independently. Reading needs separate
source identities for selections and notes. Confirm a reveal keeps its
source and [opening](../../spec/interchange.md#io-029) through export.
The print reader turns a page before seeing the answer. EPUB requests
a page break. A reveal alone adds no scene ornament.

### 5. Help the author label an existing book

Offer **Assign collation hints…** for an unlabeled hierarchy. Show the
proposed hints beside their binder paths. Let the author adjust individual
items or leave them unresolved. Preserve existing explicit hints.
Use titles such as *Prologue* or *Act III* as suggestions in the review.
Resolve these before guessing children's roles. An act containing one
chapter document can otherwise look like a chapter containing one scene.
Never silently classify an unusual title during ordinary creation. Check mixed-depth
special items and incomplete branches before applying. Cancel changes
nothing and Apply records one binder change.

## Safety and verification

Resolve destinations by ID. Recheck the order, affected text and current
selection before acting on a preview. Use the [save and conflict rules](../../spec/invariants.md)
for both panes. Checkpoint before moving prose and write the destination
before shortening the original. On failure retain recoverable text,
identify what changed and prevent a stale editor from saving over it.
Include any required project format upgrade in the operation.

Test [binder undo](../../spec/workspace.md#ui-008) immediately and after
later edits. Check reopening from disk, saved order, comments and project
format. Keep the tests, numbered requirements and in-app manual together.
Run `cargo nextest run --profile agent`, `cargo xtask lint` and
`cargo lint-rs`. Inspect headless captures of the open menu and resulting
Draft in wide and narrow panes and exercise keyboard and pointer paths.
