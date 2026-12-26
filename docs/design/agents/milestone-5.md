# Agents in the app (milestone 5)

[Unified review](../improvements/unified-review/README.md) supersedes the feedback workflow, vocabulary and tool names in this historical description.

The [unified review contract](../improvements/unified-review/agents.md) supersedes the feedback tools described here.

- `longhand mcp [--project PATH]` runs the server; without `--project` it
  uses the current directory or the nearest folder above it that holds a
  `longhand.toml`. The server lives in `crates/longhand-mcp` (no GUI
  dependencies); the `longhand` binary hands over to it before starting
  the GUI.
- MCP over stdio, newline-delimited JSON-RPC 2.0, written by hand on
  `serde_json` (no SDK, no async runtime). Protocol version `2025-06-18`,
  with fallback to what the client asks for when it's an older one. Tools,
  and since milestone 14 one prompt ([Findings](../ui/views/findings.md#the-agent)):
  no resources or sampling. Results are text written for a
  model (Markdown, with TOML for records); a refused write is a tool error
  (`isError`) whose message says what to do instead.
- **Author.** The client's `clientInfo.name`, as a slug: `agent:<name>` on
  annotations and proposals. Agent commits are authored by
  `<name> (agent)` with the email `<name>@agents.longhand.invalid`, and
  committed by the writer.
- **Tools in milestone 5:** `project_info`, `list_structure`, `read_scene`,
  `list_entity_types`, `list_entities`, `read_entity`, `search`,
  `list_mentions`, `list_annotations`; `upsert_entity`,
  `upsert_entity_type`, `add_annotation`, `resolve_annotation`,
  `list_proposals`; `begin_task`, `end_task`. The timeline, knowledge and
  thread tools and `list_stale` come with milestone 6, which defines those
  files and staleness.
- `read_scene` can number paragraphs (`[3] …`); a paragraph is a run of
  non-blank lines (`longhand_core::text::paragraphs`).
- **Entity writes.** `upsert_entity` takes `type`, `id` (optional when
  creating: made from the name), `name`, `fields` and `prose`. Fields are
  merged: a key given replaces that field, `null` removes it, and keys not
  given stay; `prose` replaces the body only if given. Fields are checked
  against the type: unknown keys, `enum` values outside the options, `ref`s
  to missing entities (or of the wrong type), non-numbers and non-lists are
  refused, listing what's allowed. A new entity, or an `agent` one, is
  written (as `agent`); a `human` or `confirmed` one becomes a proposal.
  `upsert_entity_type` creates a type, or proposes a change to one.
  - Creating without an id is refused when the type already has an entity
    of that name (case aside): the message gives its id, so agents don't
    make duplicates.
  - Values are taken as the sheet takes them: an `enum` value matches its
    option case-insensitively and is stored in the option's spelling; a
    number may come as a numeric string; a `date` is a string or
    `{at, calendar}`, and a string for a date stored as a map sets its `at`
    and keeps the calendar. `null` also removes a field the type doesn't
    define (left over on the sheet).
  - An agent's proposals add up: a new write to a record builds on that
    agent's open proposal for it, if the proposal was made against the
    file as it is now (else on the file), and replaces it, keeping its id.
    A write that takes every change back withdraws the proposal.
- **Annotation writes.** `add_annotation` takes `scene`, `kind` (`comment`,
  `suggestion`, `link`, `no-link`), `quote` (exact text from the prose) and,
  when the quote occurs more than once, `paragraph` or `occurrence`
  (1-based); an ambiguous quote is refused, naming the paragraphs it occurs
  in. A reply takes `reply_to` instead of a quote. `resolve_annotation`
  works only on the agent's own annotations: a comment becomes `resolved`,
  a suggestion is withdrawn (`rejected`). A reply is resolved with its
  thread (through the first comment); links and no-links aren't resolved;
  one already closed is left as it is.
- **Tasks and commits.** `begin_task(title)` first commits the writer's
  outstanding changes, as the writer. `end_task` commits the files the
  agent wrote during the task, as the agent, with the title as the message
  and a list of what changed below it. Writes outside a task are committed
  the same way after 2 minutes without writes, and when the server exits.
  Agent commits take only the paths the agent wrote (`Vcs::commit_paths`),
  so the writer's concurrent edits aren't attributed to an agent. The
  exception is an annotations file both touched: it is committed whole, so
  a note the writer added to the same scene meanwhile goes into the agent's
  commit.
  - `begin_task` is refused while a task is open. Writes made before it,
    outside a task, are committed on their own first; then the writer's
    outstanding changes (`commit_all`, "Before agent task: <title>"). If
    the first commit fails, the second isn't tried: it would take the
    agent's writes as the writer's.
  - An agent commit's message is the task title (outside a task: the one
    change, or "<first change>, and N more changes"), a blank line, one
    `- <change>` line per write ("Created character mara-voss", "Proposed
    a change to character tobin (p-3fa2)", "Added a comment on scene
    dockside"), then the changed files, as in the writer's commits. A
    session that ends mid-task commits under the task's title.
- **Tool details.** `list_annotations` without `scene` lists open
  annotations across all scenes in reading order. `list_proposals` shows
  the agent's own by default (`all` for everyone's; `id` for one in full,
  with the proposed file). `search` tries the phrase, then all its words in
  any order, then words spelled approximately (edit distance up to a
  quarter of the word); it ignores case, Markdown emphasis and curly versus
  straight quotes. Milestone 11 adds an exact mode with Find in Project's
  options ([Find and replace](../editor/find-replace.md#replace)). `upsert_entity_type` takes the complete field list;
  `name`, `plural` and `icon` default to the existing type's (`plural` to
  the id made plural for a new one). Mistakes in a tool's arguments
  (unknown keys, wrong types, missing values) are tool errors, so the
  model can correct itself; a malformed message, an unknown method or an
  unknown tool are JSON-RPC errors.
- **Generated files.** `AGENTS.md`, `CLAUDE.md` and `.mcp.json` are written
  when a project is created and checked every time it is opened
  (`longhand_core::generated`); a file is written only if its content
  changes. `AGENTS.md` keeps Longhand's text between
  `<!-- longhand:begin -->` and `<!-- longhand:end -->` and refreshes only
  that part, so the writer can add their own instructions around it; a
  file without the markers gets Longhand's part appended, and one with
  incomplete markers is left alone and reported as a problem. `CLAUDE.md`
  is written only if missing. `.mcp.json` gets a `longhand` server entry
  (`"command": "longhand", "args": ["mcp"]`) added if it lacks one; other
  entries are left alone (a file that isn't valid JSON is reported, not
  touched).
- [Editorial guidelines](../improvements/editorial-guidelines.md) adds
  `get_style_sheet` and the writer's standing instructions to the server
  guidance and `project_info`. The managed section refreshes when the
  enabled check index changes. Duplicate and reversed markers, like
  incomplete ones, leave the file untouched.
