# Backlog

Changes the writer has asked for that still need design before they can be
scheduled (raised 2026-12-14). Each says how things are today and what
designing it has to settle. When one is designed, it moves to the part of
the design it belongs to and gets a milestone; remove it from here.

## Comments kept in `longhand.toml`

Novel settings change one key at a time and keep the file's comments, but
other commands still rewrite the file whole and drop them: Add to
dictionary, Progress's goals, revision passes, and Commit anyway in Large
files. They should all write through the same one-key path
(`Project::write_manifest_text`).

## A layout editor for publishing

A proper layout editor, built on Typst (which already makes the PDF export,
[Export](import-export/export.md)), with fuller formatting for writers who
publish: trim sizes, margins, fonts, chapter openings, drop caps, running
heads, front and back matter.

- Long-term. To settle: whether it is a set of options over Longhand's
  Typst templates or editing the Typst itself with a live preview; where
  the layout lives (committed in the project); how it relates to the
  manuscript format, which stays fixed by convention.

## The Manuscript, the Codex and Notes

Three top-level sections in the binder, with different rules:

- **The Manuscript and the Codex are structured.** Each has its own icon
  and text color in the binder, so they stand apart from the writer's
  notes. They can have levels ("folders"), but only ones the writer has
  defined in a **schema** that the app follows: for the manuscript, say,
  Act › Chapter › Scene. The app recognises those levels and nothing else;
  a folder made by hand outside the schema (an "Act 1" folder in the file
  manager) means nothing to it.
- **The Codex** (today's story bible, renamed; folder `codex/`) holds what
  is canonical: the entities the prose refers to (characters, places,
  objects…), made from entity types. Automatic links, the inspector and
  agents' tools work on it, as today.
- **Notes are loose**: anything the writer wants to keep, organised as
  they like. A new project gets an empty Notes folder. The writer can make
  folders at the top level of Notes, and inside their own folders, to any
  depth, and add in any folder a blank note or one made from a template.

- Today: the manuscript's chapters and optional parts are levels in
  `manuscript/structure.toml`, and scenes are flat files in
  `manuscript/scenes/` (ordering never lives in file or folder names,
  [Project layout](project-layout.md)). Entity types and sheets live in
  `bible/`, grouped by type in the binder. Free-form Markdown is in
  `notes/`, which the binder doesn't organise.
- To settle:
  - **Where a schema's levels live on disk.** Today's levels are entries
    in `structure.toml`, not folders, so reordering changes one file and
    files never move. Defining levels as folders that the app looks for
    would reverse that rule; keeping them in `structure.toml` keeps it,
    with folders only in the binder. Pick one before anything else.
  - The schema format (per project, in `longhand.toml` or its own file),
    what happens to existing content when the schema changes (Part ›
    Chapter › Scene to Act › Chapter › Scene, or adding a level), and the
    defaults (today's Part › Chapter › Scene, Part optional).
  - The Codex's schema: entity types already group it; whether the writer
    can add levels under a type (Characters › Main, Minor).
  - Renaming "story bible" to "Codex" everywhere: the binder heading, the
    folder, the manual, the design docs, the MCP tools and the generated
    `AGENTS.md`; migrating existing projects' `bible/` folders to `codex/`.
  - Whether a note made from an entity template is an entity (linked, in
    the inspector) or only borrows its fields; and how a note is promoted
    into the Codex, and back.
  - The icons and colors: semantic palette entries, so themes can set
    them, with defaults derived for imported themes.
