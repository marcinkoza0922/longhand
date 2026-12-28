# Loop execution for Longhand

## Implementation specification

Build a local Rust workspace binary, invoked from the repository root with
`cargo loop-exec`. The operator supplies a tracked design file or directory at
HEAD. Each run uses a new branch and linked worktree from that commit. Keep the
original checkout untouched. Never push, merge, discard edits or grant agents
unrestricted access. Use trusted projects only.

- `run DESIGN` plans and executes. `plan DESIGN` stops after initial planning.
- `status` shows progress, current work, branch, worktree and diagnostic paths.
- `pause` requests a stop between actions. `resume` reconciles local state
  with Git and continues. Allow one active run per checkout.
- Keep the spec and plan in Git. Keep execution state, reports and logs local
  outside the worktree. Save state atomically before launching an agent and
  after each transition. Lock writers and detect unexpected branch or HEAD
  changes. Preserve interrupted work.

## Scheduling and handoffs

Launch fresh, sequential `codex exec` processes with explicit model, effort,
working directory and structured final output. Use workspace-write for edits
and read-only for reviews. Have the controller make local commits for agents
after validating their output, so agents need no Git metadata write access.
Record a stable task identifier on every commit. Never rely on exit status
alone. Document the report format and how to inspect failed attempts.

1. GPT 6.3 Astra high reads the design and repository guidance. Write a spec
   with numbered requirements, acceptance criteria and ordered phases. Reuse
   sufficient source material by reference. For small changes include tasks
   immediately. Save and commit the plan.
2. For the first incomplete phase without tasks, GPT 6.3 Astra medium plans
   coherent, independently testable tasks against the current code. Commit
   before implementation. Include relevant requirements, tests and manual
   updates in each task. Avoid splitting a single change into mechanical steps.
3. GPT 6.2 Sol medium implements one task per invocation. Include the task,
   relevant design and plan paths and previous failure evidence. Ask for
   focused tests. Require actual changes and a valid completion report.
   Commit and advance only after validation.
4. Run `cargo nextest run --profile agent`, `cargo xtask lint` and
   `cargo lint-rs` at phase boundaries and before completion. Feed failures
   back for repair. Keep full logs, with bounded excerpts for agents.
5. GPT 6.3 Astra medium independently compares the cumulative diff with the
   original design and spec. Check coverage, regressions, tests, documentation
   and maintainability. Return actionable findings with stable identifiers.
6. Sol medium fixes related findings together. Astra medium reviews the
   findings and correction diff for resolution and regressions. Repeat for
   at most two correction rounds, then pause with unresolved findings.

## Recovery and acceptance

Allow one Sol retry with diagnostics, then escalate difficult work to Astra
high. Bound planning and review retries too. Pause for missing decisions,
exhaustion or unsafe Git state. Preserve partial edits for the next attempt.
Recover a commit made just before an interruption without repeating the task.
Provide configurable model names and a run invocation limit. Log each attempt.

Test in disposable repositories with a fake agent and verification commands.
Cover small and deferred plans, commits, verification failure, malformed or
premature exits, retry, escalation, pause and resume, review and corrections.
No live model calls or remote writes are needed for the tests.
