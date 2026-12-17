# Improvements

## Planned milestones 40 to 41

These are proposals. Each describes a writer’s task, the changes it needs
and a way to check the result. The manual describes the released behavior
and changes with the implementation.

- [40 · Fetch and merge](fetch-and-merge.md) previews incoming changes and handles conflicts with local work.
- [41 · Book layout](book-layout.md) gives the writer control of the printed page with a live PDF preview.

### Order of work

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

## Completed milestones 24 to 39

- [A novelist’s first week with Longhand](novelist-review.md) collects criticisms, suggested improvements and ways to test them.
- [Reliability](reliability.md) (milestone 24, done) covers formatted edits, Office handoffs, export checks and project settings.
- [The first page](first-page.md) (milestone 25, done) covers three ways to start a novel and finding scenes before naming them.
- [Coming back tomorrow](coming-back-tomorrow.md) (milestone 26, done) covers reminders, editing transitions in Read and setting prose aside.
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
- [Returned drafts](returned-drafts.md) (milestone 37, done) brings comments and proposed edits from a returned DOCX into Review.
- [Renaming from the Codex](codex-renaming.md) (milestone 38, done) lets the writer choose which linked mentions to change.
- [Research and history](research-and-history.md) (milestone 39, done) shows reference files in the binder and follows renamed files in History and changed-source review.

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
