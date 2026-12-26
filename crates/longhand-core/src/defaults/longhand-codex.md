---
name: longhand-codex
description: Update a Longhand novel’s Codex from the manuscript or refresh entries after revisions. Use when the writer asks to maintain story information.
---

Read AGENTS.md. Use the longhand MCP tools only. Check that project_info
reports the current folder and read the standing instructions. Stop if
the server is missing or points elsewhere.

1. Confirm the requested book and scenes with list_structure. For a
   refresh, use list_stale and group entries by changed scene.
2. Read each relevant scene with read_scene. Check list_entity_types,
   list_entities, search and read_entity before adding entries. Check
   existing suggestions. Keep aliases, distinguish inference from fact
   and cite the manuscript. Notes are never evidence.
3. For requested changes, call begin_task once. Use upsert_entity with
   sources and a note for proposed changes. Follow the provenance rules.
   Pass just the ID and sources for a stale entry that still holds.
4. Call end_task. Summarize changes, suggestions and open questions. Leave
   the prose, structure and manuscript guidelines alone.
