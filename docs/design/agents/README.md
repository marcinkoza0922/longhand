# Agents

- [Open an external agent](launch.md) covers the one-click launcher, project skills and MCP setup for terminal and desktop clients.
- [Proposals](proposals.md): agents' changes to the writer's records, reviewed as diffs.
- [Conflicts](conflicts.md): watching the project folder, reloading, and merging annotations.
- [In the app (milestone 5)](milestone-5.md): the MCP server as built: protocol, tools, writes, tasks and commits, generated files.
- [In the app (milestone 6)](milestone-6.md): the story tools: timeline, knowledge, threads, staleness.

## MCP server

`longhand mcp [--project PATH]` runs an MCP server over stdio. It is the same
binary as the GUI, running headless, so agents work whether or not the GUI is
open. The GUI watches the project folder and picks up changes.

Every new project generates:
- `.mcp.json`, so agents launched in the folder discover the server;
- `AGENTS.md`, which explains the project layout, the provenance rules, the
  "never edit manuscript files" rule and common tasks;
- `CLAUDE.md`, containing only `@AGENTS.md`.

**Tools**

| Read | Write |
|---|---|
| `project_info`, `list_structure` | `upsert_entity`, `upsert_entity_type` |
| `read_scene` (prose plus metadata, with optional paragraph numbering) | `upsert_event`, `upsert_fact`, `upsert_thread` |
| `list_entities`, `read_entity` | `add_annotation` (scene or entry feedback, scene links) |
| `search` (full text plus fuzzy) | `resolve_annotation` (only for annotations the agent wrote) |
| `get_timeline`, `get_knowledge`, `get_threads` | `begin_task` / `end_task` (groups writes into one commit) |
| `list_stale`, `list_mentions` | `suggest_entry_change` |
| `list_issues`, `list_annotations`, `list_suggestions` | `add_issue`, `update_issue`, `reply_to_issue` |
| [Editorial guidelines](../improvements/editorial-guidelines.md) with standing instructions in `project_info` | |
| [Custom views](../improvements/agent-views.md) with `list_views` and `preview_view` | `propose_view` |
| [Manuscript datasets](../improvements/datasets.md) with `list_datasets`, `describe_dataset`, `query_dataset` | |

The [unified review contract](../improvements/unified-review/agents.md)
covers source locations, attribution, decision history and the
`find_problems` prompt. Both overview tools report default and effective
stages. An explicit stage guides a general review within the requested scope.

**Rules the server enforces:**
- Manuscript prose is read-only.
- Every write is validated against its schema and type templates.
- Records not marked `agent` can't be overwritten; the attempt becomes a
  suggestion instead.
- Writes are atomic: write to a temp file, then rename.
- New records have `agent` provenance. Feedback authors and source attribution
  come from the MCP client’s name.
