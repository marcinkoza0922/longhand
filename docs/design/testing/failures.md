# Write failures and interrupted processes

A failed rename returns control to Longhand. Killing the process before that
rename skips its cleanup entirely. Test these cases separately with real
files in disposable projects. The first suite checks errors, cleanup and
retry in the running app. The second checks what a fresh process can recover
from the files left behind.

## Status

The [scoped probes](../../../crates/longhand-core/src/test_support.rs)
run in core tests and through the desktop dev dependency's `test-support`
feature. The [atomic matrix](../../../crates/longhand-core/src/fsutil/tests.rs)
includes an existing and absent destination. The
[workspace matrix](../../../crates/longhand/src/workspace/tests/stateful/failures.rs)
checks independent file failures and recovery retries. The
[merge tests](../../../crates/longhand-core/src/vcs/merge/tests/interruption.rs)
use a local bare repository and a fresh child for offline reopening.
The parent tests launch the ignored writers by exact name in disposable
directories, set `LONGHAND_TEST_WRITER=1` and send the requested step over
stdin. Without the launch marker, an ignored writer returns before reading
stdin or touching files. Each surviving writer
reports completion after the write or reopen succeeds. The parent checks
that signal and the exit status.

Run `cargo nextest run -p longhand-core --profile agent fsutil::tests interruption --success-output immediate`
to display checkpoints, child status and disk observations. The merge cases
require Git. Run `cargo nextest run -p longhand --profile agent stateful::`
for desktop failures. Cross-platform results still need separate runs on
each supported OS. The child tests print their observations to the test log.

## 1. Inject one I/O failure at a time

Start at the [atomic file helpers](../../../crates/longhand-core/src/fsutil.rs).
Add small Rust test hooks around actual operations. Compile them only into test
builds, with an explicit test support feature for workspace tests that depend on
`longhand-core`. Keep normal builds free of runtime fault switches.

Register a plan for one temporary project, relative target, operation and
occurrence. Scope it to the fixture so parallel tests and background writes in
other projects cannot consume it. Record each matching call and its result.
Require the selected fault to fire exactly once and remove the plan on scope
exit. Run the same fixture first without failure to confirm the operation is
reachable and inspect its ordering.

Exercise [SAVE-006](../../spec/persistence.md#save-006) at each boundary.

| Boundary | Experiment and check |
|---|---|
| Create temporary file | Precreate the planned temporary name with sentinel bytes. Exclusive creation must fail and leave the sentinel alone. |
| Write and sync | Write a real prefix before returning a simulated space error. Separately fail sync after a complete write. The destination retains its previous bytes or remains absent. |
| Checked replacement | Between sync and validation, replace the destination externally or create a file where absence was expected. Require a conflict and preserve the other version. Separately fail the comparison read and check the I/O error. |
| Rename and cleanup | Fail rename and observe removal of the owned temporary file. Also fail cleanup in a paired case and verify that the original error reaches the caller. |

This checks the timing of the comparison. A competing write after comparison
and before rename falls outside the guarantee established by this test.

## 2. Follow errors through the workspace

Extend [the failed scene write test](../../../crates/longhand-core/src/project/tests/scenes.rs)
through the workspace save path. After failure, inspect the old model prose,
the edited buffer and the pane's reason for failure. Retry the same text with
the fault removed and verify a fresh write. Distinguish this from a competing
edit that requires explicit resolution.

Fail annotations, issue passages and pending metadata in turn after successful
prose replacement. Record which files changed and verify the order in
[SAVE-004](../../spec/persistence.md#save-004). Check pending metadata through
retry. Each file can succeed independently.

The [recovery copy writer](../../../crates/longhand/src/workspace/save/recovery.rs)
uses its own directory creation, exclusive file creation, writes and syncs.
Instrument those calls separately. Fail the second file in a multi-file copy,
check that leaving remains blocked and the editor still contains the edits,
then retry and inspect the complete new folder. Feed these failures into the
[stateful tests](stateful.md).

## 3. Kill a writer at a known boundary

Have a Rust parent test own the temporary directory and launch a dedicated
child test with an explicit fixture and checkpoint. The child runs the real
operation, signals the checkpoint through a flushed pipe and blocks awaiting
permission to continue. The parent kills and reaps it while blocked. Treat
a timeout, unexpected exit or missed checkpoint as a harness failure. Always
reap on error. First run each checkpoint with permission to continue as a
control.

Inspect the directory before opening it. For an isolated replacement, kill
after temporary file sync and again in a separate run just after rename.
Expect the old and new destination respectively. Record orphan temporary
files separately. This experiment covers process death on the running OS.
It cannot establish power-loss durability or recovery of unsaved editor text
([SAVE-018](../../spec/persistence.md#save-018)).

Next exercise [merge installation](../../../crates/longhand-core/src/vcs/merge/install.rs)
using a local fixture. Kill after a partial replacement and after branch
advancement before index completion. Reopen offline in a fresh child. Check
rollback on the old revision and index completion on the new one, then check
journal removal and reopen again for stability. Repeat with an intervening
edit or unexpected revision and verify preservation or refusal as specified
by [HISTORY-027](../../spec/history.md#history-027).

Keep the small error matrix in routine tests. Run the full child matrix
separately on each supported OS, reporting skipped cases explicitly. Save the
fixture recipe, checkpoint, occurrence, child status, operation log and file
differences with the exact replay invocation. Count a case as covered only
when the checkpoint was reached and the expected disk and recovery checks ran.
