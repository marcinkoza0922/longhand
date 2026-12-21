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

**Tools (sketch).**

| Read | Write |
|---|---|
| `project_info`, `list_structure` | `upsert_entity`, `upsert_entity_type` |
| `read_scene` (prose plus metadata, with optional paragraph numbering) | `upsert_event`, `upsert_fact`, `upsert_thread` |
| `list_entities`, `read_entity` | `add_annotation` (comment, suggestion, link, no-link) |
| `search` (full text plus fuzzy) | `resolve_annotation` (only for annotations the agent wrote) |
| `get_timeline`, `get_knowledge`, `get_threads` | `begin_task` / `end_task` (groups writes into one commit) |
| `list_stale`, `list_mentions` | |
| `list_findings` (milestone 14) | `add_finding`, `update_finding` (milestone 14) |
| [Editorial guidelines](../improvements/editorial-guidelines.md) with `get_style_sheet` and standing instructions in `project_info` | |
| [Editorial checks](../improvements/editorial-checks.md) with `list_editorial_checks`, `read_editorial_check` | Findings can include a check, evidence and uncertainty. |
| [Custom views](../improvements/agent-views.md) with `list_views` and `preview_view` | `propose_field`, `propose_field_values`, `propose_view` |
| [Manuscript datasets](../improvements/datasets.md) with `list_datasets`, `describe_dataset`, `query_dataset` | |

Milestone 14 adds the server's first prompt, `find_problems`
([Findings](../ui/views/findings.md#the-agent)).
For a review against specific checks use `editorial_review` with the
check IDs and an explicit scope. Only `all` requests the entire project.

**Rules the server enforces:**
- Manuscript prose is read-only.
- Every write is validated against its schema and type templates.
- Records not marked `agent` can't be overwritten; the attempt becomes a
  proposal instead.
- Writes are atomic: write to a temp file, then rename.
- Every write is stamped `provenance = "agent"` and the author is taken from
  the MCP client's name.
