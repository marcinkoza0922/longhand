# Agents in the app (milestone 6)

- **Tools:** `get_timeline`, `get_knowledge`, `get_threads`,
  `upsert_event`, `upsert_fact`, `upsert_thread`, `list_stale`; and
  `sources` on `upsert_entity`.
- `get_timeline` lists events and dated scenes in story order (or
  `order: "reading"`), each with its date as displayed and as stored, id,
  title, participants, threads, `depicted_in`, provenance and whether it
  is stale; then undated items and times that didn't resolve; and the
  calendars (the default first; with `calendars: true`, each one in full
  as TOML). `thread` and `who` (a participant or POV) narrow it; `id`
  shows one event in full, as TOML, with its open proposals.
- `get_knowledge` lists facts (statement, truth, provenance) with each
  character's changes; `at_scene` gives everyone's state as of that scene
  instead; `fact` and `who` narrow it.
- `get_threads` lists threads with their members in order (events, and
  the scenes depicting them), and `leads_to` links between threads; `id`
  shows one in full.
- `upsert_event` (`id`, `title`, `time`, `summary`, `participants`,
  `location`, `threads`, `depicted_in`, `leads_to`), `upsert_thread`
  (`id`, `title`, `kind`, `color`, `summary`, `events`) and `upsert_fact`
  (`id`, `statement`, `truth`, `states`) merge like `upsert_entity`: a key
  given replaces that value, `null` removes it, others stay; `id` is made
  from the title (statement) when creating, with the same duplicate
  check. `states` maps `who` to that character's complete list of
  changes (`null` removes the character). References must exist (ids of
  entities, scenes, events, threads, calendars), times must parse and
  resolve, states and kinds must be known; the error lists what's
  allowed. All take `sources` and `note`.
- `list_stale` lists stale records, grouped by the scene that changed (or
  was deleted), so an agent can re-read each scene once and pass it as a
  source when updating the records.
- `project_info` counts events, facts, threads and stale records;
  `read_entity` and `list_entities` say which are stale. `AGENTS.md`
  explains the story records, times and the staleness loop.
- Settled while building it:
  - **Dates in results** show as the default calendar formats them; a
    `label` comes first with those dates in brackets ("the summer of
    1157 (Highsun – Reaping 1157 AC)"), and a time stored in another
    calendar adds it (`[in `gregorian`: 1 January 1985]`). The stored
    form is the TOML of the record, `time = { … }` on one line. Story
    order shows the gap from the previous dated item ("3 hours later").
  - `get_timeline`: `who` keeps events it takes part in and scenes from
    its POV; `thread` keeps the thread's members and the scenes that
    belong to it. In reading order each event follows the first scene
    that depicts it; events no placed scene depicts and unplaced scenes
    are listed after, apart. `id` is for events only (a scene's id is
    refused, pointing to `read_scene`).
  - `get_knowledge` without `at_scene` marks changes that can't be
    placed in reading order; `at_scene` needs a placed scene. A false
    fact is shown as such.
  - `get_threads`' links between threads are `leads_to` links whose two
    events don't belong to the same threads.
  - **Sources.** A source that is neither an existing scene nor already
    among the record's sources is refused (a typo, not a deleted scene).
    The result says which sources were stamped or dropped and, if the
    record is still stale, from which scenes. An event write also shows
    the event's time as resolved.
  - **Commit lines.** A write that changes only source hashes is
    "Updated the sources of <kind> <id>" (any provenance); one that only
    withdraws the agent's proposal (taking its changes back) is "Withdrew
    proposal <p> for <kind> <id>", and the result says so.
  - `list_stale` lists scenes in reading order (deleted and unplaced ones
    after), each record under every scene that makes it stale, with the
    tool that updates it.
  - Schemas: values that `null` removes have `null` among their JSON
    Schema types (`["string", "null"]`), so a client that checks
    arguments lets it through.
