# Mutation testing

**Implemented pilot.** Find decisions a test can exercise without noticing a wrong
answer. Use the [pilot configuration](../../../.cargo/mutation-pilot.toml)
with `cargo-mutants` and nextest.

```sh
cargo mutants --config .cargo/mutation-pilot.toml -p longhand-core --list
cargo mutants --config .cargo/mutation-pilot.toml -p longhand-core --caught --timeout 90
```

Check the list before running. It should identify seven changes across the
four decisions below. The tool copies the tree, runs the five named tests
unchanged and reruns them after each change. Inspect `target/mutants.out`
for diffs, logs and outcomes. Save those results elsewhere before repeating.

The first Linux pilot with cargo-mutants 27.1.0 took four minutes and
caught all seven changes. They inverted the save conflict guard, two
entry upsert comparisons, three field acceptance comparisons and the
binder's check for later edits. The [binder test](../../../crates/longhand-core/src/vcs/binder.rs)
checks that a conflict in the second file leaves both files untouched.
The [review test](../../../crates/longhand-core/src/review_tests.rs)
reopens the project to check that a conflicting summary also blocked a
new role. The result covers only those seven mutations.

Keep this an optional development tool outside the app dependency graph.

## 1. Calibrate the experiment

Use a clean disposable worktree at a recorded revision. Record toolchain,
tool version, selected files, test selection and elapsed time. First run
the unmodified selection under nextest. Stop on baseline failures or missing
prerequisites. Verify the runner invokes the expected tests by introducing
one deliberate local change that a named regression should catch. Discard
the change in the disposable copy.

Start with one decision from each row. Use targeted manual mutations in the
disposable copy when automated changes miss a domain-specific error.

| Decision | Change to simulate | Evidence the test should inspect |
|---|---|---|
| [Save before refresh](../../spec/persistence.md#save-007) | Accept mismatched disk text | Save fails and the external bytes survive. |
| [Agent upserts](../../spec/agents.md#agent-014) | Treat a protected entry as directly editable | Read the persisted entry and the proposed change through the agent path. |
| [Entry acceptance](../../spec/review.md#review-020) | Skip one conflicting field | The whole change stays pending and no other field leaks through. |
| [Binder undo](../../spec/project.md#project-014) | Ignore a subsequent edit | Undo refuses and preserves the later edit. |

## 2. Investigate survivors

Run one module at a time. Include downstream desktop and MCP tests where
they supply the assertion. Rerun survivors with the broader relevant suite
before calling them coverage gaps. Keep build failures, timeouts, skipped
prerequisites and flaky results separate from test failures.

For each survivor, record the changed behavior, applicable requirement,
smallest triggering example and disposition. Add a focused regression or
strengthen a generated property for a real gap. Demonstrate that the
unchanged code passes and the same mutation now fails for the intended
reason. Document equivalent changes with evidence. Bring ambiguous behavior
back to the spec for a decision. Avoid assertions about private branching
that could change under a valid refactor.

## 3. Decide where to repeat it

Finish the pilot when each selected decision has a reproducible result and
every consequential survivor has a regression or a tracked finding. Report
runtime and useful findings by module. Use those results to choose a bounded
rotation for extended runs and rerun affected modules after substantial
changes. Expand next to format upgrades and recovery. Keep the ordinary
regressions in nextest even if the mutation experiment is too costly to
repeat regularly. A global percentage would obscure a single missed
overwrite check.
