# Improvements

## Planned milestones 30 to 41

These are proposals. Each describes a writer’s task, the changes it needs
and a way to check the result. The manual describes the released behavior
and changes with the implementation.

- [30 · Binder and menus](binder-and-menus.md) covers the View menu bug, selection commands, adding to a row, the Codex picker and the name Story Tools.
- [31 · Snapshots and backups](snapshots-and-backups.md) covers finding, comparing and recovering a draft and checking backup status.
- [32 · One project, several manuscripts](multiple-manuscripts.md) gives a level in the existing schema a special role when writing a series.
- [33 · Draft formatting](draft-formatting.md) covers text and paragraph formatting, named styles and what travels with the draft.
- [34 · Chapter and scene templates](chapter-and-scene-templates.md) lets a writer choose headings and markers without editing the prose.
- [35 · Revision progress](revision-progress.md) counts a day spent cutting and reviewing.
- [36 · Submissions](submissions.md) selects, previews and records a sample for an agent or reader.
- [37 · Returned drafts](returned-drafts.md) brings comments and proposed edits from a returned DOCX into Review.
- [38 · Renaming from the Codex](codex-renaming.md) offers changes to linked mentions when an entry’s name or aliases change.
- [39 · Research and history](research-and-history.md) brings reference files into the binder and follows renamed files in History.
- [40 · Fetch and merge](fetch-and-merge.md) previews incoming changes and handles conflicts with local work.
- [41 · Book layout](book-layout.md) gives the writer control of the printed page with a live PDF preview.

### Order of work

Fix the Binder toggle first. Ship the other small changes in 30 independently.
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

## Completed milestones 24 to 29

- [A novelist’s first week with Longhand](novelist-review.md) collects criticisms, suggested improvements and ways to test them.
- [Reliability](reliability.md) (milestone 24, done) covers formatted edits, Office handoffs, export checks and project settings.
- [The first page](first-page.md) (milestone 25, done) covers three ways to start a novel and finding scenes before naming them.
- [Coming back tomorrow](coming-back-tomorrow.md) (milestone 26, done) covers reminders, editing transitions in Read and setting prose aside.
- [Planning a long novel](planning-a-long-novel.md) (milestone 27, done) covers filtering scenes, measuring gaps and fitting more of the manuscript on screen.
- [Story continuity](story-continuity.md) (milestone 28, done) compares POV and reader knowledge, previews moves and reviews changed sources.
- [Writing and Reviewing layouts](layouts.md) (milestone 29, done) remembers two arrangements of the panels, marks and prose for each novel.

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
