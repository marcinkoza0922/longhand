# Unified review and manuscript stages

**Implementation specification · Phase 9** · Source baseline `1425c183`

The writer notices a contradiction in chapter eight. They flag the passage,
attach a character’s eye color from the Codex, discuss it with a reader and
accept a suggested correction to the field. They check chapter two before
resolving the issue. They can do all this on a new project without setting
up a review, starting a pass, choosing a stage or running an agent.

## Handoff

> Implement the complete specification in `docs/design/improvements/unified-review/`.
> Read this index and [Implementation and verification](implementation.md)
> first, then the linked parts for each phase. Follow the repository’s
> `AGENTS.md`. Treat this as the target design where older descriptions
> disagree. Work in phase order, keeping each phase testable. Update the
> manual and affected design references as behavior lands. Report completed
> phases, verification and remaining work. The work queue records the implementation and verification.

For a smaller assignment, name a phase from the work queue. Use its exit
checks and return the next phase number. The following reading order keeps
each assignment focused. Earlier phases supply the contracts for later ones.

| Phase | Deliverable | Read alongside the work queue |
|---|---|---|
| 1 | Format and fixtures | Transition, Records, Previous revisions |
| 2 | Shared operations | Records, Codex and suggestions |
| 3 | Issues document | Issues page, Records, Automatic checks |
| 4 | Review at the source | Codex and suggestions, Issues page |
| 5 | Project-wide checks | Automatic checks, Issues page |
| 6 | Stage and progress | Stages, Progress and previous revisions |
| 7 | MCP integration | Agent tools, Records, Stages |
| 8 | Typing a suggestion | Suggesting while typing, Codex and suggestions |
| 9 | Final verification | All exit checks, Transition |

## Parts

- [Issues page and navigation](issues-page.md) defines the page, inspector, controls, keyboard paths, counts, filters and states.
- [Responsive Issues layout](issues-layout.md) covers compact corrections and the read-only source preview.
- [Review records](records.md) defines identities, storage, target resolution, threads, decisions and refresh.
- [Codex and suggestions](suggestions.md) covers human and agent feedback on entries, shared previews, acceptance and conflicts.
- [Suggesting while typing](suggesting.md) specifies optional editing behavior, including insertion, deletion, undo and safety.
- [Automatic checks](checks.md) covers project-wide spelling and grammar, live edits, stale records and background work.
- [Manuscript stages](stages.md) defines the optional setting, inheritance, agent guidance and priorities.
- [Progress and previous revisions](progress.md) removes passes, defines scene review and records how outstanding changes were handled before [their removal](../remove-previous-edits.md).
- [Agent tools](agents.md) specifies MCP contracts, attribution, permissions and example calls.
- [Development format transition](transition.md) covers breaking changes, development copies and older review data.
- [Implementation and verification](implementation.md) gives the sequence, code locations, format transition, tests and release criteria.

## Decisions

| Today | Target |
|---|---|
| Project Review in the bottom panel, Findings in a separate document | **Issues** opens one document with a list and detail. Search and Highlights remain in the bottom panel. |
| Scene review | **Review** in the inspector follows the current scene or Codex entry. It shares items and actions with Issues. |
| Finding | **Issue** records a problem, potentially across several sources. |
| Proposal or text suggestion | **Suggestion** previews a concrete change with **Accept** and **Reject**. |
| Comments | **Comment** starts a conversation. Replies stay in their thread. |
| Spelling and grammar list for the open document | **Spelling** and **Grammar** are live results in Issues and at the source. |
| Stale section | **Stale records** in Issues supports comparison with changed sources. |
| Revision Pass | Retire pass creation, named tracking, colors and pass management. Keep scene reviews, History, snapshots and an optional **Suggesting** toggle. |
| No stage | **Stage** defaults to **Draft** and can be ignored indefinitely. |

**Issues** names the destination. **Issue** is one type of feedback there.
Use “12 open items” for mixed results and “3 issues” for the Issue type.
Keep *what it is*, *who raised it* and *where it applies* independent.
An agent and a person can each leave all three kinds of feedback. Spelling,
grammar and stale records come from checks. They require no human filing.

### Three independent choices

1. **Stage** describes the work’s current priorities. It belongs to the
   project, with an optional manuscript override.
2. **Reading mode** displays the compiled book for uninterrupted reading at any stage.
3. **Suggesting** lets a person type a proposed edit in an editable prose
   surface. Ordinary editing is the default. Reviewing or changing stage
   never enables it.

Keep scene **Status** (Idea, Outline, Draft, Revised, Final), scene review
completion, the Writing and Reviewing layouts, Codex provenance and
**Mark up to date** independent. Changing one must not change the others.

## Boundaries

- Include the writer’s own feedback, returned DOCX feedback, agent work and
  automatic checks. Keep direct editing, export and navigation available
  regardless of open feedback. Keep details with the project across devices.
- Cover scene prose, Codex entry sheets and existing suggested changes to
  other project records. Leave separate Notes documents, research files and
  calendar editors alone. Entry **Notes** is part of the Codex sheet.
- Keep private manuscript highlights, TODO and provisional marks, cuts,
  reminders and link overrides out of Issues. No Codex highlighter. Preserve
  manuscript warnings, tools and exports for these existing features.
- Reuse existing authorship and returned-draft support. No accounts, shared
  online editing, assignments, required stages, pass templates or new set of
  editorial rules. Keep agents unable to write manuscript prose.
- Breaking changes are acceptable during development. Use one vocabulary
  across active APIs, tools and controls. Avoid permanent aliases and dual
  stores. Preserve the writer’s actual work as described in the transition.

## Reference points

Read [UI vocabulary](../../ui/README.md), the [style guide](../../ui/style-guide.md)
and [audit](../../ui/style-audit.md). The current [Reading mode](../reading-mode.md),
[annotations](../../file-formats/annotations.md), [findings](../../ui/views/findings.md),
[proposals](../../agents/proposals.md), [revision tools](../../revision-tools.md)
and [revision progress](../revision-progress.md) explain what exists today.
This plan supersedes their workflow and naming decisions when implemented.
The current [Codex schema](../codex-schema-redesign/README.md) and
[editorial cleanup](../editorial-cleanup-and-languages/README.md) still
apply. Do not bring back removed custom manuscript fields, Checks or Review Brief.
