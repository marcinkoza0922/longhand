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
round trips, text ranges and revision reversibility. The documentation lint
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

## Open decisions

These observations from the baseline need a decision or additional evidence
before they can define new guarantees. The linked chapters identify the
relevant implementation paths.

| Situation | Decision to resolve |
|---|---|
| [An open file disappears with unsaved edits](persistence.md#observations) | Should Longhand retain a recoverable buffer, offer Save as a copy or ask before closing? The current outcome can depend on whether refresh or save runs first. |
| [A pending Codex entry meets an idle commit](persistence.md#observations) | Should an earlier timer be able to save an entry outside explicit Save? |
| [A folder is excluded, then chosen as the collation root](interchange.md#observations) | Should explicitly choosing that folder include its descendants by default? |
| [Ignored files in archives](history.md#observations) | Should archive selection honor Git ignores, or should Large files explain their inclusion? |
| [An agent suggests a change to an unreviewed entry](review.md#observations) | Should acceptance support this combination or should submission refuse it? |
| [Travel tools and launch setup](agents.md#observations) | Should world-data deletions require review, and how should setup retain current manuscript guidance? |
| [Count discrepancies](progress.md#observations) and [one-sided thread links](story.md#observations) | Which projections should agree across scope and membership changes? |

Other differences from older guidance are recorded with [search](editor.md#observations),
[Codex actions](codex.md#observations), [query examples](datasets.md#observations),
[playback](research.md#observations) and [Markdown images](interchange.md#observations).
