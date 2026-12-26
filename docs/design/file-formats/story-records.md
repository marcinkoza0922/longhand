# Story records in the app (milestone 6)

Calendars, events, facts and threads load with the project, follow
external changes (`ExternalChanges` gains `calendars`, `events`, `facts`,
`threads`), and are edited in the app and by agents. They live in
`longhand_core::story` (`calendar`, `time`, `records`, `timeline`,
`knowledge`, `stale`). A file that doesn't parse is reported as a problem
and left alone, as for scenes and sheets; unknown keys survive a save.
Records are written by Longhand (comments in them are not kept, as for
entity types), with `time`, `source_hashes` and each fact change as
inline tables, as in the examples; calendars are the exception, saved as
the text the writer typed.

**Calendars** and **times**: see [Calendars and times](calendars-and-times.md).

**Events.** First-class Codex entries (`codex/types/event.toml`,
`codex/events/<id>.md` with YAML frontmatter and free-form Markdown prose
notes). Standard fields: `id`, `type: event`, `name`, `aliases`, `time`
(optional `FieldKind::Time`), `summary` (author metadata), `participants`
(entity refs), `location` (location ref), `threads` (`FieldKind::Thread`,
metadata), `depicted_in` (scene refs, metadata), `leads_to` (event refs),
`facts`, `provenance`, `source_hashes`. `event.toml` sets `no_auto_link = true`
so event names do not auto-link in prose while explicit `aliases` still do.

**Story order.** An event's story time is its `time`. A scene's is its
own `time`, or else the smallest span covering the events that depict it
(`depicted_in`), or else none. Items with a story time are sorted by
start, then end, then reading order (scenes) or title (events); the rest
are **undated** and come after, in reading order. Reading order is
`structure.toml`'s.

**Threads.** `threads/<id>.toml`: `id`, `title`, `kind` (`main`,
`subplot` — the default — or `arc`), `color` (`thread-1` … `thread-8`;
by default the next unused one), `summary`, `events`, `provenance`,
`source_hashes`.

- **Membership** is the union of the events whose `threads` name the
  thread and the events in its `events` list; `events` gives the order
  (listed ones first, as listed, then the other members in story order).
  So an event joins a thread by naming it, without writing the thread's
  file. A scene belongs to the threads in its `threads` field and
  those of the events it depicts.
- The thread graph's edges are consecutive members of a thread, plus
  `leads_to`, which may cross threads.

**Knowledge.** As in [Knowledge](knowledge.md), with these details:

- A change has `state` and one anchor: `from = "start"`, `at_scene` or
  `at_event`. Optional: `belief` (what they believe instead, for
  `believes_false`; or what they suspect), `source` (who or what they
  learned it from: an entity id, or free text), `note`. `truth` defaults
  to `true`. `who` is an entity id or `@reader`.
- **Positions.** The knowledge view steps through the story in reading
  order (scene by scene) or story order (dated scenes and events). A
  change at a scene takes effect *at* that scene (it shows from that
  step on); `from = "start"` before the first. In reading order, a change
  at an event happens at the first scene that depicts the event; in story
  order, a change at a scene happens at the scene's story start. A change
  that can't be placed in the current order (an event nobody depicts, an
  undated scene) is ignored there and its cell is marked. Before a
  character's first change their state is `unaware`.

**Staleness.**

- `source_hashes` maps scene ids to `"b3:"` and the first 16 hex digits
  of the BLAKE3 hash of the scene's prose (the body, not the
  frontmatter, so changing a scene's status doesn't make anything
  stale). Entities have it too (a reserved key, like `provenance`).
- A record is **stale** when a scene in its `source_hashes` has a
  different hash now, or no longer exists.
- Agents never write hashes: every upsert takes `sources` (scene ids);
  the server stamps each with the scene's current hash and keeps the
  others; naming a scene that no longer exists removes it. A write to a
  `human` or `confirmed` record that changes only its hashes is written
  directly (it changes nothing the writer wrote); any other change is a
  proposal, which carries the new hashes.
- Ordinary edits leave `source_hashes` alone. For a fact the writer can
  explicitly [track or stop tracking a scene](../improvements/story-continuity.md#reviewing-sources).
  **Mark up to
  date** (on a stale record) restamps the changed scenes and drops the
  missing ones, without changing provenance.

**Ids.** Changing an id updates every reference: a scene's in
`depicted_in`, `at_scene`, `after`/`before` and `source_hashes`; an
entity's in `participants`, `location`, `who` and `source`; an event's in
`leads_to`, thread `events`, `at_event` and `after`/`before`; a thread's
in events' and scenes' `threads`; a calendar's in every `calendar` key
and the manifest. Deleting a record leaves references in place and says
how many there are.

**Record suggestions** gain the targets `event`, `fact` and `thread`. Their diff is
fields one per row as for entities (long text by line); a fact's states
are one row per character. `provenance` and `source_hashes` are left out
of the diff.

Settled while building it:

- **Story order ties.** On the same start, end and reading position, a
  scene comes before an event (as in reading order), then by title, then
  id. Items with no reading position (unplaced scenes, events no placed
  scene depicts) come after those with one on a tie. An event's reading
  position is its earliest depicting scene in reading order, not the
  first it lists.
- **Undated items** are sorted by reading position (an event right after
  the scene that first depicts it), then unplaced scenes by title, then
  events no placed scene depicts by title. A time that doesn't resolve
  makes its item undated.
- **Scene times.** A scene whose own `time` doesn't resolve stays
  unresolved; it doesn't fall back to its events. Undated or unresolved
  depicting events are left out of the hull. A scene's time depends on
  its depicting events for cycle finding, so an event `after` the scene
  that depicts it (when the scene has no `time`) is a cycle.
- **Knowledge.** A change with no anchor, or more than one, can't be
  placed (it counts in `unplaced`). If a fact lists a character in two
  `[[state]]` tables, the first counts.
- **Writing records.** Keys in the order of the format above, unknown
  keys after the known ones; a character's changes one per line when
  there is more than one. A record file counts as changed on disk (for
  the writer's save) when its value differs from what was last read;
  reformatting isn't a conflict. Calendar files, kept as typed, compare
  as text, in `refresh` too; saving a calendar has no on-disk check.
- **New threads** get the first color no thread has (round again once
  all eight are used), from the app and from agents unless they give one.
- **Ids.** Every file a change touches is checked before any is written.
  `change_record_id` and `change_calendar_id` return how many other files
  changed; `change_entity_id` counts story references with the others. A
  fact's `source` changes only if it is exactly the entity's id. Entity
  dates change only in the type's `date` fields stored as `{at,
  calendar}`. A calendar's `epoch` is changed in its text, the rest kept
  as typed (so `StoryReference` has a `Calendar` case). References are
  counted one per field of each thing that refers. Deleting the default
  calendar leaves `longhand.toml` naming it (a problem; Gregorian is
  used). Calendar problems go on the calendar's file, or on
  `longhand.toml` for a default that doesn't exist.
- **Agent writes.** `time` may be a string, meaning `{at = …}`. A time's
  references and calendar are checked before it is resolved, so the
  error names what's missing; a relative time to something with no time
  is refused. An event can't refer to itself (`leads_to`, `time`).
  States, kinds and colors are matched ignoring case (states also with
  spaces or hyphens for underscores: "believes false"); `null` or an
  empty list removes a character from a fact. **Only hashes** is judged
  against the record as it is, after building on the agent's open
  proposal: if nothing the writer sees would change, that proposal is
  withdrawn and the new hashes are written in place. Entities likewise.
- **Diffs.** A fact's state rows are keyed by `who` and read like
  "unaware from the start; knows at scene the-letter (source: …)"; the
  long text is `summary`.
