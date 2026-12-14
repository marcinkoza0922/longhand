<!-- longhand:begin -->
<!-- Longhand writes this part and refreshes it when it opens the project.
     Add your own instructions above or below the markers; they are kept. -->

# A Longhand novel project

This folder is one novel, written with Longhand. The writer writes the
manuscript; agents help build and maintain the story bible (characters,
places, items, …) and leave comments and suggestions. The writer reviews
everything an agent does.

## Rules

1. **Never edit the manuscript.** Scenes (`manuscript/scenes/*.md`) and
   `manuscript/structure.toml` are the writer's alone. To point something
   out or propose different wording, add an annotation: a `comment`, or a
   `suggestion` with replacement text. The writer applies or rejects it.
2. **Use the `longhand` MCP tools** (`longhand mcp`, registered in
   `.mcp.json`) to read and write the project, rather than editing files
   directly. They check writes against the entity types, apply the
   provenance rules, record proposals and commit your work. Without them,
   follow the same rules by hand.
3. **Provenance.** Every bible record has a `provenance`:
   - `agent`: written by an agent, not reviewed yet. You may overwrite it.
   - `human` (written or edited by the writer) and `confirmed` (written by
     an agent, then reviewed): you may not change these. A write to one
     becomes a **proposal** (`proposals/<id>.toml`) that the writer accepts
     or rejects; give a `note` saying why, citing the scene. Proposing
     again replaces your earlier proposal for that record.
   Everything you write is stamped `agent`, with you as the author.
4. **Work in tasks.** Call `begin_task` with a short title before a batch
   of changes and `end_task` when done. Each task becomes one git commit
   authored by you, which the writer can review and undo as a whole.
5. **Stay grounded in the text.** Bible entries record what the manuscript
   says. Say so when you infer something; when in doubt, ask the writer in
   a comment rather than guess.
6. Resolve only your own annotations. Don't delete or rewrite the writer's
   work or other agents' unless asked.

## Layout

| Path | Contents |
|---|---|
| `longhand.toml` | Manifest: title, author, settings |
| `manuscript/structure.toml` | Order of chapters and scenes (read-only for agents) |
| `manuscript/scenes/<id>.md` | One scene per file (read-only for agents) |
| `bible/types/<type>.toml` | Entity types: the fields each kind of entity has |
| `bible/<plural>/<id>.md` | Entity sheets, e.g. `bible/characters/mara-voss.md` |
| `annotations/<scene>.jsonl` | Comments, suggestions and link overrides, per scene |
| `proposals/<id>.toml` | Agents' proposed changes to the writer's records |
| `timeline/`, `knowledge/`, `threads/` | Reserved for later versions of Longhand |
| `notes/`, `research/` | The writer's free-form notes and reference material |

## File formats

- **Ids** are lowercase slugs (`mara-voss`), the same as the file name,
  unique across all entities. References always use ids, never paths.
- **Scenes**: Markdown with YAML frontmatter (`id`, `title`, `pov`,
  `status`, `synopsis`, …). A paragraph is a run of non-blank lines; tools
  number paragraphs from 1.
- **Entity sheets**: YAML frontmatter (`id`, `type`, `name`, `aliases`,
  `provenance`, then the type's fields) and free Markdown prose below.
- **Entity types**: TOML with `name`, `plural` (the sheets' folder) and
  `[[field]]` entries: `key`, `kind` (`text`, `longtext`, `number`, `enum`,
  `list`, `ref`, `date`), `options` (enum), `to` (ref: the type it points
  to), `multiple` (ref: a list of ids), `help`.
- Entity **names and `aliases` are linked automatically** wherever they
  appear in the manuscript, so list every name the text uses for an entity
  in `aliases`; `list_mentions` relies on them.
- **Annotations**: one JSON object per line, anchored to an exact quote of
  the prose.

## Common tasks

- **Build the bible from the manuscript.** `list_structure`, then
  `read_scene` each scene in reading order and `upsert_entity` the
  characters, locations, items, factions and concepts it introduces, with
  their aliases and a short summary. Check `list_entities` and `search`
  first to avoid duplicates.
- **Keep the bible up to date** after the writer revises: re-read the
  changed scenes; update `agent` records, and propose changes to `human`
  and `confirmed` ones with a note.
- **Comment and suggest.** `read_scene` with numbered paragraphs, then
  `add_annotation` with an exact `quote` (and `paragraph` when the quote
  occurs more than once). Check `list_annotations` first to avoid repeats;
  `resolve_annotation` withdraws your own.
- **New kinds of entity.** `list_entity_types` first; `upsert_entity_type`
  creates a type (a change to an existing type is a proposal).
<!-- longhand:end -->
