# Improvements

## Maintaining the code

- [Shared rules from the terminology cleanup](abstraction-candidates.md) covers binder normalization, document saves, highlight offsets and automatic suggestions.

## Workspace usability

- [Creating and splitting while writing](drafting-actions.md) covers the contextual Draft button, subdivision, reveals and assigning collation hints.
- [Workspace transitions](workspace-transitions.md) plans quiet movement for panels, binder folders, editor panes and inspector sections.
- [Inspector, pane header and toolbar motion](workspace-motion-followup.md) extends the transition plan to Story and Review sections, sidebar reflow and editing modes.
- [Center panes during sidebar changes](responsive-panes.md) records how views and the bottom panel follow the sidebar edges and recover space in narrow panes.
- [Suggestion previews](suggestion-previews.md) plans Before and After passages and aligned decision buttons in Review and Issues.

- [Removing Previous Edits](remove-previous-edits.md) records the removal of revision marks, review actions and tracking code while keeping the current manuscript intact.
- [Adding documents to the project](adding-documents.md) describes manuscript import at the drop position, editable notes and previews of original documents.
- [Notes and Research](notes-and-research/README.md) maps eight phases, their impact on Longhand and implementation specs through Phase 7.
- [Document navigation controls](document-navigation.md) specifies viewport paging, pane placement and when adjacent documents open at the beginning.
- [Binder hierarchy in Corkboard and Outline](planning-hierarchy.md) (done) covers sibling cards, expandable rows and filters independent of item kind.
- [Rearranging folders on the corkboard](corkboard-folders.md) (done) covers direct child cards, chapter moves and the expanded *Harbour*.
- [Custom colors and palettes](custom-colors/README.md) specifies a visual picker for formatting and private highlights, editable project colors and eight locked adaptive swatches.
- [Ignore one proofreading issue](proofreading-decisions.md) plans persistent per-occurrence decisions, Language entry creation and aligned Review actions.
- [A quieter Review inspector](review-inspector.md) specifies grouped feedback, review badges, document context actions and direct proofreading fixes.
- [Review passage connectors](review-connectors.md) describes temporary lines and off-screen arrows for pointer and keyboard previews.
- [Unified review and manuscript stages](unified-review/README.md) specifies one Issues page, manuscript and Codex feedback, shared suggestion controls, review progress without passes and optional stages starting at Draft.
- [Codex schema redesign and manuscript field simplification](codex-schema-redesign/README.md) removes custom manuscript fields, adds built-in scene/folder `location` and `author` fields, hardcodes the 16 top-level Codex types (including `Race`, `Creature`, `Plant`, `Magic`, `Technology`, and `Culture`), and supports bidirectional Show/Hide visibility for built-in and inherited fields.
- [Editorial cleanup and Language Codex category](editorial-cleanup-and-languages/README.md) removes redundant Style Sheet, Editorial Checks and Local Rules/Prose Statistics screens, simplifies Story › Editorial into Story › Agent, and adds a Language Codex type with a Lexicon field wired into Harper spell checking.
- [Manuscript images and two-page spreads](manuscript-images/README.md) adds inline images, block figures, full-page plates, panoramic and paired two-page spreads, `media/` storage, two-pass verso-floating Typst pagination and print preflight checks.
- [Manuscript settings, agent guidelines and tense checking](manuscript-settings.md) refocuses Project settings into Manuscript settings with a clear manuscript vs. project split, moves Startup view to app settings, generates token-efficient `AGENTS.md` guidance from structured style settings and author instructions, and adds local tense checking to Harper.
- [Working in the manuscript](workspace-review/README.md) records the baseline review, proposed changes and reproducible checks for the binder, panes, planning and Editorial.

## Order of work

Milestones 42 to 48 cover reading, planning, editorial work and queries.
Milestones 49 to 51 added saved views, proposals and layered graphics.
Writers can read the book, define fields, edit a style sheet, run local checks
and explore tables without an agent.

| # | Milestone | What the writer can do |
|---|---|---|
| 42 | [Reading mode](reading-mode.md) | Read the compiled book and resume at the saved passage. |
| 43 | [Custom manuscript fields](manuscript-fields.md) | Define typed fields for scenes and each level of the outline. |
| 44 | [Planning with custom fields](planning-fields.md) | Edit columns, filter scenes and choose details for cards. |
| 45 | [Editorial guidelines](editorial-guidelines.md) | Maintain a style sheet and standing instructions, including the project's `AGENTS.md`. |
| 46 | [Editorial checks](editorial-checks.md) | Ask a person or agent specific questions and review the evidence in Findings. |
| 47 | [Local rules and prose statistics](local-rules.md) | Check terminology, spot repetitions and count occurrences on the device. |
| 48 | [Manuscript datasets](datasets.md) | Query project data and trace results back to the book. |
| 49 | [Custom views](custom-views.md) | Build and save tables and charts that follow the draft. |
| 50 | [Agent proposals for fields and views](agent-views.md) | Preview an agent's chart and review proposed fields and values. |
| 51 | [Composable graphics](composable-graphics.md) | Combine marks and scales into diagrams that the standard charts cannot express. |

**42** and **47** share the map from visible words to the source prose.
**43 → 44** extends planning. **45 → 46** and **45 → 47** share the
Editorial section. **48** uses the fields from 43 and exposes results
from 46 and 47. **49** uses the same queries that power the app
and MCP. **50** adds proposals to 43 and 49. **51** extends 49 and uses
the same preview and review as 50.

## Earlier order of work

Put recovery (31) in place before changing how a novel is organized (32).

- **32 → 34, 35 and 38.** Decide which scenes belong to each book once.
  Templates, revision totals and the scope of a rename all use that answer.
- **33 → 34.** The draft’s named styles can also format chapter titles.
- **31 + 32 + 34 → 36 → 37.** A submission records the snapshot, book,
  included scenes and formatting. Those give the returned draft a baseline.
- **39 and 40** can proceed separately. Both build on
  [History](../version-control/milestone-9.md) and use 31 for recovery.
- **34 + 36 → 41.** Book layout uses the headings and markers from
  templates and the same preview as submissions.

Try the [novelist’s review](novelist-review.md#how-to-decide-what-to-build)
again with a new writer, a full draft and a two-book project. Watch where
the writer hesitates over what will change or which book will go out.

## Completed milestones 24 to 41

- [A novelist’s first week with Longhand](novelist-review.md) collects criticisms, suggested improvements and ways to test them.
- [Reliability](reliability.md) (milestone 24, done) covers formatted edits, Office handoffs, export checks and project settings.
- [The first page](first-page.md) (milestone 25, done) covers three ways to start a novel and finding scenes before naming them.
- [Coming back tomorrow](coming-back-tomorrow.md) (milestone 26, done) covers reminders, editing transitions in Continuous draft and setting prose aside.
- [Planning a long novel](planning-a-long-novel.md) (milestone 27, done) covers filtering scenes, measuring gaps and fitting more of the manuscript on screen.
- [Story continuity](story-continuity.md) (milestone 28, done) compares POV and reader knowledge, previews moves and reviews changed sources.
- [Writing and Reviewing layouts](layouts.md) (milestone 29, done) remembers two arrangements of the panels, marks and prose for each novel.
- [Binder and menus](binder-and-menus.md) (milestone 30, done) fixes panel focus, checks highlighted prose, simplifies adding Codex items and names Story Tools.
- [Snapshots and backups](snapshots-and-backups.md) (milestone 31, done) covers finding, comparing and recovering a draft and checking backup status.
- [One project, several manuscripts](multiple-manuscripts.md) (milestone 32, done) gives the outer level a manuscript role for books that share a Codex.
- [Draft formatting](draft-formatting.md) (milestone 33, done) covers character and paragraph formatting, reusable styles and what travels with the draft.
- [Chapter and scene templates](chapter-and-scene-templates.md) (milestone 34, done) covers shared definitions, book defaults, chapter openings and scene markers.
- [Revision progress](revision-progress.md) (milestone 35, done) counts a day spent cutting and reviewing.
- [Submissions](submissions.md) (milestone 36, done) selects, previews and records a sample for an agent or reader.
- [Returned drafts](returned-drafts.md) (milestone 37, done) brings comments and proposed edits from a returned DOCX into Issues.
- [Renaming from the Codex](codex-renaming.md) (milestone 38, done) lets the writer choose which linked mentions to change.
- [Research and history](research-and-history.md) (milestone 39, done) shows reference files in the binder and follows renamed files in History and changed-source review.
- [Fetch and merge](fetch-and-merge.md) (milestone 40, done) previews incoming work and resolves conflicts with local changes.
- [Book layout](book-layout.md) (milestone 41, done) gives the writer control of the printed page with a live PDF preview.

## Milestones 18 to 23

Thirty improvements in six milestones, from a review of the app on
2026-12-15: the sample novel and a nearly empty one, looked at in the
window, and checked against the code. All six milestones are done.

- [First fixes](first-fixes.md) (milestone 18, done): undo and the cursor kept between documents, menus that fit, Live preview by default, "+" and drag and drop in the binder.
- [Simplicity](simplicity.md) (milestone 19, done): quieter new novels, a shorter scene form, an inspector that hides itself, one word per thing, a smaller Revise menu.
- [Discoverability](discoverability.md) (milestone 20, done): empty views with buttons, a palette that starts with what fits, no dead ends, Add to Codex, a sample novel.
- [Usability](usability.md) (milestone 21, done): side-by-side panes, Back and Forward, the corkboard and outline, splitting and merging scenes, reading a chapter whole, help with dates.
- [Aesthetics](aesthetics.md) (milestone 22, done): a calmer binder, a clean page, the scene's title on the page, a bundled typeface, tidier headers.
- [Quality of life](quality-of-life.md) (milestone 23, done): quick notes, undo in the binder, today's words, and pickers for the cover and for icons.

### Order

The numbers are the proposed order. What depends on what:

- **18 before 19 and 21.** A new novel can hide its empty types only once
  "+" offers them. Panes and Back need documents that keep their place, and
  the corkboard reuses the binder's drag and drop.
- **19 before 20.** The words are settled before empty views, buttons and a
  sample novel use them.
- **21 is by far the largest.** It has its own order, and each step can
  ship alone.
- **22 and 23 depend on nothing**, except that undo in the binder (23) also
  covers 18's drag and drop. It can come forward if dragging proves too
  easy to do by accident.
