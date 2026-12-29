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

## Running a numbered roadmap

From the repository root, with the roadmap and prerequisite code committed,
run this to begin with Web references and continue through all later phases.

```sh
cargo loop-exec run docs/design/improvements/notes-and-research --from-phase 2
```

Use `--from-phase N` with a Markdown file or a directory whose README.md
has consecutive headings of the form `## 2. Web references`. The controller
takes the list at launch. Each heading gets its own spec, an independent
Astra medium review before implementation, up to two spec revisions, task
execution, checks and code review. Each spec can have several implementation
phases. The next heading starts automatically in the same worktree. The
numbered heading is in `roadmap.number` and `phase` counts phases within
its spec. Earlier headings supply context. Explicit prerequisites such as
evidence from writers still apply.

Use `cargo loop-exec plan DESIGN` to inspect the first plan before continuing.
Run `cargo loop-exec status` from the original checkout for a JSON snapshot.
Use `cargo loop-exec pause` for a stop between actions, then
`cargo loop-exec resume`. Check `paused` for the reason and `action` for
what happens next. For a blocked review, read `findings` for the individual
questions. Resuming sends the findings and your guidance to the same review.
Only `complete` means all work passed review and checks.
If an agent needs a decision, pass it as one argument, for example
`cargo loop-exec resume "Keep title fetching disabled"`. The controller
includes that guidance in subsequent prompts for this run.

## Configuration and inspection

Install Codex CLI and sign in before launching. Use a trusted checkout.
The controller invokes Git and runs workspace checks locally with your
permissions. Review changes before integrating the branch. Check free disk
space for an additional build directory. Each run leaves its branch,
worktree and local diagnostics in place.

| Environment variable | Default |
|---|---|
| `LOOP_EXEC_ASTRA` | `gpt-6.3-astra` |
| `LOOP_EXEC_SOL` | `gpt-6.2-sol` |
| `LOOP_EXEC_LIMIT` | Unlimited total agent invocations. Raise the limit before resuming. |
| `LOOP_EXEC_IDLE_SECS` | 900 seconds without agent output. Set to 0 to disable. |
| `LOOP_EXEC_CODEX` | `codex` |
| `LOOP_EXEC_CARGO` | `cargo` |

The committed JSON in `loop-plans/` contains numbered requirements, acceptance
criteria and ordered phases. Tasks reference requirements by number. The
`directory` in status holds numbered prompts, schemas, logs and agent reports.
Each report contains `status` (complete or blocked), a `summary` and an array
of `findings` with `id` and `detail`. Inspect these files locally. They may
contain source and private diagnostic information.

Each write that grows the agent log resets the inactivity timer. On timeout,
the controller stops the agent (its process group on Unix), records the
stall in the log and retries with partial work under the usual retry limits.
A long silent tool call can trigger this timeout. Increase the interval for
such tasks. The controller’s own Cargo checks have no inactivity timeout.
