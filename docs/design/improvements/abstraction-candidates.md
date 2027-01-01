# Shared rules from the terminology cleanup

## Implementation plan

Each step brings one rule into a single implementation. Check the rule
through its callers and review each change before moving on. The one
intentional behavior change is the [save retry fix](#preserving-merged-comments-on-retry).

1. Extract a private binder normalization function taking a mutable
   structure, the current levels and borrowed document data. Use it in all
   three read paths without introducing another copy of the binder.
2. Give the workspace one operation for writing an editor's prose and
   feedback. Select checked save or explicit overwrite at the call site.
   Share annotation merge handling while leaving pane state and per-child
   completion with their owners.
3. Encapsulate removed byte offsets in the draft output module. Give
   paragraphs and visible text distinct range operations and expose the
   internal boundaries needed to split visible runs.
4. Share the automatic suggestion decision between entries and story records.
   Preserve the order of comparisons and validate candidates with each
   record's parser. Keep explicit review requests independent.

## Normalize a legacy binder consistently

[Opening a project](../../../crates/longhand-core/src/project.rs),
[refreshing its structure](../../../crates/longhand-core/src/project/refresh/manuscript.rs)
and [checking the order before a move](../../../crates/longhand-core/src/project/sections.rs)
all normalize legacy placements. Only when that changes the structure do
they copy titles from loaded prose files onto single-file document items.
If one path skips that step, a move can report a conflict on an unchanged
project.

`normalize_structure` repairs titles in place, looking up each document by
file ID. Each caller still owns its reads, validation and error reporting.
The [binder tests](../../../crates/longhand-core/src/project/sections/tests.rs)
compare a fresh open with a refresh and then commit a move. They cover
different file and section IDs, a missing file and a modern binder that
already has a title. See [PROJECT-012](../../spec/project.md#project-012).

## Save feedback against the right prose

[Single-document saves and Keep mine](../../../crates/longhand/src/workspace/save.rs)
and [combined Draft saves](../../../crates/longhand/src/workspace/reading.rs)
use `write_document_editor` to write prose, then annotations, then issue
passages. The ranges in the last two writes refer to the text in the first.
Only Keep mine requests an overwrite, and that applies only to the prose.

Ordinary saves count words and check whether the binder label changed
after each successful write. Draft marks each child saved independently
and refreshes the workspace once after the batch succeeds.
See [SAVE-004](../../spec/persistence.md#save-004)
and [SAVE-005](../../spec/persistence.md#save-005).

### Preserving merged comments on retry

Previously the project remembered the merged annotations as soon as
that write succeeded, but the editor could still hold the older copy.
If an issue write failed, retrying from that editor could erase a comment
that arrived during the first save. Keep mine could lose it on the next edit.

All three paths now bring merged annotations back into the editor before
returning any issue write error. The
[workspace tests](../../../crates/longhand/src/workspace/tests/stateful/failures.rs)
add a comment through another project instance, then check the editor and
reopen the project after retrying or saving the next edit. See
[SAVE-015](../../spec/persistence.md#save-015).

## Map offsets across removed highlights

[Export preparation](../../../crates/longhand-core/src/draft/output.rs)
records how many bytes it removes at each position.
[Sample paragraphs](../../../crates/longhand-core/src/manuscript/sample.rs)
and [visible text selections](../../../crates/longhand-core/src/manuscript/visible.rs)
interpret the same offsets with opposite rules at exact boundaries.
For a highlighted word occupying a whole paragraph, the paragraph's source
range includes the private markup. Selecting the word should yield just
the word.

`RemovedBytes` uses binary searches to find the original positions before
and after all the removals at a boundary. `paragraph_range` takes the outer
positions and `visible_range` takes the inner ones. A text run can cross
several removed delimiters, so visible selections split that run at the
interior boundaries. Decoded entities stay whole. Callers needing only
text skip the map.

The [sample tests](../../../crates/longhand-core/src/manuscript/sample/tests.rs)
and [selection tests](../../../crates/longhand-core/src/manuscript/visible.rs)
cover adjacent highlights, multibyte characters, footnotes and a sample
that stops partway through a document. See [IO-017](../../spec/interchange.md#io-017).

## Decide how an agent's pending suggestion changes

For [Codex entries](../../../crates/longhand-core/src/agent/entities.rs)
and [story records](../../../crates/longhand-core/src/agent/story.rs),
[`PendingSuggestions`](../../../crates/longhand-core/src/agent.rs) keeps
automatic suggestions by the same author for the same target. The first
one that matches the saved file and parses successfully supplies the
starting content. A replacement reuses the oldest automatic suggestion's
ID, even when a later suggestion supplied the content.

Each caller parses, validates and writes its own format. The shared
decision compares the result with the saved content first. Reverting an
edit that supplied the starting content withdraws the pending suggestions.
Source hashes can then update in place. If a substantive change is still
pending, new hashes stay with that change until acceptance.

The [entry tests](../../../crates/longhand-core/src/agent/tests/entities.rs)
and [story tests](../../../crates/longhand-core/src/agent/story/tests/suggestions.rs)
cover changed files, other authors, duplicate suggestions, independent
review requests and source updates. See
[AGENT-017](../../spec/agents.md#agent-017) and
[AGENT-018](../../spec/agents.md#agent-018).
