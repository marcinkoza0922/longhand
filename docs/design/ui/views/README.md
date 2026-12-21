# Views

- **Corkboard**, **Outline** and **Continuous draft**: the manuscript as cards that can be
  rearranged, as a table that can be sorted and edited, and as one editable page
  ([The Manuscript document](manuscript.md), milestone 21).
- **Timeline**: story order or reading order, swimlanes by POV or thread,
  fuzzy dates drawn as ranges.
- **Knowledge matrix**: characters × facts, with a scrubber for story or
  reading position.
- **Graphs**: threads, and relationships between entities.

**In the app (milestone 6).** The timeline, the knowledge matrix and the
thread graph open in the editor area, like scenes and sheets, and so do
events, facts, threads and calendars.

- **Binder.** After the Codex, one **Story Tools** row opens the
  [views](story-switcher.md). Its groups hold events, facts, threads and
  findings. Calendars belong to the [Codex](../../sections/codex.md#calendars).
  Stale records are marked. Commands: open each
  view; new event, fact, thread, calendar; rename, change id and delete,
  as for entities; Mark reviewed (`agent` → `confirmed`) and Mark up to
  date. Each view is a palette command with a key: Standard
  `Ctrl+Alt+V` then `T` (timeline), `K` (knowledge), `G` (threads), `F`
  (findings) or `P` (progress), or `V` for the dropdown; `leader v` and the
  same letters in Helix and Vim. (Single
  chords such as `Ctrl+Alt+T` and `Ctrl+Alt+L` are taken by desktops.)
- **Record sheets**, the **timeline view**, the **knowledge matrix** and the **thread
  graph**: see [Record sheets](record-sheets.md), [Timeline view](timeline.md),
  [Knowledge matrix](knowledge-matrix.md) and [Thread graph](thread-graph.md).
- **Inspector.** For a scene: its time (editable, with the resolved
  date), its threads (editable), the events it depicts, and the records
  based on it (with stale ones marked). [Story continuity](../../improvements/story-continuity.md)
  adds the POV and reader at this scene and a review of changed sources.
  For an event, fact or thread:
  what refers to it.
- **Project review** includes a **Stale** section after the notes: each stale record
  with the scenes that changed; activating one opens it.
- The open view and its modes (order, lanes, scrubber position) are kept
  in UI state.

## Times as text

Wherever a time is typed (a scene's in the inspector or the outline, an
event's sheet), it is one line, read and written by `crate::story::time_text`:

- `1182-01-14T18:00`, `1182-01`, `1182`: `at`.
- `1157-05 to 1157-07`: `from` and `to`.
- Either **as the app shows it** (milestone 21): `14 Thaw 1182 AC, 18:00`,
  `3 – 5 Thaw 1182`. Every date the app writes can be read back, and more:
  no era, any case, the start of a month's name, `Thaw 14, 1182`, `to` or a
  hyphen for the dash. A month needs its year. The months are those of the
  calendar named with `in`, else of the novel's; if only another calendar
  has them, the time is in that one.
- `after the-wedding + 2d`, `before the-letter - 1d 6h`: relative; the
  offset is optional, and its sign decides (`after x - 2d` is `before x
  2d`). A bare id is a scene's if a scene has it, else an event's;
  `event:<id>` or `scene:<id>` says which, and is how `format` writes an
  id that would otherwise be read as the other.
- Then optionally `in <calendar id>`, and a label in double quotes:
  `1182-03 to 1182-05 in calder "spring of 1182"`.
- Empty means no time. What doesn't parse is shown under the field and
  not applied; keys Longhand doesn't know survive an edit.

What is stored is always the first form, so files didn't change, and it is
what the field shows when it is next loaded. While it is typed, the field
keeps the writer's words.

### Choosing a date

A button beside the field opens a panel (milestone 21) for those who would
rather not learn the forms above: **On a date** (year, month, day, hour, with
the calendar's own months and their days), **Between** two, or **After or
before** an event or a scene, found by name, by so many weeks, days, hours
and minutes. It shows the date it comes to, and writes the same text in the
field, so there is nothing it does that typing can't.

- Required fields (`Year`, and `This` for relative dates) are marked with `*`;
  attempting to save without filling them in shows a validation error. A month
  or day that isn't known can be left out.
- A calendar dropdown is shown only when the project defines more than one
  calendar (or when an existing stored date already names a different calendar);
  otherwise date fields default to the project's sole calendar, or Gregorian if
  no calendar has been added.
- It is in the scene's form, the event's sheet and a Codex entry's date
  fields, which have only On a date. The outline's cells are typed.
- A label and a calendar the time had are kept.
- An event or a scene without a date can be chosen, since it may get one
  later; the panel says so.

A **Codex date field** shows a calendar selector beside the input only when the
project has more than one calendar (defaulting to the sole project calendar, or
Gregorian when none has been added), reads the same dates, and shows the
resolved date under it. It isn't refused if it isn't one, since "after the war"
is an answer too.

`crates/longhand/src/date_panel.rs`, opened by `workspace/date_panel.rs`.
Reading dates is `longhand-core`'s (`story/calendar/reading.rs`), tested
against what the app writes.

## As built

Settled while building it (inspector, binder, Project review, staleness):

- **Inspector subject.** The open document; with a story view open, the
  item selected in it (`StoryEvent::Selected`), kept in the workspace and
  cleared when another document opens. A scene selected in a view is
  edited in the inspector like the open one (its edits are saved with the
  next save, before the selection moves on). An event, fact or thread
  shows a header (kind, provenance), **Stale** if it is (the changed
  scenes as links, deleted ones as text, and Mark up to date),
  **Details** (event: when, participants, location, threads, shown in,
  leads to, summary; fact: truth, each character with their last state;
  thread: kind, members in thread order, summary) and **Referenced by**
  (`story_references_to`, each row "kind · field": "event · leads to").
  An entity adds Stale above its sections, and its story references after
  the others. Long values wrap in the panel's width rather than being cut
  off (milestone 7): detail values (a long resolved time, a long name in a
  list of links), the subject's title, the names in link rows ("Referenced
  by", Stale, Mentioned in), whose trailing note keeps at most half the
  row, and the facts' chapter. Section titles and the annotation cards'
  excerpts stay on one line.
- **A scene's story** in the inspector: Time (the text, and under it the
  resolved date in the default calendar, with the time's own calendar in
  brackets when it's another; "from the events it shows" when it has no
  time of its own; or why it doesn't resolve), Threads (a chip per thread
  that opens it or takes the scene out, Add… with the fuzzy picker, and
  the threads its events put it in), then **Events shown** and **Based on
  this scene** (records whose `source_hashes` name it, stale ones marked
  with a dot and "stale"), each only when not empty. A new time is
  resolved as soon as it's typed (against the project, before it is
  saved); scene edits are saved after a pause and then `story_changed`
  runs, so the views follow.
- **Staleness** is kept as a set in the workspace, recomputed after a
  scene's prose is saved, after story, Codex, structure and outside
  changes, and after Mark up to date; only when the set differs do the
  binder's marks, the inspector, Project review and the open entity sheet
  change. The binder isn't rebuilt for it: a stale record's row shows
  "● stale" (the word, so color isn't the only sign), and a collapsed
  group "● N stale".
- **Mark up to date** applies to the binder's selection if it's a record
  or an entity, else to what the inspector shows; the inspector's and the
  entity sheet's buttons name their record. The open document is saved
  first; a record that isn't stale is said to be up to date. Saving an
  entity sheet keeps the project's `source_hashes`, not the sheet's copy
  (the writer's edits don't touch them).
- **Entity sheet header**: "● Scenes changed since this was written: …"
  and a Mark up to date button, under the type and provenance.
- **Stale** in **Project review** comes after the notes: a row per stale
  record (name, kind, “Source scenes · …”), entities first, then events,
  facts and threads, each by id; the detail lists the scenes, changed or
  deleted. Activating a row opens the record with the keyboard left in
  Project review (as for a proposal); `F7`/`]r` opens it with the keyboard in it
  (as for a note).
- **Binder**: events in story order (`Project::timeline().story`): dated
  ones by time, then the undated in reading order, then those no scene
  shows, by title.

## Parts

- [The Manuscript document](manuscript.md): the corkboard, the outline and Continuous draft (milestone 21).
- [Timeline view](timeline.md): story order, reading order and Both, lanes, flashbacks.
- [Knowledge matrix](knowledge-matrix.md): facts by characters, the scrubber, dramatic irony.
- [Thread graph](thread-graph.md): threads as lanes of events, `leads_to` links.
- [Record sheets](record-sheets.md): the forms for events, facts and threads, the calendar editor, and the commands on records.
- [Where the story views live](story-switcher.md) describes the Story Tools row and its dropdown of views (milestones 14 and 30).
- [Findings](findings.md): plot holes, loose ends and contradictions an agent finds, with their passages; the record, the view, the marks and the tools (milestone 14).
