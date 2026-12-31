# Performance regressions and endurance

**Implemented for core and headless measurements.** The [core benchmark](../../../crates/longhand-core/examples/perf.rs)
and [headless desktop benchmark](../../../crates/longhand/src/perf_bench.rs)
emit a JSON record prefixed with `LONGHAND_PERF` for each completed workload.
Save stdout from each revision in separate files. Keep the same operating
system, CPU, toolchain, flags and input. Set `LONGHAND_PERF_RUNNER` to describe
the machine, memory, fonts and display settings, and `LONGHAND_PERF_FIXTURE`
to identify the saved fixture. Use the same values on both runs.

```sh
cargo run --release -p longhand-core --example perf -- --workload long > target/baseline.log
# Repeat on the candidate revision, writing target/candidate.log.
cargo xtask perf-compare target/baseline.log target/candidate.log
```

Choose `standard`, `short`, `long`, `series`, `codex`, `marks` or `timeline`.
The fixture destination must be new. For the desktop run below, set
`LONGHAND_PERF_ROUNDS=10` to open ten fresh copies per project in one process.
The [comparison](../../../crates/xtask/src/perf.rs) reports sample counts,
median changes, p95, initial and final post-close RSS and process peak where
available. It warns when sample counts differ for a metric.
Save one complete run per file. The harness declares the fixture and round
counts in `LONGHAND_PERF_BEGIN` and prints `LONGHAND_PERF_END` after all
rounds finish. The comparator checks these counts and requires consistent
revision, dirty state and environment across fixtures in each run. Each
fixture needs matching metadata and metric names across revisions.
Each record must include an environment object, revision and dirty state.
When Git is unavailable, explicit nulls for revision or dirty state appear
as unknown in the comparison. Inspect any dirty revision before relying on
a comparison. The comparator flags gaps in RSS and peak samples separately.
Memory in a core run includes the live project.
The initial Linux smoke check exercised all seven core workloads and two
headless rounds in debug builds. Repeated runs of the same revision showed
that individual timing samples vary considerably. Use release measurements
for performance decisions.

The remaining [release measurements](../roadmap.md#before-sharing-the-app)
include native display latency, PDF workers, packaged builds, noise calibration
and automated checks for resource growth.

## 1. Record a repeatable baseline

Run the existing commands on a quiet machine with a fresh directory for the
generated fixture. Use the same saved input for both desktop revisions.

```sh
fixture=$(mktemp -d)
cargo run --release -p longhand-core --example perf -- --write-fixture "$fixture/novel"
LONGHAND_PERF_PROJECT="$fixture/novel" cargo nextest run --release -p longhand --run-ignored only --no-capture perf_bench
```

Add structured results to the Rust harnesses alongside human-readable
output. Record revision, toolchain, build flags, platform, CPU, memory,
display settings, fonts, fixture revision and actual object counts. Include
raw samples, units, failures and warm-up policy. Keep setup, fixture copying
and the measured operation separate. Give each trial an isolated writable
copy and check the result, such as the expected number of search hits or
the presence of the final edit after reopening.

Start with *Harbour* and the existing 121-scene fixture. Add deterministic
workloads one dimension at a time. Share builders with the
[generated projects](properties.md) where useful, freezing the input for
comparisons. The following sizes are starting points for measurement.

| Workload | Question |
|---|---|
| 80,000 and 500,000 words | How do open, search, scroll and export times scale? |
| Five books sharing one Codex | Does switching books repeatedly rebuild unrelated data? |
| 10,000 Codex entries | How long do indexing and lookup take while typing? |
| Thousands of marks on one document | How much does editing or scrolling a dense page cost? |
| Thousands of dated events | How long until the timeline and knowledge views are usable? |
| Repeated research PDF page turns | Do worker memory and page latency settle? |

## 2. Distinguish a slowdown from noise

Measure fresh process startup separately from warm project reopening.
Record cache conditions. Measure input to the first drawn frame containing
the edit, both idle and during indexing and autosave. Label headless draw
times separately from visible latency in the packaged application. Capture
median and p95 over repeated interactions, plus peak and settled memory.
Mark unavailable counters explicitly. The current Linux memory reader can
return zero when it cannot read `/proc/self/status`.

Run the same revision against itself before comparing changes. Alternate
baseline and candidate runs on the same machine. Estimate ordinary variation
for each metric and agree on a meaningful absolute and relative slowdown
before enabling alerts. Keep noisy measurements informational. Rerun a
suspect result, profile the affected operation and preserve the comparison
with the fix. Never silently replace a baseline on a slower run.

## 3. Exercise a long session

Replay a fixed [desktop sequence](desktop.md) in repeated batches. Open a
project, edit, switch views, search, visit research, save and close. Sample
live windows, tasks, worker processes, file descriptors and memory after
the same idle interval each time. Separate one-time cache growth from a
sustained rise. Check for surviving workers after shutdown and reopen the
last saved project to verify its contents.

The first milestone is a report that compares two revisions and distinguishes
a deliberately delayed operation from normal variance. Add a temporary
retained resource to verify the endurance report can identify growth.
Remove both controls before landing. Run long comparisons outside ordinary
nextest and attach results for the packaged platform to release checks.
