# Record sheets

**Record sheets.** An event, fact or thread opens as a form, saved
after a pause like a sheet, with a header giving its provenance, and,
if stale, the scenes that changed and **Mark up to date**. Editing an
`agent` record makes it `human`. Event: title, time (typed as text, with
the resolved date beside it or what's wrong), summary, participants,
location, threads, depicted in, leads to. Thread: title, kind, color,
summary, its events in order (move up and down, add, remove) and the
members that only name it. Fact: statement, truth, and per character
their changes (state, anchor — start, a scene or an event — belief,
source), with add and remove. References are picked with the fuzzy
picker. A **calendar** opens as its TOML text in the code editor, with
what's wrong or a preview (months, days, a year's length, today's tick
0 date) beside it; it is saved only while it is valid.

Settled while building it (record sheets, calendar editor, commands):

- **Record sheet layout**, like an entity sheet: the title (a fact's
  statement) large, then kind · id · file · provenance badge, then, if
  stale, a box with the changed scenes (each opens the scene) and **Mark
  up to date** (`StoryEvent::MarkUpToDate`, the workspace's
  `mark_up_to_date`). An empty title keeps the last one. Reference fields
  are chips (click opens, × removes) and **Add…** opens the fuzzy picker
  of what isn't there yet (an event can't lead to itself; Location's
  picker has None). Keys Longhand doesn't know, in the record and in its
  time, survive every edit.
- **Event time**: the field holds `time_text::format` of the stored time;
  under it the resolved date in the default calendar (the time's own
  calendar in brackets when it's another), or what's wrong: a text that
  doesn't parse is shown and not applied; one that parses but doesn't
  resolve (no such month, an unknown event, relative to itself) is
  applied and says why, as the timeline would.
- **Thread sheet**: Kind and Color are choices (Color: Automatic or Color
  1–8, with a swatch; an unknown value is kept and offered). Events is a
  numbered list with each event's date; ↑/↓/× per row, and from the
  keyboard: Tab to a row, `Alt+Up`/`Alt+Down` (`Alt+k`/`Alt+j` in Helix
  and Vim) move it, `Delete` (`x`) removes it. **Also in it** lists the
  events that name the thread but aren't in its order (read-only), each
  with + to put it in the order.
- **Fact sheet**: Truth (checkbox), then **Who knows**: per character
  (or the reader) their changes, each a row with a left border in the
  state's color: the state (icon and word), the anchor as a button (the
  picker of From the start, the scenes and the events), ×, then belief and
  source (typed, or **Entry…** picks one). **Change…** adds a change
  (Knows, then asks where); **Add character…** adds someone as Unaware
  from the start. A person's only change can't be removed (remove the
  person instead). What the form doesn't show (a change's `note`) stays.
- **Sheet keys** (`RecordSheet` context): Tab/Shift-Tab between controls,
  `Ctrl+Alt+F` to the first field, Escape leaves a field for the sheet,
  and from the sheet goes to the binder.
- **Calendar editor**: the TOML in the code editor (line numbers, soft
  wrap), saved as typed (comments kept) after a pause, only while
  `Calendar::parse` accepts it; meanwhile the header says it isn't saved.
  Beside it: **What's wrong** (the line and message; `F8` puts the cursor
  there) or **Months** (with leap days), **Year** (length, the leap rule
  in words, the day's hours), **Week**, and **On the time line** (the
  default calendar's day 0 in this one, or this one's 1-01-01 in the
  default; for the default, each other calendar's 1-01-01). The built-in
  Gregorian opens read-only with a note on how to replace it.
  The visual form puts help below each value so help text cannot squeeze
  an input. When a pane cannot fit both columns, the converter and summary
  move below the editor. Each region scrolls independently in either mode.
- **Commands** on events, facts, threads and calendars: New… asks for
  the title (statement, name), creates, opens and focuses the form (a new
  calendar is twelve months of 30 days); **Rename…** focuses the title of
  an open sheet, else asks; renaming a custom calendar rewrites only its
  `name` (built-in real-world calendars can't be renamed); **Change ID…** rewrites the references (`change_record_id`,
  `change_calendar_id`) and reopens what's open; **Delete…** says how
  many references are left (`story_references_to`), commits first, and
  for the default calendar says the default falls back to Gregorian;
  **Approve agent item** (the palette's name for `MarkConfirmed`, for entities
  too) confirms an `agent` record. The binder's context menu has them on
  each story record and group.
