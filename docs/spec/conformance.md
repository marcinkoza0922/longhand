# Checking the specification

Use a temporary project or a fresh copy of *Harbour*. Each chapter points to
representative Rust tests. These include desktop tests that drive real
commands, an in-memory clock and a temporary project, alongside core and
MCP tests that check persisted files or protocol responses.

## Repeatable checks

Run these from the repository root. The first command selects a small set
of cases across crates. Ensure `git` is on the path. The interruption
test returns early when Git is unavailable. Run the full suite and both
lints before completing a change.

```sh
cargo nextest run --profile agent -E 'test(draft_keeps_the_current_document) | test(an_entity_edited_outside_with_unsaved_edits_is_a_conflict) | test(human_and_confirmed_entities_get_proposals) | test(independent_fields_merge_and_overlapping_changes_stay_pending) | test(reopening_recovers_interruption_but_never_overwrites_subsequent_edits)'
cargo nextest run --profile agent
cargo xtask lint
cargo lint-rs
```

| Requirement | Starting point and action | Observable result |
|---|---|---|
| [PLAN-001](planning.md#plan-001) | Open one document and choose Draft in its header. | The same document remains open. |
| [SAVE-012](persistence.md#save-012) | Edit a Codex entry, replace its file externally, refresh, type more and advance the clock past autosave. | The pane stays in Conflict, the disk keeps the external text and the editor keeps both local edits. |
| [AGENT-014](agents.md#agent-014) | Upsert a changed value on a human entry, then on a confirmed entry. | Both changes become suggestions. The saved entries keep the original values. |
| [REVIEW-020](review.md#review-020) | Propose two different summaries and a new role for one entry. Accept the role and first summary, then try to accept the second summary. | The role and first summary survive. The second summary stays pending. |
| [HISTORY-027](history.md#history-027) | Interrupt an update, reopen and repeat with an intervening edit. | Recovery follows the journal and refuses to overwrite intervening work. |

The [fuzz targets](../fuzzing.md) exercise additional properties such as
round trips, text ranges and the preservation of a suggestion's original
wording through edits. The documentation lint
checks that a link reaches a file or heading. It cannot establish that an
implementation satisfies a requirement.

## Reproduce the visual baseline

Use an empty regular TOML file for isolated preferences. Each invocation
without a project creates its own sample and prints the output paths.

```sh
config=$(mktemp)
cargo xtask shot welcome scene:untitled-scene manuscript:corkboard manuscript:outline view:issues --size 1280x800 --config "$config"
cargo xtask shot manuscript:threads view:timeline view:knowledge --size 1120x730 --config "$config"
```

Check the destination, selected item, available commands and grouping.
Screenshot dimensions, sample counts, exact spacing and colors are evidence
for the particular run. They can vary with themes, font settings and data.

- On *Arrival*, check that Draft identifies the single document. At the
  root, ordinary Corkboard and Outline begin with the two part folders.
  Outline starts in the synopsis layout. The table is available separately.
- In Threads, check the scene axis and the two lanes. In Timeline, compare
  *The Summer House* in story and reading order. In Knowledge Matrix,
  follow a character and the reader across the reveal.
- Compare the binder's **feedback** count with the open Issues groups.
  Automatic checks can increase the total on the page without increasing
  the feedback badge.

For sequences that involve changing panes, moving files or accepting edits,
use the [usability walkthroughs](../usability.md) or the linked workspace
tests. A screenshot alone cannot establish a save or an undo.

## Agreed regression checks

The checks below cover the decisions from the original baseline. For
recovery, try both orderings of refresh and autosave. For idle commits,
edit a scene first to start the timer, then edit a Codex entry.

| Situation | Expected result |
|---|---|
| [Move an edited file outside Longhand](persistence.md#save-019) | Saving pauses. Cancel keeps the editor open. Save a copy writes to a fresh Recovered folder in the project. Discard drops the edits. No choice recreates the old path. [Window tests](../../crates/longhand/src/workspace/tests/external.rs) also exercise a failed copy. |
| [Leave a Codex edit pending at the idle deadline](history.md#history-003) | The entire idle commit waits for Save or Discard in [either pane](../../crates/longhand/src/workspace/tests/codex.rs). |
| [Collate an excluded folder](interchange.md#io-009) | Its contents [start unchecked](../../crates/longhand-core/src/collation/tests.rs). Check Include to use an item for this collation. |
| [Choose Leave out for local research](history.md#history-008) | The file stays out of Git. An archive includes the ordinary file [with or without History](../../crates/longhand-core/src/export/archive/tests/packing.rs). |
| [Accept an explicit suggestion on an unreviewed entry](review.md#review-020) | Applying the edit makes the entry human. The next substantive agent change [requires review](../../crates/longhand-core/src/agent/tests/entities.rs). |
| [Ask an agent to delete a route, unit, mode or frame](review.md#review-021) | A [suggestion appears](../../crates/longhand/src/workspace/tests/review/travel.rs). Change the saved definition before accepting and verify the [suggestion stays pending](../../crates/longhand-mcp/src/tests/world.rs). |
| [Run agent setup after changing manuscript settings](agents.md#agent-005) | [Preview](../../crates/longhand-core/src/generated/setup/tests.rs) lists affected files. Setup preserves writer text and regenerates current instructions, stage and book links. |
| [Exclude 400 words in a 1,400-word chapter](progress.md#progress-002) | The chapter contributes 1,000 words to book, project and [Progress totals](../../crates/longhand/src/progress/tests.rs). The excluded scene still shows 400 words. |
| [Link a thread and an event from just one record](story.md#story-007) | Neither direction alone supplies [event-derived membership](../../crates/longhand-core/src/story/timeline/tests.rs). Complete the other link and check planning, filters and Story views. |

Other differences from older guidance are recorded with [search](editor.md#observations),
[Codex actions](codex.md#observations), [query examples](datasets.md#observations),
[playback](research.md#observations) and [Markdown images](interchange.md#observations).
