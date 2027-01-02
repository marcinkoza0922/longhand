# Longhand behavioral specification

The numbered requirements define the intended behavior of the desktop app,
project files and `longhand mcp`. Start with the task below, then follow
the requirement links to related behavior and the evidence in each chapter.

This first edition reconstructs the application at `cbe82aef` (30 December
2026). Later changes to the specification travel with the code in Git.
The project [format number](project.md#project-020) versions the data on
disk independently.

## Where to look

| Task | Chapter |
|---|---|
| Identify what a name means in the UI, files or API | [Terminology](terminology.md) defines shared terms and identities. |
| Check behavior spanning several features | [Invariants](invariants.md) connects rules about scope, ownership, saving and recovery. |
| Create, open or upgrade a novel | [Project](project.md) defines file boundaries, IDs, structure, series and compatibility. |
| Save, resolve a conflict or leave a project | [Persistence](persistence.md) describes save states, atomic writes, refresh and annotation merging. |
| Launch, navigate or change preferences | [Workspace](workspace.md) covers startup, panels, focus, binder actions, keymaps and themes. |
| Follow an explicit jump | [Arrival highlights](arrival.md) define the local cue for a navigation destination. |
| Write or revise prose | [Editor](editor.md) specifies formatting, clipboard, undo, anchors, split and merge, search and language tools. |
| Arrange the draft | [Planning](planning.md) defines scope, shared filters, cards, tables, moves and continuity previews. |
| Maintain the story bible | [Codex](codex.md) defines types, entry editing, timed fields, mentions, renaming and languages. |
| Trace what happened and who knows | [Story](story.md) covers calendars, timelines, knowledge, threads, staleness and travel. |
| Query the book | [Datasets](datasets.md) specifies row selection, calculations, saved views and graphics. |
| Connect an agent | [Agents](agents.md) covers generated guidance, launching, protocol, write permissions and tasks. |
| Discuss and decide changes | [Review](review.md) defines Issues, suggestions, evidence, checks, outcomes and stages. |
| Collect notes and sources | [Research](research.md) covers pages, file identity, device grants, attachments, related items and viewers. |
| Track work | [Progress](progress.md) defines writing sessions, word counts, goals and review credit. |
| Recover or synchronize work | [History](history.md) defines commits, snapshots, remote updates, merge and recovery. |
| Bring work in or send it out | [Interchange](interchange.md) covers imports, collation, reading, export, returned drafts and archives. |
| Verify a change | [Conformance](conformance.md) gives reproducible checks, interpretation of results and agreed regression checks. |

## Reading a requirement

Each level-three heading such as [SAVE-012](persistence.md#save-012)
identifies one requirement. Its scope includes the conditions in the
surrounding section. Tables attached to the requirement define its cases.
Apply all matching rules unless the table explicitly specifies a priority.

- **MUST** requires the behavior. **MUST NOT** prohibits it.
- **SHOULD** describes a default that can have a justified exception.
- **MAY** permits a choice. When the writer is the subject, the choice
  belongs to the writer.

Examples illustrate the rules. Evidence points to implementation and
representative tests. Observations, design history and open questions are
informative. A documented failure mode does not authorize losing work.
A passing example establishes only the cases exercised. Neither the
examples nor this edition exhaust every combination of inputs and actions.

## Keeping the contract current

1. Follow the user's latest explicit decision. For a behavior change,
   update its requirement, relevant tests and affected manual text together.
   Keep rationale and plans in [Design](../design/README.md).
2. Check actual behavior in code and the running app. A recent interaction
   refinement can supersede an older design. For example, the tested
   [single-document Draft action](planning.md#plan-001) reflects the
   change in `cbe82aef`. When intent is unclear, record the evidence and
   decision needed. Avoid silently adopting a bug or restoring an old design.
3. Keep IDs stable when rewording or moving a rule. Use the next unused
   number in its family for a new behavior. When retiring a rule, keep its
   heading with a short explanation and successor link where appropriate.
   Update incoming links if the file moves.
4. Link to a requirement from a non-obvious branch or regression test when
   the reason would otherwise be hard to recover. A reference such as
   `docs/spec/review.md#review-017` is checked by `cargo xtask lint`.
   Keep the local explanation close to the decision.

See [working on Longhand](../../AGENTS.md) for repository instructions.
