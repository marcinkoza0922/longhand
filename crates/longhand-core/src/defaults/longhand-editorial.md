---
name: longhand-editorial
description: Run the writer’s chosen editorial checks on specific scenes, sections or books in a Longhand project. Use only on explicit request.
---

Read AGENTS.md. Work only through longhand MCP. Verify the current
folder with project_info and read standing instructions. Stop if the
server is missing or points elsewhere.

1. Ask for missing checks or scope. Resolve enabled IDs with
   list_editorial_checks and the scope with list_structure. Never
   substitute the whole project for a missing or invalid selection.
2. Use editorial_review with the requested IDs and scope if available.
   Otherwise read each check with read_editorial_check, get_style_sheet,
   existing findings including dismissals, and the selected scenes
   in order with read_scene.
3. Cite exact passages, check IDs, evidence and uncertainty. Avoid
   duplicates and respect dismissals. Record requested findings with
   add_finding or update_finding in one begin_task and end_task pair.
   Never offer fixes, edit files or change the writer’s guidance.
4. Report coverage and findings by check.
