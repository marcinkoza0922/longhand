# Project layout

A project is a folder named `<Title>.longhand`. The app adds the suffix when
creating a project, importing a book, opening a snapshot copy or unpacking
an archive. It stays out of the book title. The manifest `longhand.toml`
identifies the project even if the folder is renamed or cloned under another
name. Opening either the folder or its manifest opens the same project in place.

On Linux, file managers can browse the folder. Desktop integration registers
the manifest and [project archives](import-export/export.md) (`.longhand.zip`)
for opening with Longhand. Git and agents work in the project folder directly.

After `longhand install-desktop`, opening a project in the GUI requests a
folder icon. KDE uses `.directory`, GNOME uses GIO metadata, Windows uses
`desktop.ini` with a relative `.longhand-folder.ico`, and Finder uses a
resource fork. Preserve existing customizations. Generated icons at the
root are local to the desktop and stay out of automatic history, snapshots
and archives. Opening in the MCP server never installs icons.

```
MyNovel.longhand/
  longhand.toml              # manifest: uuid, title, author, project settings
  AGENTS.md                  # generated: how agents should work with this project
  CLAUDE.md                  # generated: "@AGENTS.md"
  .mcp.json                  # generated: registers `longhand mcp` for agents
  .agents/skills/            # optional writing skills, .claude/skills/ for Claude
  .agents/mcp_config.json    # Antigravity
  .codex/config.toml         # Codex
  .pi/mcp.json               # Pi
  opencode.json              # OpenCode, or an existing JSONC configuration
  .gitignore                 # generated
  manuscript/
    structure.toml           # the order of parts, chapters and scenes
    scenes/<slug>.html       # one scene per file, including its details
  codex/
    types/<type>.toml        # entity type templates (character, location, event, …)
    calendars/<slug>.toml    # calendar definitions
    events/<slug>.md         # event Codex sheets (frontmatter + prose notes)
    facts/<slug>.toml        # atomic facts, holding each character's state over time
    <type-plural>/<slug>.md  # entity sheets: frontmatter fields + free prose
  threads/<slug>.toml        # plotlines and subplots
  issues/<slug>.toml       # issues with scene and entry locations, evidence and replies
  annotations/<scene>.jsonl  # comments, suggestions, overrides, reminders and cuts
  entry-annotations/<entry>.jsonl  # comments and text suggestions on a Codex sheet
  suggestions/<id>.toml        # changes and decisions
  assessments/<kind>-<item>-<key>.toml  # evidence for the last accepted assessment
  views/<slug>.toml          # saved dataset queries, charts and diagrams
  notes/                     # pages and reference files in folders
  research/                  # pages and reference files in folders
  item-links/<uuid>.toml     # format 14 identities and attachments
  related.toml               # format 16 connections to scenes and Codex entries
  editorial/
    instructions.md          # standing instructions, on first save
  stats/sessions.jsonl       # writing session history
  stats/reviews/<scene>.jsonl # dated scene review decisions, last valid line wins
  snapshots.jsonl            # named drafts, their commits and omissions
  submissions/<uuid>.json    # recorded exports, snapshots and paragraph maps
```

Format 4 stores [scenes as HTML](file-formats/scenes.md) and keeps the
writer’s [manuscript levels](sections/manuscript-levels.md) in
`structure.toml`. Format 5 adds the explicit manuscript role and
[book overrides](improvements/multiple-manuscripts.md) for series.
Format 6 allows [draft formatting](file-formats/scenes.md#draft-formatting)
and a project style table in `longhand.toml` for both novels and series.
Format 7 adds [chapter and scene templates](improvements/chapter-and-scene-templates.md)
and their assignments. Format 8 adds [custom manuscript fields](improvements/manuscript-fields.md)
and section values. Format 9 moves events and facts under `codex/events/` (as
first-class Codex Markdown sheets) and `codex/facts/`, adds Codex `Facts`,
`Knowledge`, `Time`, and `Thread` field kinds plus `metadata` field flags, and
adds section-level `threads` in `structure.toml`. Format 10 added per-item roles. Format 11 replaces roles and the manuscript schema with plain folders and documents, subtree `excluded` flags, non-enforcing [collation hints](sections/manuscript-levels.md) and a dedicated [Collation](sections/collation.md) step. Format 12 adds manuscript images. Format 13 stores issues and record suggestions in the new folders and saves the original suggestion anchor. Format 14 adds item identities and attachments. Format 15 adds recording transcripts and format 16 adds [related items](improvements/notes-and-research/related.md). Format 17 adds the Section collation hint. Longhand opens formats 4 through 17. See the [development conversion](improvements/unified-review/transition.md) for projects with earlier feedback. The first write of a style, formatted prose, exclusion or hint upgrades the manifest before saving data that older readers cannot understand. Opening a project leaves its format alone.

The optional [project palette](improvements/custom-colors/README.md)
in `longhand.toml` stores ordered `[[color_palette.colors]]` rows with
stable IDs, names and RGB values. The `use_project` flag selects this list
or the built-in colors. Restoring defaults retains the list. Recent choices
live in personal UI state.

[Print editions](improvements/book-layout.md) live in `longhand.toml`
under `editions.<id>` or `manuscript.books.<book>.editions.<id>`. Each
edition carries its own version. Builds without PDF preserve these tables.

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
id = "act-one"
title = "Act One"
level = "folder"
hint = "act"

[[section]]
id = "arrival"
title = "The Arrival"
level = "folder"
in = "act-one"

[[section]]
id = "dockside"
title = "At the docks"
level = "document"
in = "arrival"
scenes = ["dockside"]

[[section]]
id = "set-aside"
title = "Set Aside"
level = "folder"
excluded = true
```

The binder holds ordered folders and documents with optional exclusions and collation hints. Prose stays in the same file when a folder moves.

## Outside the project (XDG)

| What | Where | Notes |
|---|---|---|
| App config, keymaps, themes | `~/.config/longhand/` | TOML |
| Cache (search index, analysis cache) | `~/.cache/longhand/<project-uuid>/` | SQLite. Can be deleted at any time and is rebuilt from files |
| UI state (layout, open tabs, cursors) | `~/.local/state/longhand/<project-uuid>/` | Losing it is harmless |
| Last saves, archives and pushes | `~/.local/state/longhand/<project-uuid>/backups.toml` | Local to this device |

The cache is keyed by the manifest's UUID, so moving the folder doesn't
invalidate it.
