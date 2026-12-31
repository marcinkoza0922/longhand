# Stateful tests for editing and recovery

A writer edits a scene, another program removes it, and autosave runs before
the folder refresh. The writer cancels recovery, types another line and tries
again. Which text reaches the copy? A test that stops at the first prompt
cannot answer that. This plan builds on the
[external edit tests](../../../crates/longhand/src/workspace/tests/external.rs)
by generating sequences and checking the result after each action.

## Status

The [scene model](../../../crates/longhand/src/workspace/tests/stateful.rs)
drives 24 histories in eight tests. Eleven named cases cover the quiet period, clean
deletion, failed navigation, both conflict decisions and recovery with or
without a prior folder. Nine short histories exhaust two actions followed
by the deadline. Three seeds generate 24 actions each. The default replay
reads an embedded JSON trace that discards edits after autosave detects a
deleted scene. The
[reducer](../../../crates/longhand/src/workspace/tests/stateful/reduce.rs)
checks a simulated stale copy and reduces saved traces by replaying valid
actions against fresh projects.

Run `cargo nextest run -p longhand --profile agent stateful::`. Save the
JSON after `replay` in a failure report to a file. Set
`LONGHAND_SCENE_TRACE` to that path and run the same command with
`stateful::replay` as the filter. Set `LONGHAND_REDUCE_TRACE=1` to try
shorter histories with the same first failed assertion. The generated
histories currently omit combined Draft edits. A
[two-pane trace](../../../crates/longhand/src/workspace/tests/stateful/two_panes.rs)
checks export and snapshot refusal with each pane leading. It cancels
leaving, recovers the scene, then checks that the Codex edit still blocks
leaving until saved.
The [binder test](../../../crates/longhand/src/workspace/tests/quality.rs)
now retries undo after clearing a reused path. Its generated histories and
the other extensions in section 3 remain open.

## 1. Build a small independent model

Start in the Rust workspace tests with one scene, one pane and short, distinct
paragraphs. Give each edit a recognizable value. Keep four separate facts in a
plain test struct.

- What the writer sees in the editor, including changes since the last prompt.
- Which text the project last loaded or successfully wrote.
- Which text exists on disk, including the possibility of a missing file.
- What the pane knows about outstanding work, its save deadline, any blocked
  navigation and the choices currently offered.

Write a table of transitions from the [save rules](../../spec/persistence.md).
Keep it independent of production save, merge and recovery functions. For
example, external deletion changes only the disk until detection. A refresh
with a clean editor closes the document. With pending prose it preserves the
buffer and cancels the deadline. Cancel keeps the buffer. A successful copy
captures the latest buffer under a fresh name and leaves the original absent
([SAVE-019](../../spec/persistence.md#save-019)). Record a question when a
sequence has no specified outcome. Check the known invariants without
recording today's incidental behavior as the expected result.

Drive a real workspace over a temporary project with the existing
`open_with_root` helper. Use explicit `refresh_from_disk` actions, advance the
GPUI test clock and drain ready work with `run_until_parked`. Leave watcher
delivery to its own tests. Compare pane state, visible text, available
decisions, project contents and actual files separately. Check preserved files
byte for byte. Read edited scenes as prose and metadata so harmless changes in
HTML formatting do not hide the important differences.

## 2. Generate and replay histories

Start with named traces, then exhaust short sequences over a reduced set of
actions. Sample longer sequences with fixed seeds. Choose actions from the
model, including attempts that should be refused. If an expected control is
missing, fail at that step. Do not silently skip the action.

| Sequence to vary | Observation |
|---|---|
| Type, wait 799 ms, type again, cross the first deadline | Only the second quiet period can trigger the save. |
| Edit externally, save before or after refresh | A competing version survives ordinary save. Exercise both explicit resolutions. |
| Delete while dirty, detect by refresh or autosave, cancel, edit, copy | Check the latest text, reported location and absence of the original. Repeat with an existing recovery folder. |
| Fail a write, request navigation, cancel, retry unchanged text | Navigation stays blocked until resolved and retry reaches disk. Use the [fault controls](failures.md). |

Record the fixture version, seed, explicit actions with arguments and clock
advances, first failing requirement and expected and actual observations.
Provide a Rust test entry point that reads a saved trace into a fresh fixture.
Reduce failures by deleting action ranges, then simplifying text and timing.
Keep only valid histories reproducing the same failed observation. Commit the
smallest readable example as a named regression alongside the generated suite.

The first milestone covers each row in both detection orders where applicable,
replays without real sleeps and catches a deliberate test mutation that copies
the pre-cancellation text. Report transitions exercised and missing branches
alongside case counts.

## 3. Expand one interaction at a time

Add a second pane with a pending Codex entry. Try leaving, exporting and
creating a snapshot while the other pane needs recovery. Check both panes
after each decision under [SAVE-017](../../spec/persistence.md#save-017).
Next add combined Draft edits, inspector fields and annotations. Compare each
recovered scene and sidecar, then inspect a project archive for those files.

Reuse the trace and reduction machinery with separate models.

- **Binder** tracks identities, paths and the last undoable change. Reuse a
  deleted path, attempt undo, clear the obstruction and retry under
  [UI-008](../../spec/workspace.md#ui-008).
- **Review** tracks the quote, replacement and decision. Change context,
  reject, reopen the project and try applying a closed suggestion under
  [REVIEW-018](../../spec/review.md#review-018).
- **Agents** vary provenance between upserts through the MCP test harness.
  Compare stored records and queued suggestions against
  [AGENT-014](../../spec/agents.md#agent-014), checking manuscript bytes
  throughout.

Require a named refusal and a successful path for each extension before
combining it with another model.
