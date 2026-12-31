# Project compatibility fixtures

**In progress.** The [first corpus](../../../crates/longhand-core/tests/fixtures/compatibility/expectations.md)
contains reconstructed formats 4 through 16. The [compatibility tests](../../../crates/longhand-core/src/project/tests/compatibility.rs)
copy the projects, check loaded content and input bytes, exercise version
boundaries and compare the results of prose and exclusion edits. The
[staging regression](../../../crates/xtask/src/review_tests.rs) aborts
after a partial rename and after validation, checks every source file
including Git data and retries the conversion. It simulates returned
errors. Abrupt process termination during conversion and fixtures from
public releases remain open.

Keep small, frozen examples of files a writer might bring to
a new version of Longhand. A project created by today's writer and reopened
by today's reader can pass even when both have forgotten an older convention.

## 1. Establish the corpus

Start beside the [project tests](../../../crates/longhand-core/src/project/tests/on_disk.rs).
Check in synthetic project directories with a separate expectations file
outside each project. Record the producing revision, format, provenance
and any hand edits. Distinguish reconstructed examples from files actually
saved by a released build. Preserve examples from every public release as
those builds become available. Keep private novels and machine settings out.

Have a Rust helper copy each tree into a fresh temporary directory and
inventory relative paths and bytes before opening. Keep the original
immutable. Compare a hand-reviewed list of expected IDs, order, prose,
links, marks and file contents with the loaded project. Record allowed
changes per operation, including [generated files](../../spec/project.md#project-005).
Check bytes for untouched writer files and semantic values for deliberately
rewritten records. Keep expected values independent of the current serializer.

## 2. Exercise boundaries

Build the first group around
[PROJECT-020 through PROJECT-022](../../spec/project.md#project-020).

| Fixture | Checks |
|---|---|
| Formats 4 and 5 | Open a single book and a series. Reverse the manuscript role conditions in separate rejection cases. |
| New project and format 13 | Check the creation default, then open a saved project with a suggestion and its original text. |
| Format 16 | Follow related items after moving the project directory. A lower-version feature write keeps 16. |
| Formats 3 and 17 | Refuse unsupported manifests. Review the upper boundary whenever the format range changes. |
| Legacy and mixed review folders | Check distinct failures before recovery or agent file generation. |

Expand to every intervening format with representative data from the
[feature table](../../spec/project.md#project-021). Merely changing the
manifest integer misses the historical layouts. Include a hand-edited scene
with unknown fields where preservation is supported, a missing attachment
and a malformed record with its specified diagnostic.

For accepted projects, open, refresh, close and reopen without editing.
Check the format stays put. On fresh copies, perform one older supported
edit and one feature write requiring a higher format where applicable.
Check the exact resulting version and reopen twice to catch repeated
conversion, duplicated feedback or identity churn.

## 3. Check conversion and packaging

Extend the [review conversion tests](../../../crates/xtask/src/review_tests.rs)
with a real temporary Git history built from frozen revisions. Run
`cargo xtask upgrade-review` against a disposable source. Compare its
files and refs before and after, validate the separate result and check
the prescribed exclusions. Use the [failure plan](failures.md) to interrupt
staging and validation. A failed run must leave the source usable and must
never present an incomplete destination as a successful conversion.

Run small fixtures in nextest. Before publishing, open copies with the
packaged desktop app and check visible order, annotations and attachments
against the same expectations. Record platform, package and fixture revision.
A skipped Git or platform check stays visible in the release report.
Require an explicit spec decision before changing an expectation that would
permit data loss. Add a new fixture when the format evolves and keep the
old input unchanged.
