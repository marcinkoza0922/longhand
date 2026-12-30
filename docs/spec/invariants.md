# Invariants across features

Use this page to trace a change across subsystem boundaries. The linked
requirements define the precise preconditions, outcomes and exceptions.

## The same item keeps its history

A rename changes a label. A move changes where the item appears. A change
of ID can also change paths and references. Two items can have the same
display name. A scene and its enclosing section can have different IDs.

| Operation | What to verify |
|---|---|
| Rename a manuscript document | [PROJECT-007](project.md#project-007) keeps its scene ID. |
| Move a folder | [PROJECT-011](project.md#project-011) carries the subtree. [PLAN-015](planning.md#plan-015) checks affected knowledge before commitment. |
| Change a scene ID | [PROJECT-008](project.md#project-008) retargets dependent data. [HISTORY-010](history.md#history-010) follows its earlier paths. |
| Split or merge prose | [EDIT-021](editor.md#edit-021) accounts for passages and notes. [RESEARCH-014](research.md#research-014) accounts for whole-document relationships. |
| Replace a missing reference at the same path | [RESEARCH-011](research.md#research-011) preserves the original attachment's missing identity until repaired. |

A restore that encounters a reused path is especially sensitive. Check
[binder undo](workspace.md#ui-008) separately from
[restoring a historical version](history.md#history-011).

## Selection and scope travel separately

Consider two panes, one showing a document and the other an outline.
The active pane determines which selection a passage command can use
([UI-010](workspace.md#ui-010)). Both planning panes see the same filters,
but the document, binder order and export selection remain independent
([PLAN-006](planning.md#plan-006)). A filtered move still uses the full
sibling list ([PLAN-014](planning.md#plan-014)).

The [active draft](project.md#project-013), [editor counts](progress.md#progress-002),
[reading steps](story.md#story-005), [query scope](datasets.md#data-004)
and [export sample](interchange.md#io-016) answer different questions.
Test them with an excluded subtree, an unplaced scene and a second book.
The [observed count discrepancy](progress.md#observations) remains open.

## Knowing where a passage moved is insufficient to change it

A mark can move with an edit or reattach after an external change
([EDIT-014](editor.md#edit-014) and [EDIT-015](editor.md#edit-015)).
Acceptance separately checks the original quote, context, ambiguity and
outcome ([REVIEW-017](review.md#review-017)). This matters when two
paragraphs contain the same sentence.

Review also spans several independent decisions.

- A reviewable suggestion can exist without an issue. Linking it does
  not delegate the issue decision ([REVIEW-013](review.md#review-013)).
- A source hash can be refreshed without changing protected content
  ([AGENT-017](agents.md#agent-017)). Review of changed source text must
  refer to what the writer actually saw ([STORY-014](story.md#story-014)).
- An MCP task groups writes for History. Its ending commit can fail
  after the files have changed ([AGENT-024](agents.md#agent-024)).
  [Agent write authority](agents.md#agent-014) applies to each operation.

## The decision must still apply when the write runs

| Between preview and execution | Required check |
|---|---|
| An external edit arrives before the watcher | Compare saved prose again under [SAVE-007](persistence.md#save-007). |
| The watcher already loaded a competing edit | Preserve the conflict in the pane under [SAVE-012](persistence.md#save-012). |
| The writer edits a different field while an entry suggestion waits | Check each proposed change separately under [REVIEW-020](review.md#review-020). |
| The book changes while the destination chooser is open | Recheck the proof and save state under [IO-021](interchange.md#io-021). |
| Local work or the remote tip changes during merge review | Revalidate before touching live files under [HISTORY-025](history.md#history-025). |

The file can also disappear. The [external deletion observation](persistence.md#observations)
describes a separate case still needing a decision.

## What a successful operation protects

| Successful operation | Result and limits |
|---|---|
| Local save | [SAVE-004](persistence.md#save-004) orders writes. [SAVE-006](persistence.md#save-006) covers individual file replacement. A later write can fail after an earlier file succeeded. |
| Checkpoint | [HISTORY-006](history.md#history-006) and [HISTORY-007](history.md#history-007) determine eligible files. |
| Named snapshot | [HISTORY-014](history.md#history-014) records a revision and omissions. Recovery needs the referenced objects. |
| Push | [HISTORY-021](history.md#history-021) sends committed work. |
| Archive | [IO-026](interchange.md#io-026) and [IO-027](interchange.md#io-027) govern inclusion, independently of Git ignores. A device's external access grant stays local. |
| Manuscript export | [IO-017](interchange.md#io-017) omits private editorial material. [IO-022](interchange.md#io-022) separates writing, recording and marking a submission sent. |

For interrupted remote updates the revision at the branch determines the
recovery direction ([HISTORY-027](history.md#history-027)). Ordinary saves
have no equivalent whole-project transaction.
