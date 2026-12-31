# Development format transition

[Specification](README.md) · [Review records](records.md) · [Implementation](implementation.md)

Use a clean cutover. The app is in development. This plan permits breaking
commands, keymap identifiers, UI state, agent schemas and project format.
Keep one runtime implementation. Preserve manuscript text, Codex data,
review decisions and pending edits. A targeted one-time conversion of
development fixtures is sufficient. No migration wizard or long-lived
compatibility layer.

## Project format

At the source baseline `IMAGE_FORMAT` is 12. Allocate `REVIEW_FORMAT = 13`
(or the next unused value if another feature lands first) and update
`FORMAT_VERSION`, `Manifest::check_format` and current creation paths.
Make new projects and the sample use the new format. Stage still defaults
to Draft through absence. Preserve format-specific tests by constructing
older manifests explicitly. Keep existing support for earlier formats
without old review files. Use `Project::ensure_format` before their first
write requiring the new review schema. Opening, reading and scanning alone
must never upgrade a manuscript.

If a project contains records in `findings/` or `proposals/`, detect it before
normal initialization or generated-file writes in both GUI and MCP. Explain
which folders require conversion. Refuse a mix of populated old and new
review directories. Never start with an apparently empty Issues page when old data
exists. A copied History revision from before the change can use the same
conversion. Do not rewrite prior commits, snapshots or submitted drafts.

## One-time conversion

Provide a small Rust development command in the existing xtask crate.
Target `cargo xtask upgrade-review <source.longhand> <new.longhand>`.
It works on a fresh copy of a closed development project from this
baseline. Treat the source as readonly. Never run this as part of startup.
There is no requirement to support every historical development snapshot.

1. Reject a nonempty destination, nested paths, an unsupported manifest,
   mixed review directories, conflicting IDs or paths leaving the root.
   Reuse the project archive code to stage the copy with history when
   available. Follow its symlink and Git safety rules. Report archive
   exclusions, including exports and local remote configuration. Abort on
   skipped project data. Use an isolated temporary directory and publish
   the destination only after validation.
2. Rename `findings/` to `issues/` and `proposals/` to `suggestions/` in
   the copy, retaining file stems, IDs, attribution, extra fields and
   base and proposed content. Missing new status means open. Assign stable
   location IDs to existing passages in the copy. Make their order
   deterministic. Preserve original quotes, dismissal context and dates.
   Unknown or broken records must be reported with paths. Never discard
   them to make validation pass.
3. Leave `annotations/*.jsonl`, `stats/reviews/` and previous sessions
   intact. Read old pass metadata as historical data only. Stop emitting
   pass configuration. Keep unknown manifest values through `toml_edit`.
   Never call the existing delete-pass operation, which accepts its marks.
   See [Removing Previous Edits](../remove-previous-edits.md). For an existing text suggestion
   without `expected`, prefer the returned original anchor, otherwise use
   its saved anchor as the best available baseline. Capture it before
   attaching to live prose and persist it as `expected` on the next
   annotation save. If uncertain require fresh review. Never treat a
   moving live anchor as a new expected value.
4. Set the new manifest format in the copy. Validate using the application
   parsers. Compare file and record counts, source bytes, issue status,
   pending changes, marks and original evidence. Open the result twice
   and assert no second conversion and no duplicate items. Print the
   destination and any obsolete custom view references. The original
   remains available for comparison or recovery.

## Breaking names

| Surface | Change |
|---|---|
| Runtime | Rename the story concept Finding → Issue and Proposal → RecordSuggestion where the distinction matters in code. A compiler error, parser problem or diagnostic need not become an Issue type. |
| Commands | Replace ShowReview and OpenFindings with OpenIssues. Route AcceptProposal and ApplySuggestion through one AcceptSuggestion action. Consolidate Reject the same way. Drop pass commands. Rebind current defaults in Standard, Helix and Vim. |
| Local state | Use `issues` for the view, startup choice and headless selector. Remove the review tab and active pass. Fall back safely on stale selections or old config. Preserve unrelated preferences. Surface obsolete custom key bindings through normal diagnostics. |
| Datasets | Rename Findings to Issues and the finding ID column to issue. Add entry references. Keep one row per issue. Reviews now has one latest decision per scene, keyed by scene, without a pass column. Update query descriptions, row navigation and MCP. |
| Saved views | Report obsolete dataset or pass columns by view name with a way to edit or recreate the view. Leave the saved definition intact until the writer acts. |
| MCP | Publish [the new tool set](agents.md). Regenerate only managed guidance. Leave user-written regions and custom skills alone. |

Update core `dataset/{catalogue,rows}.rs`, app `workspace/datasets.rs`,
`ui_state.rs`, config and startup handling, the sample fixture and
`perf_bench.rs`. Verify old hand-written keymaps never trigger an unrelated
destructive command. Test project archive round trips, Git merge validation
and **Undo agent task…** against the new directories. A project archive
contains feedback and decisions. Book exports contain only the selected
draft content under the existing export rules.
