# Views

- **Corkboard**: scene cards (synopsis, POV, status, thread colors) that can
  be rearranged; this edits `structure.toml`.
- **Outline**: a table of scenes with sortable and editable metadata columns.
- **Timeline**: story order or reading order, swimlanes by POV or thread,
  fuzzy dates drawn as ranges.
- **Knowledge matrix**: characters × facts, with a scrubber for story or
  reading position.
- **Graphs**: threads, and relationships between entities.

The outline and corkboard are views of the manuscript structure, so planning
first and discovery writing use the same data.

**In the app (milestone 6).** The timeline, the knowledge matrix and the
thread graph open in the editor area, like scenes and sheets, and so do
events, facts, threads and calendars.

- **Binder.** (Milestone 14 gathers these under one Story row and a
  dropdown of views: [Where the story views live](story-switcher.md).)
  After the bible: **Timeline** (activating it opens the
  timeline view) with a **Calendars** group and the events in story
  order; **Knowledge** (the matrix) with the facts; **Threads** (the
  graph) with the threads. Stale records are marked. Commands: open each
  view; new event, fact, thread, calendar; rename, change id and delete,
  as for entities; Mark reviewed (`agent` → `confirmed`) and Mark up to
  date. Each view is a palette command with a key: Standard
  `Ctrl+Alt+V` then `T` (timeline), `K` (knowledge) or `G` (threads);
  `leader v t`, `leader v k`, `leader v g` in Helix and Vim. (Single
  chords such as `Ctrl+Alt+T` and `Ctrl+Alt+L` are taken by desktops.)
- **Record sheets**, the **timeline view**, the **knowledge matrix** and the **thread
  graph**: see [Record sheets](record-sheets.md), [Timeline view](timeline.md),
  [Knowledge matrix](knowledge-matrix.md) and [Thread graph](thread-graph.md).
- **Inspector.** For a scene: its time (editable, with the resolved
  date), its threads (editable), the events it depicts, and the records
  based on it (with stale ones marked). For an event, fact or thread:
  what refers to it.
- **Review** gains a **Stale** section after the notes: each stale record
  with the scenes that changed; activating one opens it.
- The open view and its modes (order, lanes, scrubber position) are kept
  in UI state.

**Times as text.** Wherever a time is typed (a scene's in the inspector,
an event's sheet), it is one line, read and written by
`crate::story::time_text` (`parse(text, is_scene)`, `format(spec, is_scene)`):

- `1182-01-14T18:00`, `1182-01`, `1182`: `at`.
- `1157-05 to 1157-07`: `from` and `to`.
- `after the-wedding + 2d`, `before the-letter - 1d 6h`: relative; the
  offset is optional, and its sign decides (`after x - 2d` is `before x
  2d`). A bare id is a scene's if a scene has it, else an event's;
  `event:<id>` or `scene:<id>` says which, and is how `format` writes an
  id that would otherwise be read as the other.
- Then optionally `in <calendar id>`, and a label in double quotes:
  `1182-03 to 1182-05 in calder "spring of 1182"`.
- Empty means no time. What doesn't parse is shown under the field and
  not applied; keys Longhand doesn't know survive an edit.

Settled while building it (inspector, binder, Review, staleness):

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
  scene's prose is saved, after story, bible, structure and outside
  changes, and after Mark up to date; only when the set differs do the
  binder's marks, the inspector, Review and the open entity sheet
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
- **Review's Stale section** comes after the notes: a row per stale
  record (name, kind, "Changed since: …"), entities first, then events,
  facts and threads, each by id; the detail lists the scenes, changed or
  deleted. Activating a row opens the record with the keyboard left in
  Review (as for a proposal); `F7`/`]r` opens it with the keyboard in it
  (as for a note).
- **Binder**: events in story order (`Project::timeline().story`): dated
  ones by time, then the undated in reading order, then those no scene
  shows, by title.

## Parts

- [Timeline view](timeline.md): story order, reading order and Both, lanes, flashbacks.
- [Knowledge matrix](knowledge-matrix.md): facts by characters, the scrubber, dramatic irony.
- [Thread graph](thread-graph.md): threads as lanes of events, `leads_to` links.
- [Record sheets](record-sheets.md): the forms for events, facts and threads, the calendar editor, and the commands on records.
- [Where the story views live](story-switcher.md): one Story document with a dropdown of views, one Story row in the binder (milestone 14).
- [Findings](findings.md): plot holes, loose ends and contradictions an agent finds, with their passages; the record, the view, the marks and the tools (milestone 14).

