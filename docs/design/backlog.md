# Backlog

Changes the writer has asked for that still need design before they can be
scheduled (raised 2026-12-14). Each says how things are today and what
designing it has to settle. When one is designed, it moves to the part of
the design it belongs to and gets a milestone; remove it from here.

## A distinct writing area

The editor's page should stand apart from the window around it: its own
background color, not the panels'.

- Today the prose editor uses the theme's general background, as the
  binder and inspector nearly do ([Themes](ui/themes.md)).
- To settle: a semantic palette entry for the page (and its border or
  shadow), derived for imported Helix, kitty and Ghostty themes that have
  no such color; whether the page is a centred sheet at the prose measure
  or fills the pane; how focus mode and the three views use it.

## Recent projects and reopening the last one

Being built in milestone 11: the welcome screen lists recent projects
([Menus](ui/menus.md#smaller-additions)), and Settings has a choice
between showing the welcome screen at launch and opening the last project
([Settings](ui/settings.md)); the two are wired together when both land.
Kept here until it's merged.

## Collapsible sidebars

The binder and the inspector can already be hidden from the keyboard
(`Ctrl+Alt+B`, `Ctrl+Alt+I`) and, with milestone 11, from the View menu.
What's missing is a visible way to do it.

- To settle: a collapse button on each panel's header and a strip (or
  icon rail) left when collapsed that opens it again; whether dragging a
  panel narrower than a threshold collapses it; that the state is kept in
  the UI state, as it is for the bottom panel.

## A layout editor for publishing

A proper layout editor, built on Typst (which already makes the PDF export,
[Export](import-export/export.md)), with fuller formatting for writers who
publish: trim sizes, margins, fonts, chapter openings, drop caps, running
heads, front and back matter.

- Long-term. To settle: whether it is a set of options over Longhand's
  Typst templates or editing the Typst itself with a live preview; where
  the layout lives (committed in the project); how it relates to the
  manuscript format, which stays fixed by convention.

## Canonical entries and looser notes

Two kinds of writing about the story, kept apart:

- **The story bible stays, renamed the Codex** (folder `codex/`). It
  holds what is canonical: the entities the
  prose refers to (characters, places, objects…), made from entity types.
  Automatic links, the inspector and agents' tools work on it, as today.
- **Notes are looser**: anything the writer wants to keep, organised as
  they like. They can make folders and subfolders, and add in any of them a
  blank note or one made from a template.

- Today: entity types and sheets live in `bible/`, free-form Markdown in
  `notes/`, which the binder doesn't organise ([Project layout](project-layout.md)).
- To settle:
  - Renaming "story bible" to "Codex" everywhere: the binder heading, the
    folder, the manual, the design docs, the MCP tools and the generated
    `AGENTS.md`; migrating existing projects' `bible/` folders to `codex/`.
  - Whether a note made from an entity template is an entity (linked,
    in the inspector) or only borrows its fields; and how a note is
    promoted into the Codex, and back.
  - Whether notes' folders live only under `notes/` or anywhere at the
    project root, given the folders Longhand owns (`manuscript/`,
    `timeline/`, `annotations/`, …).

## The story views, and an agent that finds problems

The timeline, knowledge matrix, thread graph and Progress open only from
the binder's context menu (right-click), from the palette or from their
keys (`Ctrl+Alt+V` then a letter). That is hard to find, and how this part
of the app is reached and arranged needs rethinking (milestone 11's Story
menu helps, but isn't the answer).

A new feature for this part of the app: an agent reads the novel and finds
**plot holes, loose ends, contradictions, unexplained plot points** and
similar problems, and links every passage involved, without suggesting
fixes. The writer decides what to do with each.

- To settle:
  - Where the views live: a home for "story" with its views as tabs, a
    panel, or binder entries opened with a click; how the binder shows them.
  - The findings: a story record of its own (kind, a summary, the linked
    passages with their quotes, status: open, dismissed, resolved), or
    annotations grouped by finding; where they're listed (Review, or a view
    of their own); how a finding stays attached as the text changes
    (annotations' re-anchoring).
  - How the agent runs: an MCP tool set the writer's own agent uses
    (`list_findings`, `add_finding`) with a prompt in the generated
    `AGENTS.md`, consistent with "agents assist, the writer decides".
  - What stops it suggesting fixes, and how a dismissed finding isn't
    raised again.
