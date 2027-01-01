# Longhand — Design

A desktop application for writing novels, with first-class support for
delegating the upkeep of the Codex (the story bible) to AI agents.

Design history since the 2026-12-13 interview. See [current requirements](../spec/README.md)
and [risks](risks.md).

## Parts

- [Drafting and collation](drafting-collation.md) plans binder numbering, opening hints and reader-facing formatting.
- [Project layout](project-layout.md): the project folder, ids and references, and what lives outside it.
- [Sections](sections/README.md): the Manuscript and its levels, the Codex (the story bible, renamed), and Notes (milestones 15 to 17).
- [File formats](file-formats/README.md): scenes, entity sheets, story records, annotations and provenance.
- [Agents](agents/README.md): the MCP server, proposals, conflicts with the writer's edits.
- [Editor](editor/README.md): the formatted writing page, entity links, language tools, writing aids.
- [Revision tools](revision-tools.md): comments, suggestions, scene reviews, snapshots.
- [Version control](version-control/README.md): automatic commits, remotes, images and large files.
- [UI](ui/README.md): layout, startup, the views, keymaps, themes and help.
- [Import and export](import-export/README.md): manuscripts, the project archive, Scrivener, DOCX and ODT import.
- [Improvements](improvements/README.md) includes [Unified review and manuscript stages](improvements/unified-review/README.md) and the [novelist’s review](improvements/novelist-review.md).
- [The sample novel](sample-novel.md): a novel under way to look around in, shared with the development tools (milestone 20, done).
- [Risks](risks.md): technical risks and how each turned out.
- [Testing plan](testing/README.md) covers generated novels, recovery and regression testing.
- [Roadmap](roadmap.md) covers release preparation and platform targets.
- [Backlog](backlog.md) collects post-release ideas.

## Principles

1. **Clarity and usability first, aesthetics second.** Longhand should look and
   feel like a professional tool: dense, legible and predictable, closer to an
   IDE than a consumer app.
2. **Files are canonical.** Everything the writer might want to keep lives in
   plain text files in the project folder. Nothing important exists only in a
   database.
3. **Agents assist, the writer decides.** Agents can build and maintain the
   Codex, but they never change manuscript prose directly. They leave
   annotations and suggestions that the writer accepts or rejects.
4. **Everything is editable by hand.** Anything an agent generates can be viewed
   and edited in the app, and in a text editor.
5. **Keyboard-first.** Frequent actions never require the mouse. Helix- and
   Vim-style keymaps are supported across most of the app.

### Scope

- One novel by default. [Milestone 32](improvements/multiple-manuscripts.md) adds an optional manuscript level for books that share a Codex.
- Linux is primary. Windows and macOS are also desktop release targets.
- English only for now, for spelling and grammar.

### Stack

- Rust (edition 2024).
- UI: [GPUI Kit](https://github.com/longbridge/gpui-kit), built on GPUI.
- Grammar and spelling: `harper-core`, embedded as a library (may be vendored and
  extended later).
- Version control: `gix` (pure-Rust git).
- Cache: SQLite.

## Planned milestones

Next comes [release preparation](roadmap.md).

See also [Manuscript settings](improvements/manuscript-settings.md) and [Manuscript images](improvements/manuscript-images/README.md).

## Completed milestones

Deferrals describe the position at the time.

| # | Milestone | Contents |
|---|---|---|
| 0 | Skeleton and spike | GPUI Kit window, open/create project, manifest, binder; **prose editor spike** — *done* |
| 1 | Writing | Scene editor (three views), structure editing, word counts, autosave, git auto-commit — *done* |
| 2 | Keyboard | Keymap system, Helix and Vim presets, pickers, command palette, prose text objects — *done* (annotation picker moves to milestone 4) |
| 3 | Bible | Entity types and sheets, auto-linking, inspector — *done* (`link`/`no-link` overrides move to milestone 4) |
| 4 | Annotations | Comments, suggestions, link overrides, re-anchoring, Harper; gutter, overview ruler and spacing in the prose editor (vendored GPUI Kit, [Editor](editor/README.md#gutter-overview-ruler-and-spacing)) — *done* (paragraph spacing of less than a row moves to milestone 7) |
| 5 | Agents | `longhand mcp`, AGENTS.md/.mcp.json generation, provenance, proposals, Project review, watching the project folder — *done* (timeline, knowledge and thread tools, and `list_stale`, move to milestone 6; History is unscheduled) |
| 6 | Story views | Calendars, timeline, knowledge matrix, thread graph, staleness; their MCP tools (`get_timeline`, `get_knowledge`, `get_threads`, `upsert_event`, `upsert_fact`, `upsert_thread`, `list_stale`) — *done* (a thread graph drawn to scale, with zoom, moves to milestone 10; long values in the inspector's detail rows are cut off instead of wrapping, for milestone 7) |
| 7 | Polish | Themes (initial collection, theme picker, user import later removed), manual, stats and goals, revision passes, focus mode, typewriter scrolling, typographic autocorrect, paragraph spacing in the prose editor, wrapping long values in the inspector — *done* |
| 8 | Interchange | The manuscript model; export to Markdown, DOCX and ODT (Standard Manuscript Format), EPUB 3, PDF (Typst, book or manuscript); the `.longhand.zip` project archive and desktop integration; Scrivener import; DOCX and Markdown import with an assisted split — *done* (parts in the structure, imported footnotes and comments, and History, remotes and adding images are unscheduled) |
| 9 | Version control | History tab (per-document and whole-project history, diffs, restore, undo an agent task), remotes and push through the system `git`, adding research and images (WebP/JPEG, downscaling), the list of large files ([milestone 9](version-control/milestone-9.md)) — *done* (see [Research and history](improvements/research-and-history.md) and [Fetch and merge](improvements/fetch-and-merge.md) for follow-ups) |
| 10 | Thread graph to scale | A second spacing for the thread graph, along story time: axis breaks for long empty stretches, sub-rows for crowded lanes, zoom, a calendar axis ([Thread graph](ui/views/thread-graph.md#to-scale-milestone-10)) — *done* |
| 11 | Menus, settings and search | The menu bar with every command and its keys, Open Recent, Close Project, About, the editor's context menu, a clickable status bar ([Menus](ui/menus.md)); the writer’s settings dialog with fuzzy search over names and keywords, and `[startup]` ([Settings](ui/settings.md)); the novel's settings in a dialog from the binder ([Novel settings](ui/novel-settings.md)); keywords for Search the manual and the palette ([Help](ui/help.md)); find and replace across the novel ([Find and replace](editor/find-replace.md)); the manual on the welcome screen — *done* (see [Renaming from the Codex](improvements/codex-renaming.md) for milestone 38) |
| 12 | Key bindings | Changing single key bindings in Settings: every command and its keys, find by key, conflicts, reset, written to `keymap.toml` ([Keymaps](ui/keymaps.md#the-key-binding-editor-milestone-12)) — *done* (a sequence ending in Enter, and Escape, are still bound by hand in `keymap.toml`) |
| 13 | Page and panels | The writing area as a centred sheet on a desk, with `page`, `desk` and `page_border` theme colors derived for every theme; collapse buttons on the binder and inspector, rails to reopen them, dragging to collapse, panel sizes kept between runs ([Page and panels](ui/page-and-panels.md)) — *done* |
| 14 | Story views and findings | One Story document with a dropdown of views (Timeline, Knowledge, Threads, Findings, Progress) and one Story row in the binder ([Where the story views live](ui/views/story-switcher.md)); findings: plot holes, loose ends, contradictions and other problems, as records with anchored passages, a Findings view, marks in the prose, the writer's own findings, and the agent's tools and `find_problems` prompt, which never suggest fixes ([Findings](ui/views/findings.md)) — *done* |
| 15 | The Codex | The story bible renamed to the Codex, on disk (`codex/`) and everywhere else (format 2); calendars moved into it from Story; writer-defined groups in a type, with defaults for characters; icons and colors for the binder's sections ([The Codex](sections/codex.md)) — *done* |
| 16 | Manuscript levels | The writer's schema of levels above the scene, Part › Chapter by default, each level required or optional, in the book or not; its page in Novel settings, and what a change does to the novel; parts in exports and imports (format 3) ([Manuscript levels](sections/manuscript-levels.md)) — *done* |
| 17 | Notes | Notes in the binder, with folders to any depth; a note editor; notes with an entity type's fields; moving between Notes and the Codex ([Notes](sections/notes.md)) — *done* |
| 18 | First fixes | Undo and the cursor kept when switching documents, menus that fit the window, Live preview by default, "+" buttons and drag and drop in the binder ([First fixes](improvements/first-fixes.md)) — *done* |
| 19 | Simplicity | Empty Codex types hidden, a shorter scene form, the inspector hidden where it has nothing to show, one word per thing, a smaller Revise menu ([Simplicity](improvements/simplicity.md)) — *done* |
| 20 | Discoverability | Empty views with buttons, a palette that starts with what fits, pickers that can create what is missing, Add to Codex from the text, a sample novel ([Discoverability](improvements/discoverability.md)) — *done* |
| 21 | Usability | Side-by-side panes, Back and Forward, the corkboard and outline, splitting and merging scenes, reading a chapter whole, help with dates ([Usability](improvements/usability.md)) — *done* |
| 22 | Aesthetics | Less color in the binder, a clean page, the scene's title on the page, a bundled typeface, tidier headers ([Aesthetics](improvements/aesthetics.md)) — *done* |
| 23 | Quality of life | Quick notes, undo in the binder, today's words in the status bar, pickers for the cover and for icons ([Quality of life](improvements/quality-of-life.md)) — *done* |
| 24 | Reliability | Formatting through paste, editing, undo and export, warnings before Office import, checks for unsaved edits before export, and comments kept in project settings ([Reliability](improvements/reliability.md)) — *done* |
| 25 | The first page | Start in the prose, plan on cards or import straight into a new project. Find unnamed scenes by their opening words ([The first page](improvements/first-page.md)) — *done* |
| 26 | Coming back tomorrow | Next time reminders, editing a scene in Continuous draft with its neighbours visible, and keeping cuts and alternate versions with their scene ([Coming back tomorrow](improvements/coming-back-tomorrow.md)) — *done* |
| 27 | Planning a long novel | Shared scene filters and gaps between matches, compact cards, a thread legend and a choice of outline columns ([Planning a long novel](improvements/planning-a-long-novel.md)) — *done* |
| 28 | Story continuity | POV and reader knowledge in the scene inspector, a preview of changes before moving scenes and a comparison of stale facts with their sources ([Story continuity](improvements/story-continuity.md)) — *done* |
| 29 | Writing and Reviewing layouts | Two arrangements per novel for panels, marks, line length and spacing. Keep the passage in view when switching ([Writing and Reviewing layouts](improvements/layouts.md)) — *done* |
| 30 | Binder and menus | Reopen hidden panels from View, see which commands need a selection, add items where they belong and find Story Tools ([Binder and menus](improvements/binder-and-menus.md)) — *done* |
| 31 | Snapshots and backups | Name a draft in History or Export, compare it, open an independent copy and check local saves, archives and pushes ([Snapshots and backups](improvements/snapshots-and-backups.md)) — *done* |
| 32 | One project, several manuscripts | An optional manuscript role for series, per-book planning, counts, imports, exports and overrides with a shared Codex ([One project, several manuscripts](improvements/multiple-manuscripts.md)) — *done* |
| 33 | Draft formatting | Character and paragraph formatting, reusable project styles, private highlights and styled exports ([Draft formatting](improvements/draft-formatting.md)) — *done* |
| 34 | Chapter and scene templates | Per-book choices, POV defaults, styled headings and scene breaks in Continuous draft and export ([Chapter and scene templates](improvements/chapter-and-scene-templates.md)) — *done* |
| 35 | Revision progress | Daily goals for scenes reviewed or findings resolved by pass and book, and words added and removed between saves ([Revision progress](improvements/revision-progress.md)) — *done* |
| 36 | Submissions | Preview a sample by chapter or word limit, save presets and record what went out ([Submissions](improvements/submissions.md)) — *done* |
| 37 | Returned drafts | Compare a reader’s DOCX with the recorded export and current prose, then select comments and suggestions for Project review ([Returned drafts](improvements/returned-drafts.md)) — *done* |
| 38 | Renaming from the Codex | Review linked names and aliases by book, scene and occurrence ([Renaming from the Codex](improvements/codex-renaming.md)) — *done* |
| 39 | Research and history | Browse files beside the draft and trace earlier names ([Research and history](improvements/research-and-history.md)) — *done* |
| 40 | Fetch and merge | Compare both computers, resolve conflicting edits and recover the previous draft ([Fetch and merge](improvements/fetch-and-merge.md)) — *done* |
| 41 | Book layout | Design print editions, check facing pages and save the previewed PDF ([Book layout](improvements/book-layout.md)) — *done* |
| 42–51 | [Reading, planning and editorial work](improvements/README.md#order-of-work) | Reading mode, custom fields, editorial guidelines and checks, local rules, datasets, saved views, proposals and layered charts |
