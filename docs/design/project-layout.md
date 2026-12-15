# Project layout

A project is a plain folder. The `longhand.toml` manifest marks it as a project
and is the file the OS associates with Longhand: opening it opens the project.

```
MyNovel/
  longhand.toml              # manifest: uuid, title, author, project settings
  AGENTS.md                  # generated: how agents should work with this project
  CLAUDE.md                  # generated: "@AGENTS.md"
  .mcp.json                  # generated: registers `longhand mcp` for agents
  .gitignore                 # generated
  manuscript/
    structure.toml           # the order of parts, chapters and scenes
    scenes/<slug>.md         # one scene per file: frontmatter + prose
  codex/
    types/<type>.toml        # entity type templates (character, location, …)
    calendars/<slug>.toml    # calendar definitions
    <type-plural>/<slug>.md  # entity sheets: frontmatter fields + free prose
  timeline/
    events/<slug>.toml       # timeline events
  knowledge/<slug>.toml      # one file per fact, holding each character's state over time
  threads/<slug>.toml        # plotlines and subplots
  findings/<slug>.toml       # problems found in the story, with their passages (milestone 14)
  annotations/<scene>.jsonl  # comments, suggestions, link overrides, per scene
  proposals/<id>.toml        # agents' proposed changes to the writer's records
  notes/                     # the writer's notes, in folders (.md, .txt)
  research/                  # arbitrary reference material
  stats/sessions.jsonl       # writing session history
```

This is format 3, since milestone 16, which put the writer's own levels in
`structure.toml` ([Manuscript levels](sections/manuscript-levels.md)).
Format 1 had `bible/`, and the calendars in `timeline/`; format 2 had only
chapters. Older formats are refused.

## Identity and references

- Every object has a **stable slug ID**, such as `mara-voss` or `dockside`. The ID is
  the filename stem and is also stored in the file.
- Renaming an object's *title* does not change its ID. Changing the ID is an
  explicit refactor that updates every reference.
- All cross-references use IDs, never paths.
- **Ordering lives in `structure.toml`, never in filenames.** Reordering
  chapters changes one file.

```toml
# manuscript/structure.toml
[[section]]
level = "part"
id = "part-one"
title = "Part One: The Harbour"

[[section]]
level = "chapter"
id = "arrival"
in = "part-one"
title = "The Arrival"
scenes = ["dockside", "customs-house", "first-night"]

[[section]]
level = "chapter"
id = "the-admiralty"
in = "part-one"
title = "The Admiralty"
scenes = ["summons", "audience"]
```

The levels are the writer's, in `longhand.toml`: Part › Chapter by default.

## Outside the project (XDG)

| What | Where | Notes |
|---|---|---|
| App config, keymaps, themes | `~/.config/longhand/` | TOML |
| Cache (search index, analysis cache) | `~/.cache/longhand/<project-uuid>/` | SQLite. Can be deleted at any time and is rebuilt from files |
| UI state (layout, open tabs, cursors) | `~/.local/state/longhand/<project-uuid>/` | Losing it is harmless |

The cache is keyed by the manifest's UUID, so moving the folder doesn't
invalidate it.
