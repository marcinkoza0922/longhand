# Property tests for connected novels

**In progress.** The core and MCP tests now use `proptest` with eight
disk cases or 64 pure cases per property. The [project cases](../../../crates/longhand-core/src/project/tests/properties.rs)
check scene ID changes, collisions, comments, Issues, events, related
items and linked counts. The [collation cases](../../../crates/longhand-core/src/collation/tests/properties.rs)
generate folder paths, exclusions and word counts, then move a subtree
out of the draft and back. The [calendar](../../../crates/longhand-core/src/story/calendar/tests/properties.rs),
[knowledge](../../../crates/longhand-core/src/story/knowledge/tests/properties.rs)
and [annotation](../../../crates/longhand-core/src/annotation/tests/properties.rs)
cases compare dates, winning changes and marked tokens with independent
expectations. The [review](../../../crates/longhand-core/src/review_tests/properties.rs)
and [MCP](../../../crates/longhand-mcp/src/tests/properties.rs) cases
exercise proposal order, provenance and private highlights.
The [dataset test](../../../crates/longhand-core/src/dataset/tests.rs)
checks rows against generated word counts in both sort orders and under
an equality filter. The [editor sequences](../../../crates/longhand/src/editor/tests/undo_sequences.rs)
exercise each intermediate document while undoing and redoing replacements
and formatting across Unicode text.

The scope and series tests share a document description and materializer.
The two-book property compares each book's collation with the full draft.
The flashback property moves a scene before a revelation and checks both
reader knowledge and dated character history after reopening. The named
replay test uses seed 817 to shrink an incorrect expectation about the
event's scene ID to empty surrounding text, then runs that case through
the same adapter with the correct expectation.

Start with a question that crosses several files. If a
writer changes a scene ID, can they still find the same passage from an
Issue, a comment and a story record after reopening? A generated example
should reach that operation with all three references intact.

Use `proptest` as a development dependency in stable Rust tests. Keep
[fuzzing](../../fuzzing.md) for broad exploration of byte inputs, parser
behavior and existing round trips. Property tests can spend nearly every
case on a valid project and compare results against independent expectations.

## Build a small novel by construction

Generate a plain Rust description, `NovelCase`, before touching disk. Start
in the core tests. Once MCP needs the same cases, share the description and
strategies through a test support crate with no GUI dependency. Keep the
adapters that exercise private operations beside their tests.

1. Generate an ordered tree with up to two books, three folder levels and
   eight documents in total. Include ordinary single novels without a book
   level. Give each leaf one scene. Vary exclusion at every level. Use
   distinct handles for sections and scenes even when their titles coincide.
2. Generate characters, locations and aliases. Choose POV and linked mentions
   from those entries. Build paragraphs from tokens, including repeated
   names, combining characters, emoji and punctuation. Mark token boundaries
   for formatting, comments, suggestions and Issue passages. Compute byte
   offsets from the finished text.
3. Choose dated and undated scenes, events depicted in zero or more scenes,
   thread memberships and fact changes for a character and `@reader`. Select
   references from existing handles. Include shared targets and changes at
   the same step. Vary provenance independently of who supplied the prose.
4. Materialize in a fresh temporary directory through project operations.
   Record the actual IDs returned for each handle, write dependent records
   last and reopen. Check the intended links and contents before exercising
   the operation. Treat an unexpected setup failure as a failing case.

Give each property a small required example and generate optional surroundings.
For a rename, reserve the referenced scene and its dependents. For an empty
draft, exclude the root folders. Avoid discarding random novels until one
fits. Test invalid input separately by changing one thing in a valid case,
such as occupying the requested destination ID.

## What to compare

Use differential tests where a small independent calculation is practical.
Use metamorphic tests where changing the input predicts which answers
must change or stay fixed. Check the result after each operation so two
mistakes cannot cancel out.

### Project files and scope

Walk the generated tree in sibling order, skipping excluded subtrees.
Compare the resulting scene IDs with reading order and default collation
membership. For simple space-separated words, compare totals with a token
count. Move an included subtree under an excluded folder and back to its
original position. Verify restored order, unchanged local flags and identical
prose files. Extend the [collation examples](../../../crates/longhand-core/src/collation/tests.rs)
under [PROJECT-013](../../spec/project.md#project-013).

For [Change ID](../../spec/project.md#project-008), substitute the new ID in
the expected references and compare after reopening. Check that annotations
and reviews moved, unrelated files stayed intact and a refused collision
left both scenes untouched. Separately seed YAML comments and unknown fields
to check [prose-only saves](../../spec/project.md#project-009) byte for byte
within the metadata.

### Derived results

After edits and moves, compare live counts and linked mentions with a
freshly opened, saved copy using an empty cache. Cross-check occurrences
against the links placed by the generator. Change a planning filter and
verify binder order stays fixed. For [dataset queries](../../spec/datasets.md#data-002),
independently enumerate scene rows and apply one equality filter. Compare
desktop and MCP results with that list. Sorting an untruncated result must
preserve every row, including duplicates.

### Story

Generate valid whole dates around month ends and leap years. Resolve the
start of each day to [common seconds](../../spec/story.md#story-001) and
convert back in the same calendar. Compare date fields. Check a synchronized
pair through both a direct epoch and an equivalent intermediate calendar.

Extend the [knowledge examples](../../../crates/longhand-core/src/story/knowledge/tests.rs).
Start with distinct dates on one calendar. Derive reading steps from the
tree and story steps by sorting dates. At each step scan every change for
the subject, picking the latest applicable step and then the last change
in file order. Compare state, winning index and unplaced count with
[the matrix](../../spec/story.md#story-009). Move a flashback before the
revelation. The reader can lose knowledge there while a character's dated
history stays fixed.

### Editor and review

Generate reversible text replacements and formatting changes. Undo through
the recorded groups to the initial prose and formatting, then redo to the
final result. Compare document content separately from shared style definitions.
For [entry review](../../spec/review.md#review-020), accept independent
field proposals in both orders on separate copies and compare the resulting
fields. Make the edits overlap and check the conflicting proposal stays pending.

Model one replacement on a vector of text tokens with marked endpoints.
Apply the [anchor rules](../../spec/editor.md#edit-014) to token positions,
then compare the editor's byte ranges, quotes and orphan status. Include
deletion across one edge and insertion immediately before a multibyte word.

Start with a unique suggested quote. Duplicate the quote and its complete
context elsewhere. Even a perfect match at the original offset must now
[block acceptance](../../spec/review.md#review-017). Check rejection preserves
prose. In the unique case check the exact replacement and refusal to apply
the closed suggestion again.

### Agent writes

Drive the [in-process server](../../../crates/longhand-mcp/src/tests.rs)
with the same substantive entry update against three copies differing only
in provenance. Expect a direct update for an agent record and a proposal
for human and confirmed records. Inspect reopened records and proposal
targets independently of the response. Compare all manuscript bytes and
check that private highlights stay out of [agent listings](../../spec/agents.md#agent-014).

## Shrinking, replay and delivery

Shrink optional branches, records and prose first. Remove dependent edges
with their targets and recompute offsets. Keep required handles stable.
Preserve the failure condition during shrinking, such as both identical
contexts. Print the property, seed, minimized description, operation and
expected and actual values. Save the minimized case as a named regression
beside the owning test and replay it through the same adapter with
`cargo nextest run --profile agent`. Keep the seed for reproducing the
original run at the same revision.

1. Land scope and rename first. Demonstrate a deliberately missed reference
   shrinks to a small connected case and reproduces from the saved example.
   Remove the injected fault.
2. Add story and editor comparisons. Require named examples for tied changes,
   unplaced changes and ambiguous quotes alongside generated cases.
3. Add MCP and review decisions. Exercise each provenance explicitly.
   Start with 64 pure cases and eight disk cases per property. Measure
   runtime and rejection counts before raising budgets. Verify replay from
   a clean checkout without local fuzz artifacts.
