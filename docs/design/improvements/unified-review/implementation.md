# Implementation and verification

[Specification and decisions](README.md)

Use this as a work queue. Each phase names the starting files at
`1425c183`, including several that will be renamed. Check the current
implementation and nearest tests before editing. Paths below are relative
to `crates/longhand-core/src` (core), `crates/longhand/src` (app) and
`crates/longhand-mcp/src` (MCP). Finish the behavior, tests and relevant
manual changes together. Keep a brief phase and test log in the handoff
if implementation spans sessions.

## 1. Characterize existing behavior and set up the new format

Format 13 uses `issues/` and `suggestions/`. The development command
`cargo xtask upgrade-review SOURCE DEST` stages a copy with history.
The conversion fixtures cover old decisions, original evidence, a returned
insertion and a revision deletion. The existing series tests exercise a
shared Codex entry. The archive, merge and task undo tests exercise the
new folders. Phase 2 starts with shared operations on these records.

- Create Rust fixtures covering a fresh project, the sample novel, two
  books sharing an entry, and a disposable pre-change project with all
  existing types of feedback. Include a returned insertion, an agent
  suggestion, a closed comment and an outstanding revision deletion.
  Capture expected source content and links before changing anything.
- Implement the [format transition](transition.md). Start with core
  `manifest.rs`, `project.rs`, `project/settings.rs`, `finding.rs`,
  `proposal.rs`, `project/refresh.rs` and `project/refresh/findings.rs`.
  Keep the app building through the rename. Separate the mechanical
  change of nouns from changes to behavior.
- Exit when new and converted fixtures reopen without lost feedback,
  existing unrelated projects remain usable and mixed or malformed
  inputs fail safely.

## 2. Implement core review operations

The saved review projection is `Project::review` with an optional document
scope. The core tests cover independent entry edits, issue discussions,
missing sources, unreadable sidecars and recovery of a saved insertion.
Archive, merge and task undo tests include entry feedback. Issues
checks the displayed version before a decision and keeps the outcome in
the suggestion file. Phase 3 connects the shared projection to the workspace.

- Read [Review records](records.md) and [Codex and suggestions](suggestions.md).
  Implement typed locations and keys, entry sidecars, issue discussion,
  linked suggestions, closed record outcomes, safe application and queries.
  Adapt `annotation/{record,attach,scenes,merge}.rs`,
  `project/{annotations,findings,entities,scenes,split_merge,planning}.rs`,
  `agent.rs`, `agent/{entities,story,planning}.rs` and `vcs/undo.rs`.
  Extract helpers from near-limit files before growing them.
- Start with tests of saved project state. Include writer feedback in
  lists. Use one query for project and document scope. Keep display
  strings, input state and GPUI out of core. Verify every mutation after
  reload, including rejected changes and partial failures.

## 3. Connect one workspace review model and page

The Issues document uses the shared projection for saved feedback, with
live scene annotations, available editor checks and stale records. The
binder counts open saved feedback. Search and Highlights remain below the
editor. The Review inspector links to the same keys. Returned drafts open
at the first imported item. The agent profile passed 2,392 tests with
eight skipped. Both lints passed. Desktop checks covered Back and opening
a source beside Issues. Headless captures covered light, dark and high
contrast.

Remaining work on this page includes adding and repairing locations from
detail, showing the current value beside conflicting suggestions, and
sharing decision controls with the inspector. Stage priority currently
uses reading order. The full project check and stage work follow in phases
5 and 6. The desktop check covered the default scale and Standard keys.

- Follow [Issues page and navigation](issues-page.md). Replace
  `story/findings_view/` with the Issues document. Reuse
  `workspace/{story_doc,doc,open,save,panes,startup,review,external}.rs`,
  `workspace/review/planning.rs` and the useful comparison code in
  `bottom_panel/{items,diff_view,review}.rs`. Extract shared controls before
  removing `Tab::Review`. Keep Search and Highlights alive, including their
  selection and synchronization after removing the old review refresh.
- The workspace owns project data, live overlays, dirty keys, retained
  tasks and command dispatch. The page owns local navigation, inputs,
  list and detail state. Build row summaries when inputs change. Keep disk
  reads, checker construction and full diffs out of render. Emit keyed
  events from the inspector and page. Reuse one decision handler.
- Update `binder/refs.rs`, `workspace/binder_panel.rs`, `workspace/binder_panel/labels.rs`,
  `workspace/status_bar.rs`, `workspace/returned.rs`, `inspector/tabs.rs`,
  `workspace/inspector.rs`, `workspace/diagnostics.rs`, local UI state,
  startup settings and pickers. The existing `StoryDoc::set_open_findings`
  is a no-op. Wire actual count notifications. Verify saved feedback,
  single-item navigation, Back, side-by-side panes and returned DOCX import.

## 4. Enable feedback at the source

The entry header and field labels open Review. The workspace captures the
target before opening a form. Entry suggestions use a detached copy of the
field editors. The inspector and Issues share the decision handler. The
source tests cover ownership, independent field edits and an issue linking
two scenes and a field. The next phase is 5, automatic checks.

- Wire `workspace/{annotations,findings,finding_info,review_mode}.rs`,
  `workspace/review_mode/{controls,context_menu,marks}.rs`,
  `editor/{annotations,findings,marks,toolbar/editorial}.rs` and
  `inspector/{annotations,finding}.rs`. Share selection checks with
  Continuous draft and use the compiled scene mapping for Review mode.
- Extend `sheet.rs`, `sheet/{render,fields,edits,events,view,controls}.rs`
  and `workspace/codex.rs`. The Notes body is already a `SceneEditor`.
  It currently drops finding events and treats annotation edits as sheet
  edits. Separate feedback saves from entity changes. Enabling the whole
  scene feature set would expose unwanted private tools on the sheet.
- Exit when a human can create and decide feedback on text, structured
  fields and entire entries. Verify issue-only Codex targets and a single
  issue linking two scenes and one field. Check no provenance change from
  commenting, and no editor selection lost on a failed suggestion.

## 5. Integrate automatic checks

Issues checks the selected scope and Progress requests the whole project.
The workspace shares checkers by effective style and retains results by
source slot and revision. Review and Issues offer fixes and suggestions.
Stale entries and story items use the same source comparison as facts.
The next phase is 6, stages and progress.

Implement [Automatic checks](checks.md) using core `language.rs`,
`project/settings.rs` and `story/stale.rs`. Inspect app
`editor/diagnostics.rs`, `editor/diagnostics/{card,commands}.rs`,
`bottom_panel/diagnostics.rs` and `workspace/{diagnostics,story_info}.rs`.
Keep previous language actions usable. Verify a scoped background scan,
interactive edits, error recovery, stale comparison and deduplication
before retiring any remaining bottom-panel diagnostic code.

## 6. Retire passes and wire stages

Named passes are retired. The last valid decision in the scene log
determines the current review. Progress and Manuscript settings share the
checked stage write. Issues uses the selected scope for priority and
retained marks have individual decisions. Phase 7 connects MCP.

Implement [Progress and previous revisions](progress.md) and
[Manuscript stages](stages.md). Start in core `project/{reviews,revision,series}.rs`,
`annotation/revision.rs`, `stats/revision.rs` and `levels/settings.rs`.
Update app `workspace/{revision,writing}.rs`, `workspace/revision/progress.rs`,
`workspace/writing/progress_modal.rs`, `progress/{revision,render}.rs`,
`editor/revision/`, settings and status bar. Remove obsolete state and mark
creation at the source, including replace-all and previously kept editors.
Verify old marks, current scene review, per-book statistics and every stage
without making Stage a prerequisite.

## 7. Connect agents

MCP uses shared issue, annotation and suggestion operations. The server
reports effective stages and open counts, and refreshes manuscript guidance
while preserving writer files. Tests cover mixed locations, attributed
replies, explicit suggestions, dismissal evidence, invalid arguments,
decisions after reload, task undo and an open workspace with a separate
MCP handle. Phase 8 adds Suggesting while typing.

Follow [Agent tools](agents.md). Implement the core permission and target
validators before exposing new tool arguments. Update MCP dispatch, schemas,
examples, prompt text, default guidance and refresh behavior. Test independent
GUI and MCP project handles. Verify agent-only writes cannot change prose
and the same record is visible once in the page and once in the inspector.

## 8. Enable Suggesting

The active editor diverts input into a separate replacement buffer. Scene
prose, Continuous draft and entry Notes share the checked feedback write.
The tests cover typing, composition, clipboard, modal insert, undo, saved
updates, failure recovery and pane isolation. Phase 9 audits the complete
workflow.

Follow [Suggesting while typing](suggesting.md). Test the pre-edit
interception with a real `SceneEditor` before adding toolbar controls.
Prove typing, IME, clipboard, modal keys, undo and autosave leave source
bytes intact. Then enable Continuous draft and entry Notes. Keep this
phase isolated so changes to editor input do not block explicit feedback.

## 9. Audit the complete workflow

The three presets share `workspace::AcceptSuggestion` and
`workspace::RejectSuggestion`. The Issues dataset includes scene and
entry references. Custom Views reports obsolete queries by name and
keeps their source until the writer saves. The workflow tests cover
export at Draft and Complete, a compiled issue with an MCP reply and
a split-pane edit, and a returned edit accepted, undone and rejected.

Check `menus/table.rs`, `commands/{tables,suggested}.rs`, `keys.rs`,
`wording.rs`, `workspace/{palette,actions}.rs`, all three files in
`crates/longhand/keymaps/`, startup choices, UI persistence, datasets,
sample data, developer tooling and help search. Trace all uses of
`ShowReview`, `OpenFindings`, `AcceptProposal`, `ApplySuggestion`,
`RevisionPass`, `Tab::Review` and `FindingsView`. Remove dead code and
unused handlers. Keep implementation terminology out of writer-facing copy.

Update the manual chapters for getting started, structure, planning, story,
annotations, revision, agents, keyboard, settings, configuration, goals,
files, export and Codex. Update the [UI vocabulary](../../ui/README.md),
[menus](../../ui/menus.md), [view destinations](../../ui/views/story-switcher.md),
[project layout](../../project-layout.md), [file formats](../../file-formats/README.md),
[agent docs](../../agents/README.md), [revision tools](../../revision-tools.md)
and other affected current design pages. Mark superseded decisions in older
plans and repair links and anchors. Keep descriptions of released behavior
accurate during intermediate phases.

## Verification checklist

Use existing Rust test modules, especially app `workspace/tests/` for
review, findings, annotations, panes, `export/returned.rs`, revision progress,
diagnostics, Codex, settings and keyboard. Keep regression cases while
updating obsolete expectations. Add core fixtures and GPUI interaction
tests. Each part above contains specific tests. Also run this sequence.

1. Create and export a novel without touching Stage or feedback. Then
   complete the same tasks in Complete. Check scene Status never changed.
2. From Review mode flag a contradiction. Add another scene and a Codex
   field. Have an agent reply and suggest a field correction. Change an
   unrelated field in the other pane. Accept, verify all unrelated work
   survived, resolve the issue and reopen the project. Check counts and links.
3. Import the same returned DOCX twice. Apply one edit, undo, then reject.
   Check text, duplicate protection, attribution and decision consistency.
4. Trigger a changed target, missing source, unreadable record, simultaneous
   agent write, failed checkpoint and interrupted save. Verify no silent
   replacement and a clear route back to the pending work.
5. Review a 100-scene fixture with thousands of diagnostics. Confirm
   virtualization, responsive interactive checks, stable focus, cancellation
   and no full-project rebuild per keystroke.

Use a real window for keyboard-only and pointer runs, with both sidebars,
a split, long labels, increased text size, all keymaps and disabled actions.
Check the [audit](../../ui/style-audit.md) and both GPUI guides. Update the
shot selectors before using these target examples.

```sh
cargo xtask shot --theme 'Longhand Light' view:issues
cargo xtask shot --theme 'Longhand Dark' --size 900x640 view:issues
cargo xtask shot --theme 'Github Dark High Contrast' --size 900x640 view:issues
cargo nextest run --profile agent
cargo xtask lint
cargo lint-rs
```

Capture a Codex comparison, narrow detail, empty and filtered results,
Progress, the Stage dropdown and a conflict too. Run the three repository
checks before handoff. Report automated results separately from visual and
manual checks. List any unverified paths explicitly.
