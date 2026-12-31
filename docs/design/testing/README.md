# Testing plan

**Implementation in progress.** Start with two ways a writer can lose
track of work. A scene moves and a reference still points to its old ID.
An external edit arrives while autosave is pending. Both can look fine in
the open pane. Check what is visible, what was written and what a fresh
reader finds.

The [behavioral specification](../../spec/README.md) defines expected
results. The [cross-feature invariants](../../spec/invariants.md) identify
where to look for disagreements. Keep the [existing conformance checks](../../spec/conformance.md)
as readable examples and keep [fuzzing](../../fuzzing.md) for byte inputs
and its existing semantic checks. Each chapter records the implemented
checks and the remaining work. The extended runs are opt-in.

## Implementation order

| Plan | First deliverable | Can start when |
|---|---|---|
| [Generated projects and properties](properties.md) | Generate a small novel, compare scope with an independent tree walk and follow references through a scene ID change. | Immediately |
| [Stateful editing and recovery](stateful.md) | Replay edits, external changes and autosave in either order against a one-scene model. | Immediately with the existing workspace fixture |
| [Write failures and interruption](failures.md) | Fail individual atomic write steps, then kill a child process at known checkpoints. | Immediately for core writes. Integrate retries once the workspace model runs. |
| [Compatibility fixtures](compatibility.md) | Preserve historical inputs and verify open, feature writes and conversion on copies. | Collect examples now, before more format changes. |
| [Desktop regression testing](desktop.md) | Compare stable screenshots, check focus and accessibility, then generate long mixed-input sessions. | Start capture and keyboard checks now. Reuse action replay for long sessions. |
| [Mutation testing](mutation.md) | Demonstrate which save, permission and review errors the suite detects. | Once the initial regressions run reliably |
| [Performance and endurance](performance.md) | Compare release builds on fixed novels, then measure resource growth in repeated sessions. | Record a baseline now. Add endurance once desktop replay is available. |

Keep the first changes small. Land one working comparison with each new
helper. Share a fixture description or replay format after a second consumer
needs it. Keep the independent expected result in the owning test. A shared
implementation of exclusion, conflict or permission logic could hide the
same bug in the app and its tests.

## Running the suites

- **Every change.** Keep named regressions, bounded generated cases,
  deterministic workspace routes, small I/O failures and compatibility
  checks in `cargo nextest run --profile agent`. Measure the added runtime
  against the same checkout before increasing case counts.
- **Extended runs.** Rotate recorded seeds, exercise longer histories,
  run the process interruption matrix and schedule focused mutation and
  fuzz runs. Compare pixels only in a matching environment. Keep expensive
  tests independently selectable. Document the exact invocations when
  each runner lands.
- **Release candidates.** Repeat recovery and upgrade checks on supported
  systems. Use packaged builds for native keyboard, screen reader and
  performance checks. Record missing prerequisites and untested platforms
  explicitly in the [release review](../roadmap.md#before-sharing-the-app).

## Turning failures into regressions

Use synthetic projects in isolated temporary directories. Save the revision,
fixture, explicit operations, first unexpected result and replay command.
A seed alone may stop reproducing an example when the generator changes.
Shrink while preserving the same failed check, then keep a named example
that runs without local artifacts. Follow the existing corpus procedure
for fuzz failures.

Before considering a new check effective, show it failing on a controlled
mistake and passing after removal. Review unexpected results against the
numbered requirement. When the contract leaves a decision open, record the
observation and resolve it before fixing that outcome in a test.
