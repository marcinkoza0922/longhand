# Findings (milestone 14)

[Unified review](../../improvements/unified-review/README.md) supersedes the feedback workflow, vocabulary and tool names in this historical description.

An agent reads the novel and finds **plot holes, loose ends,
contradictions, unexplained plot points** and similar problems, and links
every passage involved, **without suggesting fixes**. The writer decides
what to do with each. Findings are a story record of their own, listed in
**Story › Issues** ([Where the story views
live](story-switcher.md)) and marked in the prose. Designed 2026-12-14,
from the [Backlog](../../backlog.md).

## The record

`issues/<id>.toml`, one file per finding, however many scenes it spans:

```toml
id = "the-letters-date"
kind = "contradiction"
summary = "The letter is dated the day after Mara reads it on the quay."
status = "open"                  # open | dismissed | resolved
author = "agent:claude"          # or "human"
created = "2026-12-14T10:02:00Z"
records = ["event:mara-arrives"] # optional: binder ids of records involved

[[passages]]
id = "loc-1"
scene = "the-letter"
quote = "dated the fifteenth of Thaw"
prefix = "The letter was "
suffix = ", in the Admiral's"
hint = 812
found = "dated the fifteenth of Thaw"
note = "The letter's date."

[[passages]]
id = "loc-1"
scene = "untitled-scene"
quote = "She read it twice"
# …
note = "Mara reads it on the fourteenth."
```

- **Kinds**: `contradiction` (two passages, or a passage and a record,
  can't both be true), `plot-hole` (an event the story's own logic
  doesn't allow), `loose-end` (something set up and never paid off),
  `unexplained` (something that happens without a cause the reader is
  given), `continuity` (a detail that drifts: a name, an eye color, an
  injury, a date), `other`. Each has an icon, so the kind never shows by
  color alone.
- **Passages** are anchored as [annotations](../../file-formats/annotations.md)
  are (quote, prefix, suffix, hint), with the same attaching and
  re-anchoring code (`longhand_core::annotation`). `found` is the quote as
  it was when the finding was made and is never rewritten; `note` says
  what the passage contributes. A finding has at least one passage.
- **Status** is the writer's: `open`, `dismissed` (with an optional
  `reason`), `resolved`. `status_changed` records when. Since
  [milestone 35](../../improvements/revision-progress.md), `status_pass`
  records the active pass ID at resolution or dismissal. Reopening clears it.
- Findings carry `author` (the MCP client's name, as for annotations),
  not [provenance](../../file-formats/provenance.md): they aren't records
  the writer maintains, so there are no proposals. An agent may change
  only its own open findings (below); the writer may change any.
- Unknown keys survive a save; a file that doesn't parse is reported and
  left alone, as for every record.
- Changing a scene's id updates `scene` in every passage; deleting a scene
  orphans its passages (below).
- [Editorial checks](../../improvements/editorial-checks.md) can add a
  `[check]` table with its `id`, original `name` and the BLAKE3 `hash` of
  the Markdown file. The optional `evidence` list and `uncertain` flag
  belong to the finding. The inspector distinguishes a changed check
  from a changed passage.

## Issues

The [Issues document](../../improvements/unified-review/issues-page.md)
shows the problem, passages, discussion, decisions and related suggestions.
Open it from **Story › Issues** or the fixed **Editorial** row. The Review
inspector follows the source. The **Story** menu includes **Report Issue…**,
**Add to Issue…**, **Resolve Issue**, **Dismiss Issue…**, **Reopen Issue**
and **Delete Issue…**. With no scene open, reporting an issue asks which
scene to open for a selection.

## In the prose

- Open findings' passages are a mark layer of their own (kind `finding`):
  a gutter icon of the finding's kind, a faint underline in the semantic
  palette's `thread-6` (orange), and a tick in the overview ruler's
  annotation lane. "Hide findings in the prose" turns the layer off (UI
  state, as revision marks).
- **Hovering** a passage shows a card: kind, summary, this passage's note,
  "Passage 1 of 3" with links to the others (which open their scenes), and
  Dismiss and Resolve.
- **Next and previous finding passage**, across scenes in reading order,
  are commands in the palette and the Go menu, with no default keys (they
  can be bound with milestone 12's [key binding
  editor](../keymaps.md#the-key-binding-editor-milestone-12)).
- **Re-anchoring.** Edits in the app shift passages exactly, as
  annotations; saving a scene rewrites the anchors (quote, prefix, suffix,
  hint) of the findings that have passages in it, in the same autosave and
  commit. Outside changes re-attach by fuzzy matching; a passage that
  can't be placed is **orphaned**: kept with its quote, listed in the
  inspector with **Place at selection**, and counted as changed.
- **Changed since.** A passage whose current quote differs from `found`,
  or that is orphaned, is changed: the writer may have fixed the problem.
  The finding stays open until the writer resolves it; nothing resolves
  itself.

## The agent

The [unified review agent tools](../../improvements/unified-review/agents.md) supersede this milestone’s tool names and arguments.

The writer runs their own agent, as for every other agent task: Longhand
launches nothing.

- **Tools** in `longhand mcp`:
  - `list_findings` (`status`: `open` by default, or `dismissed`,
    `resolved`, `all`; `scene`; `kind`): each finding with its id, kind,
    summary, status and reason, author, records, and passages (scene,
    quote, note, whether changed).
  - `add_finding` (`kind`, `summary`, `passages`, `records`): each passage
    is `scene`, `quote`, and optionally `paragraph` and `occurrence`, as
    `add_annotation` takes them, plus `note`. A quote that isn't found, or
    is ambiguous, is refused with the candidates, as there.
  - `update_finding` (`id`; `summary`, `kind`, `add_passages`,
    `remove_passages`, `records`, or `withdraw: true` to delete it): only
    the agent's own open findings. A dismissed or resolved finding, or the
    writer's, is refused.
  - Writes go through `begin_task`/`end_task` like any other, so one run is
    one commit ("Found 6 problems in the story" from the task's title).
- **No fixes.** The record has nowhere to put one: a summary says what is
  wrong (at most 400 characters), a passage's note what that passage
  contributes. The tool descriptions, the prompt and `AGENTS.md` all say
  to describe and never to fix, and not to add suggestions or comments
  proposing changes while finding problems. The server can't judge prose,
  so this is an instruction, not a check; the writer dismisses what
  overreaches.
- **A dismissed finding isn't raised again.** `add_finding` compares
  checked findings by check ID and unchecked findings by kind. It refuses
  a matching finding with a passage that overlaps a passage of a
  dismissed finding whose text hasn't changed since it was dismissed,
  and returns the dismissed finding and the writer's reason. Once the
  text there changes, it may be raised again. An open matching finding
  on an overlapping passage is refused too, pointing to it, so the
  agent extends it with `update_finding` instead.
- **The `find_problems` prompt.** The MCP server's first prompt
  (`prompts/list`, `prompts/get`), which clients offer as a command
  (Claude Code: `/mcp__longhand__find_problems`). Arguments: `scope`
  (`all`, a chapter id, or scene ids; default all) and `kinds` (default
  all). Its text tells the agent to call `list_findings` with `status:
  "all"` first; to read the scenes in reading order with `get_timeline`,
  `get_knowledge` and `get_threads` beside them; to quote the passages
  involved; never to suggest fixes; to work inside one task; and to end
  with a short report of what it added, by kind.
- **`AGENTS.md`** gains a Findings section under the story records (the
  format, the kinds, the rules above) and a "Finding problems" common task
  pointing to the prompt.

## The manual

The story chapter gets a Findings section (the view, the actions, the
marks, running the prompt from an agent); the agents chapter lists the
tools and the prompt.

## Settled while building

- **`dismissed_as`.** "Whose text hasn't changed since it was dismissed"
  needs the text at that moment, so dismissing writes it to each passage
  as `dismissed_as`, only where it differs from `found`. Reopening or
  resolving removes it.
- **The status filter.** Open shows the open findings with Dismissed and
  Resolved as collapsed headings below; All shows the same with both
  expanded; Dismissed and Resolved show only those.
- **"The open scene"** is the scene open last, since the Findings view
  takes the editor area.
- **Enter in the view** opens the finding's first placed passage.
- **What a command applies to**: the passage under the cursor when the
  editor has the keyboard, or the view's selection when the Findings view
  has it; otherwise the binder's selected finding, then whatever is open.
- **Next and previous passage** wrap around at the ends of the manuscript.
- **Passages of a deleted scene** are listed in every scene's inspector:
  the scene they belonged to is gone, and they can be placed in any.
- **Conflicts.** If a finding's file changed on disk while a scene was
  being edited, the disk's version is taken in before its anchors are
  rewritten.
- **Icons** are bundled by name (`crates/longhand/src/assets.rs`); one left
  out draws nothing, so a test checks every kind's.
