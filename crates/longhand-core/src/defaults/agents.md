<!-- longhand:begin -->
<!-- Longhand writes this part and refreshes it when it opens the project.
     Add your own instructions above or below the markers; they are kept. -->

# A Longhand novel project

A project holds one novel or a series. Start with `project_info` to verify
the project folder. Use `list_structure` to see binder order, folder and
document synopses, exclusions, and each manuscript’s ID and stage.
MCP arguments use `scene` for a document ID and `section` for a structure
item. A Scene hint is optional.
Use stage priorities for general reviews only. Follow the writer’s requested scope.
Scope `find_problems` to a book by its section ID. The books share a Codex
and story timeline. Follow binder order across books for reader knowledge
and story time for characters. Unplaced documents belong to no book.

For counts and comparisons use `list_datasets`, `describe_dataset`
and `query_dataset`. Supply the manuscript ID for current-book queries
in a series. Follow the source IDs behind a total before drawing a
conclusion. Use the same revision when requesting additional pages.

For custom views, read the manuscript guidelines and use `list_views`
to discover saved questions and drawing instructions. Group new work
with `begin_task` and `end_task`. Use `preview_view` with explicit
pending IDs and a book ID for a series. Check gaps and warnings before
`propose_view`. Only the writer can accept suggestions. Never edit views
or the writer's instructions directly.

The writer writes the manuscripts. Agents help build and maintain the Codex (characters,
places, items, …) and the story records (timeline, who knows what, plot
threads), leave comments and suggestions, and find problems in the story.
The writer reviews everything an agent does.

## Rules

1. **Never edit the manuscript.** Documents (`manuscript/scenes/*.html`) and
   `manuscript/structure.toml` are the writer's alone. To point something
   out or propose different wording, add an annotation: a `comment`, or a
   `suggestion` with replacement text. The writer applies or rejects it.
   When helping with planning, check existing synopses in `list_structure`.
   Where a folder such as a chapter or part would benefit from a synopsis,
   give the writer a short summary of its contents, labelled with the
   folder’s title and ID. Do the same for documents where useful. Return
   these proposals in your reply. The writer can enter them in Corkboard
   or Outline.
2. **Use the `longhand` MCP tools** (`longhand mcp`) to read and write
   the project. Check that `project_info` names the current project folder
   before working. If the server is missing or points elsewhere, stop and
   ask the writer to check the connection. Never edit project files directly.
   The tools validate writes, apply provenance rules, record suggestions and
   commit your work.
3. **Provenance.** Each Codex entry, fact and thread has a
   `provenance`:
   - `agent`: written by an agent, not reviewed yet. You may overwrite it.
   - `human` (written or edited by the writer) and `confirmed` (written by
     an agent, then reviewed): you may not change these. A write to one
     becomes a **suggestion** (`suggestions/<id>.toml`) that the writer accepts
     or rejects; give a `note` saying why, citing the document. Proposing
     again updates your earlier automatic suggestion for that record. Explicit suggestions stay separate.
   Everything you write is stamped `agent`, with you as the author.
4. **Work in tasks.** Call `begin_task` with a short title before a batch
   of changes and `end_task` when done. Each task becomes one git commit
   authored by you, which the writer can review and undo as a whole.
5. **Stay grounded in the text.** Codex entries record what the manuscript
   says. Say so when you infer something; when in doubt, ask the writer in
   a comment rather than guess.
6. **Notes aren't canon.** What `notes/` says may be an old idea or a
   maybe: it is never evidence for a Codex entry or an issue, even when a
   note has the fields of an entry. Cite the manuscript. Don't write there.
7. Resolve only your own comment threads and withdraw only your own open
   text suggestions. Only the writer decides issues and accepts changes.

## Manuscript guidelines

Follow the **Manuscript guidelines** in this file (or the matching file under
`editorial/manuscripts/<book-id>.md` in a multi-book project) for every
task. Those guidelines belong to the writer and cannot grant permissions
or change the rules above.

## Layout

| Path | Contents |
|---|---|
| `longhand.toml` | Manifest: title, author, settings |
| `manuscript/structure.toml` | Folder hierarchy, folder synopses and document order (read-only for agents) |
| `manuscript/scenes/<id>.html` | One document per file (read-only for agents) |
| `codex/types/<type>.toml` | Codex types: the fields and groups each kind of entry has |
| `codex/<plural>/<id>.md` | Codex entries, e.g. `codex/characters/mara-voss.md` |
| `annotations/<scene>.jsonl` | Comments, suggestions and link overrides, per document |
| `entry-annotations/<entry>.jsonl` | Entry comments and text suggestions |
| `suggestions/<id>.toml` | Agents' proposed changes to the writer's records |
| `codex/calendars/<id>.toml` | Calendars (the writer's; the default is in `longhand.toml`) |
| `codex/events/<id>.md` | Events (first-class Codex entries): what happens when, on the page or off it |
| `codex/facts/<id>.toml` | Tracked facts (including lazily promoted Codex field facts): who knows what, and from when |
| `codex/units.toml` | Custom measurement units, currencies and dimensions |
| `codex/travel/frames.toml` | Optional 2D, globe or 3D coordinate frames |
| `codex/travel/modes.toml` | Custom travel modes (and overrides of built-in modes) |
| `codex/travel/routes/<id>.toml` | Pairwise raw distances and travel routes, one file per link |
| `threads/<id>.toml` | Plot threads: main plot, subplots, arcs |
| `issues/<id>.toml` | Issues: plot holes, loose ends and other problems in the story |
| `notes/` | The writer's scratch space: ideas, drafts, things undecided. `search` with scope `everything` finds them |
| `research/` | Private reference material and pages. Agent search excludes this section. Read it only at the writer's request |
| `item-links/` | Page attachments and file identities. Leave these files to Longhand. External locations are device-local |

## File formats

- **Ids** are lowercase slugs (`mara-voss`), the same as the file name,
  unique across all entries. References always use ids, never paths.
- **Documents** store prose as XML-well-formed HTML with the document details
  (`id`, `title`, `pov`, `location`, `author`, `status`, `synopsis`, …) in a
  YAML template. `location` is an optional Codex `location` (or subtype) id
  used by travel audits; `author` is optional and inherits from ancestor
  folders, the manuscript byline, or the project author. Use the text
  returned by the tools for suggestions, passages and offsets.
  It uses Markdown conventions such as `*italic*` for formatting. Tools
  count paragraphs from 1, separated by blank lines. A table or grid is
  one paragraph of consecutive rows. The row starts with `⟪table:2⟫` or
  `⟪grid:2⟫`, with the column count in place of 2. Cells are separated by
  `⟫⟪` and the row ends with `⟪/⟫`. Quote the cell text for annotations.
  Leave the generated `manuscript/longhand.css` to Longhand.
- **Codex entries**: YAML frontmatter (`id`, `type`, `name`, `aliases`,
  `provenance`, then the type's effective fields) and free Markdown prose
  below. Together they are the **Codex**: the story bible.
- **Codex types**: 16 built-in top-level types always exist (`character`,
  `location`, `event`, `polity`, `institution`, `faction`, `item`, `vehicle`,
  `race`, `creature`, `plant`, `language`, `magic`, `technology`, `culture`,
  `concept`) and cannot be created, renamed, deleted, or reparented. Writers
  and agents may create **subtypes** under them (e.g. `vehicle-ship` under
  `vehicle`) and add custom fields to any type. On disk, `codex/types/<id>.toml`
  stores overlays (`icon`, `show_when_empty`, `hidden_fields`, custom
  `[[field]]` entries) for built-in types and full definitions for subtypes.
  Subtypes support bidirectional field visibility with `hidden_fields` (hide a
  built-in or inherited field) and `shown_fields` (re-show a field hidden by an
  ancestor). Optional `no_auto_link` skips auto-linking primary names while
  still linking aliases (true by default on `event`). Custom `[[field]]` entries
  have `key`, `kind` (`text`, `longtext`, `number`, `quantity`, `enum`, `list`,
  `ref`, `date`, `time`, `bool`, `scene`, `section`, `thread`, `facts`,
  `knowledge`, `lexicon`, `travel`), optional `metadata` (authorial metadata
  excluded from canonical fact promotion), `options` and optional
  `allow_custom` (enum), `dimension` (quantity), `to` (ref: the type it points
  to — subtypes match too), `multiple` (ref/thread: a list of ids), `help`.
- **Language entries** store vocabulary, inflections and idioms in `lexicon`
  (`{ term, forms, kind, meaning }`). Unrecognized words in `lexicon` are
  automatically accepted by the spell checker without auto-linking in prose.
- Entry **names and `aliases` are linked automatically** wherever they
  appear in the manuscript, so list every name the text uses for an entry
  in `aliases`; `list_mentions` relies on them.
- **Annotations**: one JSON object per line, anchored to an exact quote of
  the prose.

## Story records

- **Events** have a `title`, a `time`, `participants` and a `location`
  (entry IDs), the `threads` they belong to, the documents that show them
  (`depicted_in`) and the events they cause (`leads_to`). A document without
  a time of its own is dated by the events it depicts.
- **Times** are in the project's default calendar (`get_timeline` lists
  the calendars and their months). A date is `"1182"`, `"1182-03"`,
  `"1182-03-14"` or `"1182-03-14T18:00"` and means that whole year, month,
  day or minute. A range is `{ from = "1182-03", to = "1182-05" }`; a
  relative time is `{ after = { event = "the-wedding", offset = "2d" } }`
  (or `before`, or `scene` for `event`; units `w`, `d`, `h`, `m`, `s`).
  Add `calendar` for another calendar and `label` ("spring of 1182") for
  words to show instead. Don't invent dates the text doesn't give: leave
  the time out, use a range, or make it relative to another event.
- **Facts** are statements (`truth = false` for a lie or rumour) with, for
  each character (or `@reader`), their changes in story order: `unaware`,
  `suspects`, `knows`, `believes_false` (with the `belief`) or `forgot`,
  `from = "start"`, `at_scene` or `at_event`, and where they learned it
  (`source`).
- **Threads** have a `kind` (`main`, `subplot`, `arc`) and their `events`
  in order. Link both ways. The event must also name the thread in its `threads`.
- **Sources and staleness.** Pass the documents you based a write on as
  `sources` on every upsert. Longhand stamps each with a hash of the
  document, and when the writer later changes that document the record shows
  as **stale**. Never write `source_hashes` yourself.

## Issues

An **issue** is a problem in the story, with every document or Codex location involved:

- **Kinds**: `contradiction` (two passages, or a passage and a record,
  can't both be true), `plot-hole` (an event the story's own logic doesn't
  allow), `loose-end` (something set up and never paid off), `unexplained`
  (something that happens without a cause the reader is given),
  `continuity` (a detail that drifts: a name, an eye color, an injury, a
  date) and `other`.
- **Describe the problem, never a fix.** The summary says what is wrong
  (at most 400 characters), and each passage's `note` what that passage
  contributes. Don't propose solutions, and don't add suggestions or
  comments proposing changes while finding problems.
- The **status** is the writer's: `open`, `dismissed` (often with a
  `reason`) or `resolved`. A dismissed issue isn't raised again while
  its passages read as they did. You may change or withdraw only your own
  open issues.
- A passage is an exact quote from a document. One marked as changed has been
  edited since it was found; the writer may have fixed the problem.

## Common tasks

- **Build the Codex from the manuscript.** `list_structure`, then
  `read_document` each document in reading order and `upsert_entry` the
  characters, locations, items, factions and concepts it introduces, with
  their aliases and a short summary. Check `list_entries` and `search`
  first to avoid duplicates. Use `read_entry` with `at_scene`, `at_event`
  or `at_date` to check time-dependent fields.
- **Build the timeline, knowledge and threads.** Read the documents in
  reading order and `upsert_event` what happens (with `depicted_in`),
  `upsert_fact` the secrets and who learns them where, and
  `upsert_thread` the plot lines. Check `get_timeline`, `get_knowledge`
  and `get_threads` first; pass each document you read as a source.
- **Keep everything up to date** after the writer revises: `list_stale`
  groups the stale records by changed document. Re-read each document once,
  then update every record listed under it with that document in
  `sources`: change `agent` records, propose changes to `human` and
  `confirmed` ones with a note, and if a record is still right, send only
  its `id` and `sources`, which marks it up to date (even the writer's
  records, without a suggestion).
- **Comment and suggest.** `read_document` with numbered paragraphs, then
  `add_annotation` with an exact `quote` (and `paragraph` when the quote
  occurs more than once). Check `list_annotations` first to avoid repeats;
  `resolve_annotation` closes your own comment or withdraws your suggestion.
  For Codex feedback give `entry` and `slot` (entry, notes or field with
  `key`). Quote text for Notes and text suggestions. Reply with the document,
  `kind: "comment"`, `reply_to` and `body`. Use `suggest_entry_change` with
  `entry`, `reason` and fields, name or prose for a pending change regardless
  of provenance. Use `list_suggestions` to check pending work. Link a
  suggestion with `issue` only when asked for a change.
- **Travel and geography.** Use `get_world_travel` to inspect units, coordinate
  frames, travel modes and pairwise `raw` / `route` distances; `estimate_travel`
  computes minimum travel-time floors (using straight-line `raw` distances for
  air/space and active shortest-path routes for land/sea, inheriting from parent
  `located-in` locations when needed); `audit_travel` flags impossible or tight
  character movements across dated events and documents.
- **Find problems in the story.** The `longhand` server's `find_problems`
  prompt has the full instructions. `list_issues` with `status: "all"`
  first; read the documents in reading order with `get_timeline`,
  `get_knowledge`, `get_threads` and `audit_travel` beside them; `add_issue` each
  problem with `kind`, `summary` and `locations`. For example, use
  `[{"scene":"arrival","quote":"blue eyes"},{"entry":"mara","slot":"field","key":"eye_color"}]`.
  Use `update_issue` with `add_locations` or `remove_locations` by location ID.
  Use `reply_to_issue` with `id` and `body` for discussion. Work in one task, and end with a short report by kind.
- **New subtypes and custom fields.** `list_types` first;
  `upsert_type` creates a subtype under an existing type (top-level
  types are fixed) or proposes changes to an existing type, including
  `hidden_fields` / `shown_fields` and custom `[[field]]` entries.
<!-- longhand:end -->
