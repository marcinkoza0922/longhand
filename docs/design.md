# Longhand — Design

A desktop application for writing novels, with first-class support for
delegating story-bible maintenance to AI agents.

Status: **draft**, assembled from the design interview (2026-12-13).
All interview questions are resolved. Known technical risks are listed under
[Risks](#risks).

---

## 1. Principles

1. **Clarity and usability first, aesthetics second.** Longhand should look and
   feel like a professional tool: dense, legible and predictable, closer to an
   IDE than a consumer app.
2. **Files are canonical.** Everything the writer might want to keep lives in
   plain text files in the project folder. Nothing important exists only in a
   database.
3. **Agents assist, the writer decides.** Agents can build and maintain the story
   bible, but they never change manuscript prose directly. They leave
   annotations and suggestions that the writer accepts or rejects.
4. **Everything is editable by hand.** Anything an agent generates can be viewed
   and edited in the app, and in a text editor.
5. **Keyboard-first.** Frequent actions never require the mouse. Helix- and
   Vim-style keymaps are supported across most of the app.

### Scope

- One novel per project. A shared series bible is out of scope for now.
- Linux is the primary platform; macOS may follow.
- English only for now, for spelling and grammar.

### Stack

- Rust (edition 2024).
- UI: [GPUI Kit](https://github.com/longbridge/gpui-kit), built on GPUI.
- Grammar and spelling: `harper-core`, embedded as a library (may be vendored and
  extended later).
- Version control: `gix` (pure-Rust git).
- Cache: SQLite.

---

## 2. Project layout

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
  bible/
    types/<type>.toml        # entity type templates (character, location, …)
    <type-plural>/<slug>.md  # entity sheets: frontmatter fields + free prose
  timeline/
    calendars/<slug>.toml    # calendar definitions
    events/<slug>.toml       # timeline events
  knowledge/<slug>.toml      # one file per fact, holding each character's state over time
  threads/<slug>.toml        # plotlines and subplots
  annotations/<scene>.jsonl  # comments, suggestions, link overrides, per scene
  proposals/<id>.toml        # agents' proposed changes to the writer's records
  notes/                     # free-form notes (Markdown)
  research/                  # arbitrary reference material
  stats/sessions.jsonl       # writing session history
```

### Identity and references

- Every object has a **stable slug ID**, such as `mara-voss` or `dockside`. The ID is
  the filename stem and is also stored in the file.
- Renaming an object's *title* does not change its ID. Changing the ID is an
  explicit refactor that updates every reference.
- All cross-references use IDs, never paths.
- **Ordering lives in `structure.toml`, never in filenames.** Reordering
  chapters changes one file.

```toml
# manuscript/structure.toml
[[chapter]]
id = "arrival"
title = "The Arrival"
scenes = ["dockside", "customs-house", "first-night"]

[[chapter]]
id = "the-admiralty"
title = "The Admiralty"
scenes = ["summons", "audience"]
```

Parts (groups of chapters) are an optional extra level.

### Outside the project (XDG)

| What | Where | Notes |
|---|---|---|
| App config, keymaps, themes | `~/.config/longhand/` | TOML |
| Cache (search index, analysis cache) | `~/.cache/longhand/<project-uuid>/` | SQLite. Can be deleted at any time and is rebuilt from files |
| UI state (layout, open tabs, cursors) | `~/.local/state/longhand/<project-uuid>/` | Losing it is harmless |

The cache is keyed by the manifest's UUID, so moving the folder doesn't
invalidate it.

---

## 3. File formats

### Scenes

Markdown body with a YAML frontmatter block. YAML is the convention most
Markdown tools (Obsidian, Pandoc, static site generators) understand. All other
Longhand files are TOML.

```markdown
---
id: dockside
title: Dockside
pov: mara-voss
status: draft            # idea | outline | draft | revised | final
synopsis: Mara arrives in Port Calder and is met by no one.
threads: [the-inheritance, smuggling-ring]
time: { at: "1182-03-14T18:00", calendar: calder }
goal_words: 2500
---

The ship came in on the evening tide, and *nobody* was waiting.
```

#### Markdown dialect

Longhand uses a deliberately **small subset** of CommonMark. This keeps the
rendered editor view practical to build and keeps export predictable.

- Paragraphs
- *Emphasis* and **strong**
- Scene breaks (`***` on a line by itself, or `#`)
- Block quotes, used for epigraphs and letters
- Headings inside a scene (`##` and lower; `#` is reserved for chapter titles on export)
- Footnotes: `text[^1]` … `[^1]: note`, in GFM/Pandoc syntax
- Centered blocks: Pandoc fenced divs, `::: centered` … `:::`
- Small caps: Pandoc bracketed spans, `[The End]{.smallcaps}`

The syntax for centered blocks and small caps follows Pandoc, so the files
also convert correctly with Pandoc outside Longhand.

Other syntax is preserved verbatim, shown as raw text and passed through on
export.

Typographic quotes and dashes are stored as Unicode. The editor can
autocorrect as you type (`--` → `—`, straight quotes → curly quotes).

### Entity sheets

Entity types are **user-defined templates**. A new project comes with
`character`, `location`, `item`, `faction` and `concept`.

```toml
# bible/types/character.toml
name = "Character"
plural = "characters"
icon = "person"

[[field]]
key = "aliases"
kind = "list"            # text | longtext | number | enum | list | ref | date
help = "Other names the manuscript uses for this character; used for auto-linking."

[[field]]
key = "role"
kind = "enum"
options = ["protagonist", "antagonist", "supporting", "minor"]

[[field]]
key = "born"
kind = "date"

[[field]]
key = "mentor"
kind = "ref"
to = "character"         # optional: the type a reference must point to
# multiple = true        # a list of references (faction members)
```

```markdown
---
id: mara-voss
type: character
name: Mara Voss
aliases: [Mara, Miss Voss, the Voss girl]
role: protagonist
born: { at: "1158-11-02", calendar: calder }
provenance: human
---

Free-form notes, history, voice, and so on.
```

**In the app** (milestone 3), an entity sheet opens in the editor area: a
form with one control per type field (text, long text, number, a choice for
`enum`, comma-separated `list`, a picker for `ref`, the `at` of a `date`),
above the sheet's prose in the same prose editor as scenes. Fields a sheet
has but its type doesn't are kept and shown read-only. Types are edited in a
type editor (name, folder, fields), and the binder creates, renames,
re-identifies and deletes entities and types. Changing an entity's id
updates every reference to it: scene `pov` and `ref` fields of other
entities (and, once they exist, events, facts and annotations). Deleting
an entity leaves references to it in place and says how many there are.

### Timeline

**Time model.** Internally every point in story time is an absolute signed
64-bit tick count (seconds from a project epoch). Calendars only affect how
ticks are displayed and entered.

A date can be:
- **exact**: `at = "1182-03-14T18:00"`
- **fuzzy**: a range plus a precision, such as "spring of 1182" or "sometime in year 3"
- **relative**: `after = { event = "the-wedding", offset = "2d" }`, resolved
  when the timeline loads

```toml
# timeline/calendars/calder.toml
name = "Calder Reckoning"
epoch_label = "AC"
hours_per_day = 24
weekdays = ["Firstday", "Tideday", "Midweek", "Marketday", "Restday"]

[[month]]
name = "Thaw"
days = 30
# …

[leap]
every = 4
month = "Thaw"
extra_days = 1
```

A project has a **default calendar**. More calendars can be added and all of
them map to the same tick line, so conversion between them is automatic.
Astronomical cycles (moons, etc.) are a possible later extension.

```toml
# timeline/events/the-wedding.toml
id = "the-wedding"
title = "Lira and Tobin marry"
time = { at = "1181-09-01", calendar = "calder" }
participants = ["lira", "tobin"]
location = "saint-aldric"
threads = ["the-inheritance"]
depicted_in = ["the-wedding-scene"]     # scenes that show this event on the page
leads_to = ["tobin-leaves"]             # causal links, which may cross threads
provenance = "agent"
source_hashes = { the-wedding-scene = "b3:9f2c…" }
```

**Two orders.**
- *Story order* is the event time.
- *Reading order* is the scene's position in `structure.toml`.

Scenes have a story time too, either their own `time` field or the times of
the events they depict. The timeline view can lay items out on either axis and
draw the mapping between them, which shows flashbacks and non-linear
structure. **Parallel POVs** appear as swimlanes, grouped by POV character
or by thread.

### Knowledge (who knows what, when)

One file per **fact**. Each file records how every character's relationship to
that fact changes over the story.

```toml
# knowledge/admiral-is-maras-father.toml
id = "admiral-is-maras-father"
statement = "Admiral Hale is Mara's father."
truth = true
provenance = "agent"

[[state]]
who = "mara-voss"
changes = [
  { state = "unaware",       from = "start" },
  { state = "suspects",      at_scene = "audience" },
  { state = "knows",         at_scene = "the-letter" },
]

[[state]]
who = "tobin"
changes = [
  { state = "believes_false", from = "start", belief = "Mara's father died at sea.", source = "lira" },
]

[[state]]
who = "@reader"              # pseudo-character, for dramatic irony
changes = [ { state = "knows", at_scene = "prologue" } ]
```

States: `unaware`, `suspects`, `knows`, `believes_false`, `forgot`.

A change can be anchored to a scene (reading order) or an event (story time).
The knowledge views can step through the story in either order.

Every state has a **color plus an icon**; color is never the only signal.

### Threads

```toml
# threads/the-inheritance.toml
id = "the-inheritance"
title = "The Inheritance"
kind = "main"            # main | subplot | arc
color = "thread-1"       # a key in the semantic palette, not a raw color
events = ["the-wedding", "tobin-leaves", "the-letter"]   # in order
provenance = "human"
```

The thread graph is generated from `events` order plus the `leads_to` links on
events.

### Story records in the app (milestone 6)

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

**Calendars.**

```toml
# timeline/calendars/calder.toml
name = "Calder Reckoning"
epoch_label = "AC"         # written after the year: "14 Thaw 1182 AC"
hours_per_day = 24         # default 24; an hour is always 60 minutes of 60 seconds
weekdays = ["Firstday", "Tideday", "Midweek", "Marketday", "Restday"]   # optional
first_weekday = "Tideday"  # the weekday of 1-01-01; default the first
epoch = { at = "1-03-21", calendar = "gregorian" }   # optional, see below

[[month]]
name = "Thaw"
days = 30

[leap]                     # optional
every = 4                  # years divisible by 4…
except_every = 100         # …except those divisible by 100…
but_every = 400            # …but including those divisible by 400
month = "Thaw"
extra_days = 1
```

- **The tick line.** A tick is a second. Tick 0 is the start of year 1,
  month 1, day 1 in the **default calendar**: `[timeline] calendar = "<id>"`
  in `longhand.toml`, or the built-in `gregorian` if none is set. Another
  calendar's `epoch` says where its own 1-01-01 falls in some other
  calendar (resolved through it, so chains work; a cycle is a problem);
  without one, it starts at tick 0 too. The default calendar's `epoch`
  places the calendar it names instead (if that one has no epoch of its
  own), so a project in its own calendar can say how it lines up with the
  Gregorian.
- **Gregorian** (proleptic, with the 100/400 leap rule, weekdays from
  Monday on 1-01-01) is built in (`defaults/calendars/gregorian.toml`), so
  a novel set in our world needs no calendar file; a project file named
  `gregorian.toml` replaces it. New projects get no calendar files.
- Years are integers and may be 0 or negative (year 0 is the year before
  year 1). Months and days count from 1.

**Times.** Scenes (`time:` in the frontmatter), events (`time`) and
entity `date` fields share one format, a table with:

- `at = "<date>"`, where a date is `Y`, `Y-MM`, `Y-MM-DD`, `Y-MM-DDTHH:MM`
  or `Y-MM-DDTHH:MM:SS` (`Y` is one or more digits, with an optional `-`).
  It means the whole unit given: a year, a month, a day, or an instant
  for a time of day. That unit is the time's **precision**.
- or `from` and `to`, two dates: from the start of `from` to the end of
  `to` (a fuzzy time, such as "spring of 1182" = `from = "1182-03", to =
  "1182-05"`).
- or `after` / `before = { event = "<id>", offset = "2d" }` (or `scene =`
  instead of `event =`): the referenced time moved later or earlier by
  the offset, keeping its length and precision ("two days after the
  wedding" is a day if the wedding is a day). An offset is one or more
  `<n><unit>` with units `w` (7 days), `d`, `h`, `m`, `s`, such as `1d 6h`;
  a day is the time's calendar's `hours_per_day`. A missing reference or
  a cycle leaves the time unresolved, reported as a problem.
- `calendar = "<id>"`: the calendar the dates are in; default calendar if
  absent. Ignored for `after`/`before` except to size days.
- `label = "spring of 1182"`: optional text shown instead of the dates.

Every time resolves to a **span** of ticks, `[start, end)` (an instant
has `start == end`), with its precision. Dates are displayed in the
default calendar ("14 Thaw 1182 AC", "Thaw 1182 AC", "14 Thaw 1182 AC,
18:00"; a range as "Thaw – Seedfall 1182 AC"; a `label` as written), and
with the record's own calendar in brackets when that is a different one.

**Events.** `timeline/events/<id>.toml`: `id`, `title`, `time`
(optional), `summary` (optional text), `participants` (entity ids),
`location` (an entity id), `threads`, `depicted_in` (scene ids),
`leads_to` (event ids), `provenance`, `source_hashes`.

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
  file. A scene belongs to the threads in its frontmatter `threads` and
  those of the events it depicts.
- The thread graph's edges are consecutive members of a thread, plus
  `leads_to`, which may cross threads.

**Knowledge.** As above, with these details:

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
- The writer's edits in the app don't touch `source_hashes`. **Mark up to
  date** (on a stale record) restamps the changed scenes and drops the
  missing ones, without changing provenance.

**Ids.** Changing an id updates every reference: a scene's in
`depicted_in`, `at_scene`, `after`/`before` and `source_hashes`; an
entity's in `participants`, `location`, `who` and `source`; an event's in
`leads_to`, thread `events`, `at_event` and `after`/`before`; a thread's
in events' and scenes' `threads`; a calendar's in every `calendar` key
and the manifest. Deleting a record leaves references in place and says
how many there are.

**Proposals** gain the targets `event`, `fact` and `thread`. Their diff is
fields one per row as for entities (long text by line); a fact's states
are one row per character. `provenance` and `source_hashes` are left out
of the diff.

Settled while building it:

- **Dates.** Month, day, hour, minute and second may be one or two
  digits (`1182-3-4T6:05`; shown as `1182-03-04T06:05`). The shape check
  refuses month or day 0 and minutes or seconds of 60 or more; whether
  month 13 or hour 30 exists is the calendar's to say. An offset's
  amounts may be spaced or not (`1d 6h`, `1d6h`); an empty or negative
  offset is refused (use `before`).
- **Calendars.** Besides the checks listed in `Calendar::validate`, month
  and weekday names must be there and differ, and `but_every` needs
  `except_every`. Leap years before a year are counted in closed form
  (inclusion–exclusion over the rule's divisors), so any year costs the
  same. A calendar whose epoch names a missing calendar or a date that
  doesn't exist, or whose epoch chain loops, is a problem and starts at
  tick 0; calendars placed through it are placed from there, with no
  problem of their own.
- **Display.** A span is shown in the coarsest whole units both its ends
  fall on, never coarser than its precision: a month written in one
  calendar shows as the days it covers in another; a range covering a
  whole year shows as the year ("1182 AC"); a span that doesn't start and
  end at midnight shows times of day ("14 Thaw 1182 AC, 18:00 – 16 Thaw
  1182 AC, 10:00", or "…, 18:00 – 21:00" within a day). Seconds show only
  if not zero or the precision is seconds. The epoch label follows only
  the last year ("Harvest 1181 – Thaw 1182 AC"); negative years show as
  "-12".
- **Gaps.** No gap is "the same day"; under a minute "moments later";
  then whole minutes, hours and days (rounded down); under a year "about
  N months" (rounded); then "N years" (rounded). A month is the default
  calendar's average year over its number of months.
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

### Annotations

Annotations are stored **outside the scene file**, one JSONL file per scene,
in the style of the W3C Web Annotation text-quote selector.

```json
{"id":"a7f3","kind":"comment","author":"agent:claude","created":"2026-12-13T10:02:00Z",
 "anchor":{"quote":"nobody was waiting","prefix":"evening tide, and *","suffix":"*.","hint":142},
 "body":"Earlier draft had the harbourmaster here — intentional cut?","status":"open"}
{"id":"b210","kind":"suggestion","author":"harper","anchor":{…},"replacement":"its","status":"open"}
{"id":"c004","kind":"link","anchor":{…},"target":"captain-reyes"}
{"id":"c005","kind":"no-link","anchor":{…}}
```

Kinds:
- `comment`: a margin note.
- `suggestion`: carries a `replacement` and has an **Apply** button. Apply
  only works if the anchored text still matches exactly; otherwise it asks.
- `link`: a manual entity link.
- `no-link`: suppresses an automatic link.
- `revision`: a revision-pass mark (see §6).

**Re-anchoring.**
- When text is edited inside the app, annotation positions are updated exactly.
- When files change outside the app, annotations re-attach by fuzzy matching
  on the quote plus its prefix and suffix. Anything that can't be placed
  confidently goes to an **Orphaned annotations** list for manual placement.

**In the app** (milestone 4):

- Annotations belong to scenes only. A project loads every scene's
  annotations when it opens and attaches them to the prose, so `link` and
  `no-link` overrides apply in the mention index for every scene, not only
  the open one. A line that doesn't parse is reported as a problem and kept
  verbatim on save; unknown keys and kinds survive a round trip.
- Fields: `id` (short random hex, unique in its file), `kind`, `author`
  (`human` for the writer, `harper`, `agent:<name>`), `created` (RFC 3339,
  UTC), `anchor`, `body`, `replacement` (suggestions), `target` (links),
  `reply_to` and `status` (`open`, `resolved`, `applied`, `rejected`).
  `anchor.hint` is the byte offset of the quote in the prose.
- **Threads**: a reply is a `comment` with `reply_to` set to the first
  comment's id and no anchor of its own. Resolving resolves the thread.
- **Re-anchoring.** An edit before an anchored range shifts it; an edit
  inside it grows or shrinks it; an edit that removes all of it orphans
  the annotation (nothing is deleted). The stored quote, prefix, suffix and
  hint are rewritten from the prose on every save. Attaching runs in
  order: the quote at the hint, then the occurrence of the quote whose
  prefix and suffix match best, then a fuzzy match of the quote (edit
  distance at most a quarter of its length, with the prefix and suffix
  breaking ties); otherwise orphaned.
  - Edges: inserting exactly at a range's start shifts it and at its end
    leaves it alone (neither grows it); an edit overlapping one side from
    outside trims that side; replacing exactly the range's text keeps the
    annotation on the new text.
  - Away from the hint, a place must be *confident*: about two words of
    the prefix and suffix match (or all of one side, at the scene's start
    or end), or the quote is long (32 bytes or more). Otherwise a comment
    on a deleted "Mara" would jump to the next "Mara"; it is orphaned
    instead.
  - Saving new prose re-attaches the scene's annotations in memory the
    same way; the editor then saves them with their exact ranges.
- In the editor, a comment's range gets a faint background and a gutter
  icon; a suggestion shows its replacement struck-through-and-inserted on
  hover, with **Apply** and **Reject**. Annotations for the open scene are
  listed in the inspector (with the orphans, each with **Place at
  selection**) and in the annotation picker. Comments and suggestions
  hidden by `resolved`, `applied` or `rejected` are kept in the file and
  shown in the inspector under "Closed".
- The editor saves annotations with the scene: same autosave, same commit.
  Annotation-only changes (adding a comment) schedule a save too.
- **Undo.** Applying, rejecting and resolving are steps of the editor's
  undo history: an apply goes with its text edit, a reject or resolve is a
  step that changes no text. Undoing one puts the annotation's status and
  place back (an applied suggestion is open again on its original text);
  redo does it again. Adding, placing and deleting are not undo steps.
- **Deleting** a comment that has replies, or a note whose body someone
  else wrote (an agent, Harper), asks first, from every way of deleting
  (card, command, inspector). The writer's own notes go at once.
- Comments, replies and suggestions may run to several lines: in their
  dialog Enter starts a new line, Ctrl+Enter (or the button) submits and
  Escape cancels. Cards show every line; the inspector, the first.
- `link` and `no-link` are made from the editor ("Link selection to
  entity…", "Don't link here") and removed from the hover card.
- Keys: in Helix and Vim, annotation commands are a `leader c` group
  (`c` comment, `s` suggest, `r` reply, `d` resolve, `a` apply, `x`
  reject, `l` link, `n` don't link, `u` remove link, `D` delete), `]c`/`[c`
  move between them, and `leader A` opens the annotation picker (`leader a`
  is "fix diagnostic", as code actions are in Helix). In Standard they are
  `Ctrl+Alt+…` chords (`M` comment, `Shift+M` suggest, `.`/`,` next and
  previous) and `Ctrl+Shift+O` opens the picker.
- The bottom panel (Review, Diagnostics; milestone 5, §8 Layout) also
  lists agents' and Harper's open notes across all scenes, and the open
  scene's diagnostics.

### Provenance

Every derived record (entity, event, fact, thread) has a `provenance` field:

| Value | Meaning | Agent may… |
|---|---|---|
| `agent` | Generated, not reviewed | Overwrite freely |
| `human` | Written or edited by the writer | Only propose changes |
| `confirmed` | Agent-generated, then reviewed by the writer | Only propose changes |

Editing an `agent` record in the app automatically changes it to `human`.
Generated records can be **marked confirmed** with one key (`Ctrl+Alt+Enter`,
"Mark entity reviewed"). Entity sheets show their provenance in the header,
with unreviewed (`agent`) records marked.

**Staleness.** Derived records store `source_hashes` of the scenes they were
derived from. When a scene changes, the records that depend on it are flagged
**stale** in the UI. Agents can ask for the stale set and re-analyze only those
scenes.

---

## 4. Agents

### MCP server

`longhand mcp [--project PATH]` runs an MCP server over stdio. It is the same
binary as the GUI, running headless, so agents work whether or not the GUI is
open. The GUI watches the project folder and picks up changes.

Every new project generates:
- `.mcp.json`, so agents launched in the folder discover the server;
- `AGENTS.md`, which explains the project layout, the provenance rules, the
  "never edit manuscript files" rule and common tasks;
- `CLAUDE.md`, containing only `@AGENTS.md`.

**Tools (sketch).**

| Read | Write |
|---|---|
| `project_info`, `list_structure` | `upsert_entity`, `upsert_entity_type` |
| `read_scene` (prose plus metadata, with optional paragraph numbering) | `upsert_event`, `upsert_fact`, `upsert_thread` |
| `list_entities`, `read_entity` | `add_annotation` (comment, suggestion, link, no-link) |
| `search` (full text plus fuzzy) | `resolve_annotation` (only for annotations the agent wrote) |
| `get_timeline`, `get_knowledge`, `get_threads` | `begin_task` / `end_task` (groups writes into one commit) |
| `list_stale`, `list_mentions` | |

**Rules the server enforces:**
- Manuscript prose is read-only.
- Every write is validated against its schema and type templates.
- Records not marked `agent` can't be overwritten; the attempt becomes a
  proposal instead.
- Writes are atomic: write to a temp file, then rename.
- Every write is stamped `provenance = "agent"` and the author is taken from
  the MCP client's name.

### Proposals

When an agent changes a `human` or `confirmed` record, the change is stored as
a proposal. The writer reviews it as a diff in the **Review** panel and accepts
or rejects it. Manuscript suggestions show up both in the editor and in the
same panel.

**In the app** (milestone 5):

- A proposal is a file, `proposals/<id>.toml` (files are canonical, and
  proposals are versioned like everything else):

  ```toml
  id = "p-3fa2"
  author = "agent:claude"
  created = "2026-12-14T10:02:00Z"
  task = "Bible pass over chapter 3"          # optional: the task it was made in
  note = "Her eyes are grey in scene 12."     # the agent's reason, shown in Review
  target = { kind = "entity", id = "mara-voss" }   # kind: entity | entity-type
  path = "bible/characters/mara-voss.md"
  base = '''…the file as it was when proposed…'''
  proposed = '''…the whole file as the agent wants it…'''
  ```

- Proposals are only for records that exist and are `human` or `confirmed`
  (entities) or for existing entity types, which are always the writer's
  templates. Creating a record never needs one. An agent has at most one
  open proposal per record: proposing again replaces it.
- **Accept** writes `proposed` over the file (through the same checks as a
  save from the app: the id and type can't change) and deletes the
  proposal; **Reject** deletes it. The record keeps its provenance. If the
  file no longer matches `base`, Review says so, diffs against the current
  file, and Accept asks first. A proposal whose record is gone can only be
  rejected.
- The diff shows changed fields one per row and the prose line by line,
  with word-level highlights inside changed lines.

### Conflicts

If an agent changes a file that is open in the GUI with unsaved edits, the GUI
shows a merge prompt. Because agents can't write to scenes, this can only
happen with bible, timeline, knowledge and thread files.

**In the app** (milestone 5):

- The GUI watches the project folder (`notify`, recursive, `.git` and
  `target`-like noise ignored) and, about 200 ms after the last event, calls
  `Project::refresh`, which re-reads every file whose content differs from
  what Longhand last read or wrote and reports what changed
  (`ExternalChanges`). Longhand's own writes cause events but no changes.
  The MCP server calls the same `refresh` before every tool call.
- The open document, if it changed on disk: with no unsaved edits it is
  reloaded in place (cursor kept); with unsaved edits autosave stops and
  the existing conflict prompt appears (**Reload** / **Keep mine**).
- Annotations files are the one kind of file both the GUI and agents write.
  They are merged, never overwritten: `Project::set_annotations`, finding
  the file changed since it was read, merges three ways by annotation id
  (base: what was last read; ours: memory; theirs: disk). Added on either
  side are kept; changed on one side take that side; changed on both, ours
  wins; deleted on one side and unchanged on the other are deleted. The
  open scene's editor merges an external change the same way, with no
  prompt.
- Binder, inspector, entity names (links, dictionary) and the Review panel
  follow external changes.
- Settled while building it:
  - `refresh` reads only files whose stat (mtime, length, inode) changed,
    and compares content with memory: scenes and sheets as the text
    Longhand would write, annotations files with what was last read or
    written, TOML files by value (reformatting isn't a change). So any
    write that also updates memory (the app's, the agent-write helpers')
    is never an external change. Files modified within 2 s of a refresh
    are read again next time (a same-tick rewrite could keep the stat).
    Proposals aren't held in memory, so any change under `proposals/`,
    ours included, sets the flag.
  - A missing `longhand.toml` or `structure.toml` is left alone (a
    checkout in progress); the version in memory stays. A missing scene or
    sheet is removed from memory.
  - The watcher ignores reads, hidden paths (`.git/`, `.name.tmp`), any
    `target` folder and editor scratch files (`~`, `.swp`, `#…`, Vim's
    `4913`).
  - Merge details: an annotation's record (body, status…) and its place
    merge separately, so text edited around a comment doesn't count as
    changing it; its place is ours unless theirs re-anchored it and ours
    didn't. Deleted on one side and changed on the other: ours wins (and a
    comment we replied to stays). Replies to a comment the merge deleted
    go with it. When the merge adds nothing of ours, their file is left as
    written.
  - The open document deleted outside: it closes, and the status bar says
    so (and that unsaved edits were dropped, if any). An entity sheet whose
    type changed reopens if it has no unsaved edits.
  - **Keep mine** writes without the on-disk check (the project already
    holds the disk version); for a scene it saves the editor's annotations
    too (merging), for an entity type it saves the type.


### In the app (milestone 5)

- `longhand mcp [--project PATH]` runs the server; without `--project` it
  uses the current directory or the nearest folder above it that holds a
  `longhand.toml`. The server lives in `crates/longhand-mcp` (no GUI
  dependencies); the `longhand` binary hands over to it before starting
  the GUI.
- MCP over stdio, newline-delimited JSON-RPC 2.0, written by hand on
  `serde_json` (no SDK, no async runtime). Protocol version `2025-06-18`,
  with fallback to what the client asks for when it's an older one. Tools
  only: no resources, prompts or sampling. Results are text written for a
  model (Markdown, with TOML for records); a refused write is a tool error
  (`isError`) whose message says what to do instead.
- **Author.** The client's `clientInfo.name`, as a slug: `agent:<name>` on
  annotations and proposals. Agent commits are authored by
  `<name> (agent)` with the email `<name>@agents.longhand.invalid`, and
  committed by the writer.
- **Tools in milestone 5:** `project_info`, `list_structure`, `read_scene`,
  `list_entity_types`, `list_entities`, `read_entity`, `search`,
  `list_mentions`, `list_annotations`; `upsert_entity`,
  `upsert_entity_type`, `add_annotation`, `resolve_annotation`,
  `list_proposals`; `begin_task`, `end_task`. The timeline, knowledge and
  thread tools and `list_stale` come with milestone 6, which defines those
  files and staleness.
- `read_scene` can number paragraphs (`[3] …`); a paragraph is a run of
  non-blank lines (`longhand_core::text::paragraphs`).
- **Entity writes.** `upsert_entity` takes `type`, `id` (optional when
  creating: made from the name), `name`, `fields` and `prose`. Fields are
  merged: a key given replaces that field, `null` removes it, and keys not
  given stay; `prose` replaces the body only if given. Fields are checked
  against the type: unknown keys, `enum` values outside the options, `ref`s
  to missing entities (or of the wrong type), non-numbers and non-lists are
  refused, listing what's allowed. A new entity, or an `agent` one, is
  written (as `agent`); a `human` or `confirmed` one becomes a proposal.
  `upsert_entity_type` creates a type, or proposes a change to one.
  - Creating without an id is refused when the type already has an entity
    of that name (case aside): the message gives its id, so agents don't
    make duplicates.
  - Values are taken as the sheet takes them: an `enum` value matches its
    option case-insensitively and is stored in the option's spelling; a
    number may come as a numeric string; a `date` is a string or
    `{at, calendar}`, and a string for a date stored as a map sets its `at`
    and keeps the calendar. `null` also removes a field the type doesn't
    define (left over on the sheet).
  - An agent's proposals add up: a new write to a record builds on that
    agent's open proposal for it, if the proposal was made against the
    file as it is now (else on the file), and replaces it, keeping its id.
    A write that takes every change back withdraws the proposal.
- **Annotation writes.** `add_annotation` takes `scene`, `kind` (`comment`,
  `suggestion`, `link`, `no-link`), `quote` (exact text from the prose) and,
  when the quote occurs more than once, `paragraph` or `occurrence`
  (1-based); an ambiguous quote is refused, naming the paragraphs it occurs
  in. A reply takes `reply_to` instead of a quote. `resolve_annotation`
  works only on the agent's own annotations: a comment becomes `resolved`,
  a suggestion is withdrawn (`rejected`). A reply is resolved with its
  thread (through the first comment); links and no-links aren't resolved;
  one already closed is left as it is.
- **Tasks and commits.** `begin_task(title)` first commits the writer's
  outstanding changes, as the writer. `end_task` commits the files the
  agent wrote during the task, as the agent, with the title as the message
  and a list of what changed below it. Writes outside a task are committed
  the same way after 2 minutes without writes, and when the server exits.
  Agent commits take only the paths the agent wrote (`Vcs::commit_paths`),
  so the writer's concurrent edits aren't attributed to an agent. The
  exception is an annotations file both touched: it is committed whole, so
  a note the writer added to the same scene meanwhile goes into the agent's
  commit.
  - `begin_task` is refused while a task is open. Writes made before it,
    outside a task, are committed on their own first; then the writer's
    outstanding changes (`commit_all`, "Before agent task: <title>").
  - An agent commit's message is the task title (outside a task: the one
    change, or "<first change>, and N more changes"), a blank line, one
    `- <change>` line per write ("Created character mara-voss", "Proposed
    a change to character tobin (p-3fa2)", "Added a comment on scene
    dockside"), then the changed files, as in the writer's commits. A
    session that ends mid-task commits under the task's title.
- **Tool details.** `list_annotations` without `scene` lists open
  annotations across all scenes in reading order. `list_proposals` shows
  the agent's own by default (`all` for everyone's; `id` for one in full,
  with the proposed file). `search` tries the phrase, then all its words in
  any order, then words spelled approximately (edit distance up to a
  quarter of the word); it ignores case, Markdown emphasis and curly versus
  straight quotes. `upsert_entity_type` takes the complete field list;
  `name`, `plural` and `icon` default to the existing type's (`plural` to
  the id made plural for a new one). Mistakes in a tool's arguments
  (unknown keys, wrong types, missing values) are tool errors, so the
  model can correct itself; a malformed message, an unknown method or an
  unknown tool are JSON-RPC errors.
- **Generated files.** `AGENTS.md`, `CLAUDE.md` and `.mcp.json` are written
  when a project is created and checked every time it is opened
  (`longhand_core::generated`); a file is written only if its content
  changes. `AGENTS.md` keeps Longhand's text between
  `<!-- longhand:begin -->` and `<!-- longhand:end -->` and refreshes only
  that part, so the writer can add their own instructions around it; a
  file without the markers gets Longhand's part appended, and one with
  incomplete markers is left alone and reported as a problem. `CLAUDE.md`
  is written only if missing. `.mcp.json` gets a `longhand` server entry
  (`"command": "longhand", "args": ["mcp"]`) added if it lacks one; other
  entries are left alone (a file that isn't valid JSON is reported, not
  touched).

### In the app (milestone 6)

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

---

## 5. Editor

### Three views of one buffer

The buffer is always the Markdown source. The view can be switched per pane
with a single key:

1. **Source**: raw Markdown with syntax styling.
2. **Live preview**: formatting markers hidden except on the line with the cursor.
3. **Rendered**: fully formatted text with a minimal formatting toolbar
   (italic, bold, scene break, quote) and the usual shortcuts.

Editing commands, motions and annotations work on the same buffer in every
view. In live preview and rendered views, motions count visible characters.

> ⚠ **Technical risk:** GPUI Kit's editor is built for code. Milestone 0
> includes a spike to work out how far it can be extended for soft-wrapped
> prose, hidden markers and inline decorations, and whether a custom prose
> editor component is needed.

#### Gutter, overview ruler and spacing

Milestone 1 built all three views on GPUI Kit's `TextareaState`, then the
only mode with inline tokens (used to hide markers). Milestone 4 moved the
prose editor to the code-editor mode (`EditorState`), for its overview
ruler and spacers: `gpui-base` is vendored (see `AGENTS.md`) with inline
tokens allowed in that mode, plus a few small hooks
(`vendor/gpui-base/LONGHAND.md`). The editor is set up for prose (soft wrap,
serif font, no line numbers, folding, indent guides, auto-closing or
active-line band) and still keeps one buffer, selection and undo history
for all three views.

The editor takes **marks** in layers (annotations, diagnostics), each set
whole by its owner: a mark is a range and a kind (comment, suggestion,
closed annotation, spelling, grammar).

- **Gutter**: a narrow column left of the text, outside the measure, so
  the prose doesn't move when marks come and go. An icon sits beside the
  *visual* row where a mark starts; the kind shows by icon and color.
  Marks starting on one row share one icon, of the most important kind
  (open comment, suggestion, grammar, spelling, closed), with a count badge
  and a tooltip listing them. It is Longhand's own element, laid out from
  the editor's text positions in the same frame: the editor's own gutter
  icons are per buffer line, which here is a whole paragraph.
- **Overview ruler**: the editor's own, on the scrollbar track: a tick per
  mark, annotations in the left lane and diagnostics in the right.
- Clicking a gutter icon or a ruler tick puts the cursor at the mark's
  start and focuses the editor.
- **Spacing**: in live preview and rendered, a scene break always has a
  row of space above and below it: the blank lines beside it stay full
  rows, and spacers add the row where the Markdown has no blank line.
  Blank lines between paragraphs are shorter (below).
- **Paragraph spacing** (milestone 7): in live preview and rendered, a
  blank line between paragraphs is drawn `[prose] paragraph_spacing` rows
  tall (`config.toml`; default 0.5), and in Source as a full row. It stays
  a real row of the buffer that the cursor can stand on and type in. The
  vendored engine gets rows of different heights: a height per display row
  (the line height unless the editor's spacing hook says otherwise) and a
  prefix sum for row ↔ y, used by scrolling, the visible range, revealing
  the cursor, mouse hits and the overview ruler. Scene-break spacers stay
  whole rows. *Done:* the heights come from the editor's spacer provider
  (`LineHeight`), per buffer line; a run of blank lines with a paragraph
  (or heading) on both sides is short, every line of it, while blank lines
  at the start or end of the scene and beside a scene break stay full
  rows. The caret on a short row is as short as the row. The setting is
  read on each change and when it differs at render, and kept from 0.1 to
  3 rows. See `docs/spikes/prose-editor.md`, "Milestone 7".

### Automatic entity links

- Names and `aliases` from all entities are matched in the manuscript with word
  boundaries, including possessives ("Mara's", "Voss’"). Matching is
  case-sensitive, except that a name with a lowercase first letter ("the
  Voss girl") also matches capitalized at the start of a sentence. Where
  matches overlap, the leftmost and then the longest wins ("Mara Voss" over
  "Mara"). The matching lives in `longhand-core` (`mentions`), for the MCP
  server's `list_mentions` too.
- Matches are underlined subtly. Hovering shows a summary card (name, type,
  aliases, the `summary` field or the sheet's first paragraph), and a key
  jumps to the entity (`F12`; `g d` in Helix and Vim). Entity sheets link
  other entities too.
- An ambiguous name is marked differently (a warning-colored underline and a
  faint tint); its card, and the jump key on it, list the candidates.
- An alias shared by two entities is **not** linked automatically; it is
  listed as ambiguous (in the inspector).
- `link` and `no-link` annotations override the matching (with annotations,
  milestone 4). An override claims its range first, and automatic matching
  runs around it, so a `link` also settles an ambiguous name. A `link` to an
  entity that no longer exists (deleted; changing an entity's id retargets
  links) isn't a mention, and still keeps automatic links out of its range;
  the editor shows it as broken.
- The mention index (which scenes mention which entities) is always rebuilt
  from the files. Through milestone 3 it is built in memory when a project
  opens, which takes milliseconds for a novel; it moves into the SQLite
  cache if full-text search (milestone 5) needs it there.

### Language tools

- Spelling and grammar come from embedded `harper-core`.
- A project dictionary is generated from entity names and aliases, plus a
  user dictionary in `longhand.toml`.
- Harper diagnostics appear as squiggles. Fixes are available inline and as
  `suggestion` annotations if you want to review them in a batch.

**In the app** (milestone 4): `longhand-core` (`language`) wraps Harper:
it checks a scene's Markdown and returns diagnostics with byte ranges,
messages and fixes, skipping Markdown syntax, footnote definitions and
entity names. `longhand.toml` holds the settings:

```toml
[language]
dialect = "british"                        # american (default), british, canadian, australian, indian
dictionary = ["Calder", "harbourmaster"]   # "Add to dictionary" appends here
disabled_rules = ["SentenceCapitalization"] # Harper rule names
enabled_rules = ["OxfordComma"]            # turn a default-off rule on
```

Rules that misfire on fiction (deliberate fragments, dialogue tags) are off
by default; the defaults live in `language` and are listed in the manual.
They were chosen by running the checker over test prose and four novels
from Project Gutenberg (`cargo run -p longhand-core --example check`).

The scene is parsed with pulldown-cmark, with the options the editor uses,
and only the prose goes to Harper's plain-English tokenizer (not Harper's
own Markdown parser, which lints footnotes and doesn't know Pandoc's fenced
divs and bracketed spans). Harper takes about 100 µs a word, so the checker
keeps each paragraph's lints: re-checking a long scene after an edit takes
a few milliseconds, and a scene seen for the first time about 0.1 s per
1,000 words. Building the first checker in a process takes about 0.4 s
(Harper loads its dictionary and models); later ones take a few
milliseconds. Harper is optimized in dev builds too (`Cargo.toml`).

Checking runs on a background thread after typing pauses, and diagnostics
follow edits until the next check. A squiggle's hover card lists the fixes
and "Add to dictionary"; `]d`/`[d` (Helix/Vim) and `F8`/`Shift+F8` move
between diagnostics and show the card. "Fix spelling or grammar issue"
(`Ctrl+.`; `Space a` in Helix, `z=` in Vim) picks a fix for the one at the
cursor, or applies it if there is only one; "Add word to dictionary" (`zg`
in Vim) takes the misspelling or word at the cursor. "Turn diagnostics into
suggestions" adds one `suggestion` annotation (author `harper`) per
diagnostic with a fix, skipping changes an open one already proposes. The
status bar shows the count; clicking it goes to the next one.

### Writing aids

- Word counts for the selection, scene, chapter and manuscript.
- Goals per scene and per project, plus session goals.
- Session history goes to `stats/sessions.jsonl`, with a progress view.
- Focus mode (hides all panels) and typewriter scrolling.
- Typographic autocorrect (quotes, dashes, ellipses) that can be turned off.

**In the app (milestone 7).**

- **Counts.** The status bar already counts the selection, scene, chapter
  and manuscript (`longhand_core::text::word_count`). A chapter's goal is
  the sum of its scenes' `goal_words`; it is shown, never stored.
- **Goals** live in `longhand.toml`; all are optional:

  ```toml
  [goals]
  words = 90000            # the manuscript's target
  deadline = "2027-06-30"  # a date, for "words a day needed"
  daily = 1000             # words a day
  session = 500            # the default goal of a new session
  ```

- **Sessions.** A session starts with the first change to scene prose
  after the project opens, or after 30 minutes without one, and ends after
  30 minutes without one or when the project closes. Entity sheets don't
  count. On each autosave, a scene's word count minus its count at the last
  save goes to the session's `added` (if positive) or `removed`, and to
  that scene's net. The running session lives in UI state
  (`~/.local/state`); it is appended to `stats/sessions.jsonl` when it
  ends, so the file only grows by whole lines and merges cleanly in git. A
  session left in UI state by a crash is appended the next time the
  project opens. A line:

  ```json
  {"start":"2026-12-14T09:02:11Z","end":"2026-12-14T10:15:40Z","added":1320,"removed":210,
   "scenes":{"dockside":980,"customs-house":130},"goal":500}
  ```

  Days are local days, by a session's start. Lines that don't parse are
  reported and skipped. `longhand_core::stats` reads, appends and
  aggregates (words per day, streaks, pace, projections), with no GUI.
- **Status bar:** the session's words, against its goal if there is one
  ("Session: 412 / 500"); clicking opens Progress. "Set session goal…" asks
  for a number in the palette.
- **Progress view** (`Ctrl+Alt+V` then `P`; `leader v p`), in the editor
  area like the story views: the manuscript against `words` (bar, words
  left); with a `deadline`, the words a day needed; at the pace of the last
  14 days, the projected finish date; words per day for the last 30 days as
  a bar chart, with the daily goal as a line; the streak (days in a row
  meeting the daily goal, or writing at all if there is none); chapters
  with their words and goals; the last 20 sessions. The goals are editable
  there and saved to `longhand.toml`.
- MCP `project_info` reports the manuscript's words and the goals.

**Settled while building it (goals and progress).**

- Dates and time zones use `jiff`. A day is a local day in the system's
  time zone, by a session's start; a day's words are its sessions' net
  words (added minus removed), so a day of cutting can be negative.
- A session's `end` is its last change, not the idle check. A session
  with nothing added or removed (typing undone before the autosave) isn't
  written. Ending a session schedules the auto-commit like a save; its
  summary says "Recorded writing sessions". The folder watcher doesn't
  read `stats/`, so the app's own append is no external change.
- Streak: days in a row back from yesterday that meet the daily goal (net
  words ≥ `daily`), or that have any session without one; today joins once
  it qualifies, and an unfinished today never breaks it.
- Pace: net words of the last 14 days, today included, over 14. Projected
  finish: words left over pace, today counting as day one; none at a pace
  of zero or less, and at most a century out. Words a day needed: words
  left over the days to the deadline, today and the deadline included; none
  once it has passed.
- Status bar: "Session: 412 / 500" with a goal (in the success color once
  met), "Session: 412 words" without; hidden while no session runs and no
  session goal is set (`[goals] session`).
- "Set session goal…" (`workspace::SetSessionGoal`, palette and the
  Progress row's context menu) sets the running session's goal, or the
  next one's if none runs; it doesn't change `[goals] session`. Empty is no
  goal. The goal a session had is kept in its line.
- Progress (`workspace::OpenProgress`, "Open progress") is also a row at
  the end of the binder, after Threads; Enter on any view row opens it. Its
  key context is `Progress` (its goal fields: `Progress > Input`).
  Up/Down/PageUp/PageDown/Home/End scroll it (Helix/Vim: `j`/`k`,
  `Ctrl+D`/`Ctrl+U`, `g g`, and `g e` or `G`); `Ctrl+Alt+F` ("Progress:
  edit goals") goes to the goal fields, Escape leaves them. The running
  session counts in it and heads the session list ("so far").
- Goals are edited in the view's fields (numbers may have thousands
  separators; deadline `YYYY-MM-DD`; empty for none), checked as typed,
  and saved with the autosave through `Project::set_goals`; a field that
  doesn't parse shows why and isn't saved.
- The chart is drawn from divs, not GPUI Kit's bar chart, which has no
  reference line: a bar per day, green where the daily goal was met, red
  where more was removed than added, the goal as a line with its number on
  the axis, and a legend.
- MCP `project_info` has a "Goals" line (target, words left, deadline and
  words a day needed, daily and session goals) and a "Writing sessions"
  line (today's words, streak, 14-day pace and the finish it projects).
- **Focus mode** ("Toggle focus mode": `Ctrl+Alt+Z`; `leader z`) hides
  the binder, inspector, bottom panel, status bar and the editor's header,
  keeps the prose column centered, and makes the window fullscreen
  (`[focus] fullscreen = true` in `config.toml`). The same command leaves
  it and restores what was shown; panel toggles still work inside it.
  Text outside the cursor's paragraph is dimmed (`[focus] dim =
  "paragraph"`; `"sentence"` or `"none"`). Focus mode isn't remembered
  between runs.
- **Typewriter scrolling** ("Toggle typewriter scrolling"; palette only,
  saved as `[editor] typewriter` in `config.toml`) keeps the cursor's row
  at the middle of the editor as it moves, with room after the last line so
  the end of a scene can reach the middle too. It works in and out of
  focus mode.
- **Typographic autocorrect** (`[editor] autocorrect = true`, the default)
  applies as you type in prose, in every view, but not in inline code,
  code blocks or frontmatter: `"` and `'` become curly, opening after a
  space, the start of a line, an opening bracket or a dash, and closing
  otherwise (an apostrophe in or after a word is `’`); `--` becomes `—`;
  `...` becomes `…`. Backspace (or undo) right after a replacement puts back
  what was typed.

Settled while building focus mode, typewriter scrolling and autocorrect:

- **Focus mode.** Leaving it restores the panels as they were on entering,
  or as the writer toggled them inside it. Fullscreen is left on leaving
  only if focus mode turned it on; a window that was already fullscreen
  stays so. UI state saved meanwhile (a panel toggle, quitting) records
  the panels as leaving would restore them, so the next run opens without
  focus mode and with the writer's panels. The editor's header here means
  the rendered view's formatting toolbar; an entity sheet in focus mode
  shows only its prose, until "Focus the fields" (`Ctrl+Alt+F`; `g f`)
  brings the header and fields back, and "Focus the prose" hides them
  again. The dimming fades the text color by 70% outside the lit
  paragraph or sentence (`longhand_core::motion::around_cursor`: the one
  containing the cursor or ending at it, so typing at its end keeps it
  lit; on a blank line or between sentences nothing is lit), through a
  decoration layer of its own, so syntax styling, marks and squiggles
  stay as they are under it. A selection lights every paragraph or
  sentence it touches.
- **Typewriter scrolling** uses the editor's own reveal: the cursor is
  kept that many rows clear of the edges ("surrounding lines", clamped to
  half the viewport, which centers it), and every selection change, also a
  programmatic one (search, a jump, a modal motion), reveals it that way.
  The default room after the last line (half a viewport) lets the end
  reach the middle. While the mouse button is down it doesn't center, so a
  drag doesn't run away; on release, the clicked row comes to the middle.
  The wheel scrolls freely; the next cursor move recenters. Turning it on
  centers at once.
- **Autocorrect** (`longhand_core::autocorrect`, rules and edge cases in
  its module doc):
  - After an em or en dash a quote closes if one of its kind is open in
    the paragraph ("I was going to—" she broke off), else it opens
    (He stopped—"No!").
  - An apostrophe at the start of a word can't be told from an opening
    quote while it is typed: it opens, and a few known elisions become
    apostrophes when the word ends: ’tis, ’twas, ’twere, ’twould, ’twill,
    ’twixt, ’em, ’til, ’cause, ’bout, rock ’n’ roll, and two digits with an
    optional `s` (’90s). A quoted ‘90 days’ thus needs a Backspace.
  - `—` alone on a line followed by `-` becomes `---` (a thematic break or
    a YAML fence); `<!--` stays; a backslash-escaped character stays as
    typed. HTML comments and inline code from an unclosed opening backtick
    on are left alone too.
  - Only typing is corrected (keys and IME commits, in any keymap's insert
    mode), not pastes, undo, Vim/Helix `r` replacements or edits from
    agents. The correction is its own undo step: undo puts back what was
    typed, with the cursor after it. Backspace right after it does the
    same, until the cursor moves or more is typed. Entity sheets' prose is
    corrected too; sheet fields and dialogs are not.

---

## 6. Revision tools

- **Comments**: margin notes (annotations), threaded, resolvable.
- **Suggestions**: proposed replacements from people, Harper or agents, with
  Apply and Reject.
- **Revision passes**: named passes ("Pass 2 – dialogue") with a color.
  Edits made while a pass is active are marked so they can be reviewed.
- **Snapshots**: provided by git (§7). You can compare any scene with an
  earlier version.

**Revision passes in the app (milestone 7).**

- Passes are defined in `longhand.toml`; `color` is a slot of the semantic
  palette (§8 Themes), so it stays readable in every theme:

  ```toml
  [[revision.passes]]
  id = "dialogue"
  name = "Pass 2 – dialogue"
  color = "thread-3"
  ```

- The **active pass** is the writer's, kept in UI state, and shown in the
  status bar with its color ("● Pass 2 – dialogue"; clicking changes it).
  "Start revision pass…" picks one or, typing a new name, creates it with
  the next free color; "Stop revision pass" ends it. Passes are renamed,
  recolored and deleted from the palette; deleting one accepts its marks.
- **Marks** are `revision` annotations in the scene's annotations file:

  ```json
  {"id":"e91c","kind":"revision","pass":"dialogue","author":"human","created":"2026-12-14T09:10:00Z",
   "anchor":{"quote":"Nobody came.","prefix":"evening tide. ","suffix":" She","hint":142},
   "original":"nobody was waiting"}
  ```

  While a pass is active, every edit to scene prose is marked: the new text
  is covered by a mark of that pass, and an edit touching a mark of the
  same pass extends it, keeping the mark's `original` (the text before the
  pass touched it). A deletion leaves an empty mark (`quote` empty), drawn
  as a thin caret-shaped marker; it re-anchors by its prefix and suffix. A
  mark's edit and the mark change are one undo step. Entity sheets aren't
  marked.
- **Display.** A mark's text is underlined in its pass's color, with a
  gutter icon and an overview-ruler tick in the annotation lane; its hover
  card names the pass and shows the original struck through, with
  **Accept** (keep the text, drop the mark) and **Revert** (put the
  original back, drop the mark). "Show revision marks" (on by default)
  hides or shows them. The inspector lists the open scene's marks by pass;
  the annotation picker includes them.
- Accepted and reverted marks are removed from the file, not kept closed
  like comments: a pass can leave hundreds, and git has the history.
  "Accept all marks of pass…" does a whole pass across the manuscript.
- **Keys.** Accept and Revert are the suggestion keys (`Ctrl+Alt+A` and
  `Ctrl+Alt+X`; `leader c a`, `leader c x`) on a mark. `]v`/`[v` (Helix,
  Vim) and `Ctrl+Alt+]`/`Ctrl+Alt+[` go to the next and previous mark. In
  Helix and Vim, `leader p p` starts or switches the pass, `leader p s`
  stops it and `leader p A` accepts all of a pass; in Standard they are
  palette commands, with `Ctrl+K P` to start or switch.

Settled while building it:

- **Which marks an edit joins.** An edit takes in every mark of the active
  pass it overlaps or touches at an edge (so typing on at the end of a mark,
  or backspacing into the text just before it, extends it, and an edit
  between two marks joins them), and every mark of *another* pass it
  overlaps strictly: those are taken over into the active pass (the edit
  rewrites text that pass changed; one mark per stretch of text keeps it
  readable). A mark of another pass the edit only touches at an edge stays
  separate. The result is one mark over the union, whose `original` is the
  text before any pass touched it: the old prose there with each taken
  mark's own original in its place. If the text comes back to the original
  (typing a word and deleting it again), the mark is dropped.
- **Narrowing.** An edit is narrowed to what actually changed (common
  prefix and suffix trimmed) before it's marked, so typing over a selection
  whose first letter is the same, or a modal change of a word, marks only
  the difference. A change made as a deletion and then typing (Helix `c`)
  marks the deleted text as the original, its spaces included.
- **Without a pass**, edits move marks as they move other annotations, but
  a mark whose text is deleted becomes empty rather than orphaned (marks
  are never orphaned in the app). On disk, an empty mark re-attaches where
  its prefix and suffix meet, nearest the hint; failing that, at the end of
  its prefix or the start of its suffix if one alone matches confidently;
  otherwise it's an orphan.
- **Undo.** Edits that undo and redo replay aren't marked (the vendored
  input tells them apart, `gpui-base` change 7). Each undo step keeps a
  snapshot of the marks it touched, from before and after it; undoing or
  redoing the step restores them. Accepting a mark is an undo step of its
  own (an empty step marker); reverting is an edit that isn't marked and
  drops the mark in the same step. "Accept all marks of pass…" is one undo
  step in the open scene; other scenes' marks are accepted on disk, which
  undo doesn't reach (the dialog says so).
- **Hidden marks** are still made while a pass is active; hiding only stops
  drawing them, and the suggestion keys and next/previous skip them.
- **Agents** don't see revision marks: MCP's `list_annotations` leaves them
  out, they survive an agent's writes to the annotations file, and an agent
  can't resolve one. They're the writer's record of their own pass.
- **Drawing.** The underline is 2 px in the pass's color (thinner link
  underlines stay 1 px); the gutter icon is a highlighter, ranked below
  spelling and above closed annotations; an empty mark is a 2 px bar with a
  short foot so it doesn't read as the cursor, hovered a few pixels either
  side. A mark of a pass that no longer exists is drawn muted, and its card
  says the pass was deleted.
- The status bar's pass label says "(marks hidden)" when they are. The
  inspector's "Revision marks" section groups marks by pass in the order
  passes were made, each row summarizing the change ("added", "deleted
  …", "was …"). Recoloring picks one of the eight `thread-N` slots, listing
  which passes use each. Typing an existing pass's exact name in "Start
  revision pass…" picks it instead of making a second one.
- `Ctrl+K P` in Standard is a chord on `Ctrl+K`, which alone deletes to the
  end of the line: that still works after the chord's timeout.

---

## 7. Version control

Every project is a git repository, managed through `gix`. The writer doesn't
need to know git is there, and it still works with normal git tooling.

**Automatic commits** happen:
- when a session ends or the app closes;
- after N minutes idle following edits;
- before and after each agent task (`begin_task` / `end_task`, or after an
  idle timeout in the MCP server);
- on demand ("Checkpoint…", with an optional message).

Commit messages are readable ("Edited 3 scenes: dockside, …").
Agent commits have the agent as their author, which makes them easy to spot
and to revert.

**History UI**: a per-scene history with diffs, restore, and "undo this agent
task".

**Remotes**: optional, set up in project settings. When a remote is
configured, Longhand can push on demand and, if enabled, automatically after
commits. Push failures are reported without interrupting your writing.

Push and fetch **run the system `git` binary**; all local operations use
`gix`. This way push uses exactly the user's own SSH config, SSH agent and
credential helpers, with no authentication code of Longhand's own. If `git` isn't
installed, remotes are disabled and the settings screen explains why.

### Images and large files

**Adding images.** Images added through the app (drag and drop, "Add
research…") are always *copied* into `research/`; Longhand never moves or
changes the original. Each time an image is added, Longhand asks two
**separate** questions, because a writer may accept one and not the other:

1. **Format**: keep it as is, or convert to WebP or JPEG.
   - WebP is the suggested default: it's smaller than JPEG at the same
     quality and keeps transparency.
   - Converting an image with transparency to JPEG shows a warning first.
2. **Resolution**: keep it as is, or scale it down to a chosen maximum size
   (e.g. 1920 px or 1280 px on the long edge). Images are never scaled up.

The dialog shows the original and estimated sizes for each choice, for example
"`map.png`: 3840×2160, 24 MB → WebP 1280×720, ~180 KB". It also states that
only the project's copy is affected.

Both answers can be remembered: "always do this" or "don't ask again" sets
defaults in the config, and these can be changed later.

```toml
# ~/.config/longhand/config.toml (also overridable per project)
[images]
convert = "ask"          # ask | keep | webp | jpeg
downscale = "ask"        # ask | keep | <max long edge in px>, e.g. 1920
quality = 85
```

Vector formats (SVG) and PDFs aren't converted.

**Size limits.** Binaries are committed like everything else, as long as they
stay within limits set in `longhand.toml`: one for a single file and one for
the total size of all binaries. The defaults are to be decided, around 10 MB per
file and 200 MB in total.

The check runs **before a file is first committed**, because shrinking a file
after it has been committed doesn't make the repository smaller; the
original stays in git history.

- Files that exceed a limit are **held back from automatic commits**, and the
  writer sees a list of the largest files.
- For each one the options are: shrink it (images only, the same two
  questions as above), commit anyway, or exclude it with `.gitignore`. An
  excluded file stays in the folder but isn't versioned and isn't included in
  the project archive.

---

## 8. UI

### Layout

An IDE-style dock layout (using GPUI Kit docks). Every panel can be toggled
from the keyboard.

- **Left: Binder.** The structure tree (parts, chapters, scenes), the bible
  grouped by type, notes and research. Filter-as-you-type.
- **Center: Editor tabs and splits.** Scenes, entity sheets, and the
  timeline, knowledge and thread views.
- **Right: Inspector.** Context for the current item: scene metadata, entities
  mentioned in it, annotations, threads. For a scene (milestone 3): an
  editable form for title, status, POV, synopsis and word goal; the
  entities mentioned, grouped by type, with counts; ambiguous names. For an
  entity: the scenes that mention it, in reading order, and what refers to
  it. Toggled with `Ctrl+Alt+I`, focused with `Ctrl+3`.
- **Bottom: Review, Diagnostics and History.** Proposals, suggestions, Harper
  diagnostics, agent activity and git history.
  In milestone 5 the bottom panel has two tabs. **Review** lists open
  proposals (author, record, note; the diff below the selected one; Accept,
  Reject), then open suggestions and comments not written by the writer,
  across all scenes in reading order (activating one opens the scene at it,
  where Apply and Reject work as in the editor, with undo). **Diagnostics**
  lists the open scene's diagnostics; activating one moves the cursor
  there. The status bar counts open proposals. History (per-scene history,
  restore, "undo this agent task") is not scheduled yet.
  - The panel sits under the editor (between binder and inspector),
    resizable, hidden at first; whether it's shown and its tab are kept
    in UI state. A proposal row shows the record, its type, the author
    and note, and "changed since" or "record gone"; the selected one's
    details and diff are beside the list, with Accept and Reject. Notes
    include Harper's suggestions. Activating a proposal opens its record
    and keeps the keyboard in the panel.
  - Accepting saves the record first if it's open with unsaved edits (and
    refuses, saying why, if it can't be saved), then asks if the record
    differs from the proposal's base. The open sheet or type is reloaded.
  - The diff (`longhand_core::diff`): fields in the new file's order (the
    removed ones last), values written on one line (lists as `a, b`),
    compared as values, so reformatting isn't a change; `provenance` is
    left out, since accepting keeps it. Lines with two of context, the
    rest counted ("7 unchanged lines"); words inside a changed line are
    marked when the old and new line share at least 30% of their words.
    Removed and added text have red and green backgrounds and `−`/`+`/`~`
    markers; changed words are underlined too.
  - Keys: `Ctrl+Alt+J` toggles the panel, `Ctrl+4` focuses it,
    `Ctrl+Shift+R` opens Review and `Ctrl+Shift+D` Diagnostics (`leader r`
    and `leader d` in Helix and Vim), `F7`/`Shift+F7` (`]r`/`[r`) go to the
    next and previous item to review (a note opens in its scene; a
    proposal is selected in the panel). In the panel: Up/Down (`j`/`k`),
    Enter, Left/Right (`h`/`l`) switch tabs, Escape back to the editor;
    Accept and Reject are `Ctrl+Alt+A`/`Ctrl+Alt+X` (as Apply and Reject
    for a suggestion), `a`/`x` in Helix and Vim.

### Views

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

- **Binder.** After the bible: **Timeline** (activating it opens the
  timeline view) with a **Calendars** group and the events in story
  order; **Knowledge** (the matrix) with the facts; **Threads** (the
  graph) with the threads. Stale records are marked. Commands: open each
  view; new event, fact, thread, calendar; rename, change id and delete,
  as for entities; Mark reviewed (`agent` → `confirmed`) and Mark up to
  date. Each view is a palette command with a key: Standard
  `Ctrl+Alt+V` then `T` (timeline), `K` (knowledge) or `G` (threads);
  `leader v t`, `leader v k`, `leader v g` in Helix and Vim. (Single
  chords such as `Ctrl+Alt+T` and `Ctrl+Alt+L` are taken by desktops.)
- **Record sheets.** An event, fact or thread opens as a form, saved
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
- **Timeline view.** Time runs down the page, one row per event or dated
  scene, in **story order** or **reading order** (`o` switches), with the
  gap from the previous row ("3 days later") and, in story order, each
  scene's place in reading order (chapter and number), marked when it
  goes back (a flashback) or forward. **Lanes** (`l` cycles: none, POV,
  thread) are columns with a marker in each lane the row belongs to;
  fuzzy times are bars from the row of their start to the row of their
  end. A third layout, **Both**, sets the scenes in story order beside
  the same scenes in reading order, with lines joining each pair, to
  show non-linear structure. Undated items are listed at the end. Up and
  down (`j`/`k`) select, Enter opens the record, and the inspector shows
  the selected row's details.

  Settled while building it:

  - **Orders.** `o` cycles story → reading → Both; the toolbar's chips
    set one directly. Story order ends with **Undated** (events and
    scenes with no time) and **Unresolved** (with why, in the row and on
    hover) sections; reading order lists every placed scene with the
    events it first depicts after it, then **Not in reading order**
    (events no placed scene depicts, unplaced scenes), with undated and
    unresolved items in place. Undated scenes are listed too, so the view
    shows what is left to date.
  - **Gaps** are by start, between consecutive dated rows only, and
    left out when two rows start together (their dates say so). In
    reading order a gap can go back ("25 years earlier").
  - **Flashbacks.** Over the dated, placed scenes in story order, the
    longest run whose reading positions rise is the main line (among runs
    as long, the one ending earliest in reading); a scene off it is a
    **flashback** if it is read after the next main-line scene, else a
    **flash-forward**. The mark (icon and word) sits by the title, in
    story and reading order and on Both's reading side. The chapter
    column reads "Ch 2, sc 1"; events have none.
  - **Fuzzy** means known to a year, a month or a range. Its bar runs
    from its row to the last row that starts before it ends, in a slot of
    its own column beside the date; story order only.
  - **Lanes.** POV lanes are the scenes' POV characters in order of first
    appearance in reading order: a filled marker for the POV, a ring for
    an event the character takes part in. Thread lanes are main threads,
    then subplots, then arcs, by title, in the thread's color: a filled
    marker for a member (scenes by their own `threads` and their events').
    A thin line joins a lane's markers within a section. Lanes don't
    apply in Both.
  - **Both** pairs the dated, placed scenes (row *k* is the *k*-th in
    story order beside the *k*-th in reading order), then lists the scenes
    it can't pair. Left and Right choose the column Up and Down follow;
    the selected scene is highlighted on both sides. Lines of scenes told
    out of sequence are drawn stronger, the selected one strongest.
  - **Keys.** Home/End and Page Up/Down (`g g`, `g e` or `G`, `Ctrl+D`,
    `Ctrl+U`) move too; Escape goes to the binder. A click selects, a
    double click opens. The order and lanes are kept in UI state; the
    selection starts at the top.
- **Knowledge matrix.** Facts are rows and characters (who have changes,
  `@reader` last) columns; each cell shows the state at the current
  position, as color *and* icon. The **scrubber** above it steps through
  positions in reading or story order (`o` switches; `[`/`]` step, Home
  and End jump), showing the current scene or event. Arrows (`hjkl`) move
  between cells; the selected cell's history is listed below the grid.
  Enter on a cell sets the character's state at the current position (a
  change at that scene, or event), from a small menu; a fact's row opens
  the fact. Where the reader knows something a character doesn't, the
  cell is outlined (dramatic irony).

  Settled while building it:

  - **Layout.** Facts in id order (as the binder lists them), characters
    by name; the fact column and the header row stay put while the grid
    scrolls both ways, and the reader's column is pinned at the right
    edge, so it is always beside the characters it is compared with. Only
    the cells in sight are drawn. A false fact is marked `FALSE`. A
    column whose `who` names no entity shows the id with a warning. A
    legend under the grid explains the icons and marks.
  - **Cells.** Icon and a short word ("mistaken" for `believes_false`,
    whose full label is in the menu, the tooltip and the history); an
    unaware cell shows only the icon. A character with no states for the
    fact is drawn faint. A cell whose change takes effect at this step is
    tinted more strongly and its word is bold. Unplaced changes: a warning
    icon in the corner, the count and the order in the tooltip, and why
    in the history ("the event has no story time", "no scene in the
    manuscript depicts the event", …).
  - **Irony** is the reader's state outranking the character's (knows >
    suspects > unaware, believes otherwise and forgot), and only for
    characters the fact has states for. The outline is dashed, inside the
    cell, so it reads apart from the selection.
  - **The scrubber** shows the step number, its kind (start, scene,
    event), the title, a placed scene's chapter and number, and the date
    (or the time's label; "undated" for a scene without one), over a
    track of one tick per step (scenes tall, events short; click to
    jump). A new view starts at the end of the story. Switching order
    stays at the same scene or event if the other order has it, else at
    the same index. The view state keeps the order, the step (`start`,
    `scene:<id>`, `event:<id>`), and the selected fact and character.
  - **Setting a state** (Enter's menu, or `1`–`5` directly): the change
    that takes effect at this step gets the new state, keeping its anchor
    (an event's change stays at the event in reading order), source and
    note, and its belief only for suspects and believes otherwise;
    otherwise a change anchored to the step is added after the changes
    placed before it; the state already in effect changes nothing. A
    character new to the fact gets a `[[state]]` before the reader's. The
    menu, and Delete, also remove the change at this step (and the
    character's `[[state]]` with their last change).
  - **Keys.** Left from the first column selects the fact itself (Enter
    opens it); Ctrl+Enter (`gf`) opens the fact from any cell, F12 (`gd`)
    the column's character; Ctrl+Home/End (`gg`, `G`/`ge`) go to the first
    and last fact. Escape closes the menu. Selecting a fact tells the
    inspector.
- **Thread graph.** Each thread is a horizontal lane in its color; its
  members are nodes, placed left to right by story order (undated ones
  after its last dated member), joined in thread order. An event in more
  than one thread has a node in each lane, joined by a thin vertical
  line. `leads_to` links are dashed arrows. Arrows move between nodes
  (along a lane, and to the nearest node in the lane above or below),
  Enter opens the event, and the view scrolls to keep the selection in
  sight.

  Settled while building it:

  - **Lanes.** Main plots first, then subplots, then arcs, each by
    title; events in no thread (or only in threads that don't exist) get
    an **Unthreaded** lane at the bottom, not joined, only if there are
    any. A lane's title (name, kind, number of events, a bar in its
    color) stays at the left while the graph scrolls sideways; color is
    never the only signal.
  - **The x axis** is story order, one column per event, shared by all
    lanes (so it is ordinal, not to scale); undated events come after
    all the dated ones, past a dashed divider. The axis along the top
    shows the year where it changes (the one scrolled past stays pinned
    at the left) and "Undated".
  - **Nodes** show the title and the date (a time's `label` as written;
    "Undated" in italics; "Time doesn't resolve"); a stale event has a
    warning icon and border; the tooltip has the full title, date and
    which scenes changed.
  - **Edges** never cross a node: thread edges are straight between
    neighbours, and routed under the lane's nodes when the thread's
    order goes back or skips a node (then with an arrowhead); `leads_to`
    links go over the top of the nodes within a lane and along the
    channel between lanes otherwise, between the closest pair of the
    two events' nodes. Overlapping runs get different levels. The
    selected node's links and shared-event lines are highlighted.
  - **Keys.** Left from a lane's first node selects the lane's title;
    up and down go to the nearest node by column (the left one on a
    tie), or the title of a lane with no events. Enter opens the event,
    or the thread of a selected title; Shift+Enter (`t` in Helix and
    Vim) opens the node's thread; Home and End (`g h`/`g l`, `0`/`$`)
    go to the lane's ends; Escape goes to the binder. Click selects,
    double-click opens, the wheel (Shift for sideways) and dragging
    scroll.
  - **Following changes.** The selection follows its event to another
    lane if it moves; if the event is gone, the nearest node in the
    same lane. UI state keeps the selection and the scroll position.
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
`crate::story::time_text` (`parse(text, is_scene)`, `format(spec)`):

- `1182-01-14T18:00`, `1182-01`, `1182`: `at`.
- `1157-05 to 1157-07`: `from` and `to`.
- `after the-wedding + 2d`, `before the-letter - 1d 6h`: relative; the
  offset is optional, and its sign decides (`after x - 2d` is `before x
  2d`). A bare id is a scene's if a scene has it, else an event's;
  `event:<id>` or `scene:<id>` says which.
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
- **Fact sheet**: Truth (True/False), then **Who knows**: per character
  (or the reader) their changes, each a row with a left border in the
  state's color: the state (icon and word), the anchor as a button (the
  picker of From the start, the scenes and the events), ×, then belief and
  source (typed, or **Entity…** picks one). **Change…** adds a change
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
- **Commands** on events, facts, threads and calendars: New… asks for
  the title (statement, name), creates, opens and focuses the form (a new
  calendar is twelve months of 30 days); **Rename…** focuses the title of
  an open sheet, else asks; renaming a calendar rewrites only its
  `name`; **Change ID…** rewrites the references (`change_record_id`,
  `change_calendar_id`) and reopens what's open; **Delete…** says how
  many references are left (`story_references_to`), commits first, and
  for the default calendar says the default falls back to Gregorian;
  **Mark reviewed** (the palette's name for `MarkConfirmed`, for entities
  too) confirms an `agent` record. The binder's context menu has them on
  each story record and group.

### Startup

By default, opening a project restores the last scene you edited, with the
cursor and scroll position where you left them (from `~/.local/state`). This
is configurable:

```toml
# ~/.config/longhand/config.toml
[startup]
open = "last-position"   # last-position | corkboard | outline | overview | none
```

It can also be overridden per project in `longhand.toml`.

### Keymaps

There are three keymap presets: **Standard** (CUA-style), **Helix** and
**Vim**. They are defined in TOML files and can be overridden per user.

```toml
# ~/.config/longhand/config.toml
[keymap]
preset = "helix"   # standard | helix | vim; also switchable from the palette
leader = "space"   # what `leader` means in keymap files
```

```toml
# ~/.config/longhand/keymap.toml: added after the preset, so it wins
[[section]]
context = "SceneEditor && mode == normal > Input"

[section.bindings]
"g w" = "workspace::Save"          # a command, by name
"ctrl-alt-q" = false               # unbind
"leader s" = ["picker::Scenes"]    # an action with an argument goes in the array
```

- Keymap files are layered: GPUI Kit's own bindings, then `standard.toml`,
  then `helix.toml` or `vim.toml` if chosen, then the user's file. A later
  binding wins in the same context; a deeper context always wins. Bad entries
  are reported and skipped, never fatal.
- Modal sections are written as `SceneEditor && mode == normal > Input`. The
  text field inside the editor is a deeper context than `SceneEditor`, and its
  own keys (`h`, `x`, …) would otherwise win. The mode (`normal`, `select`,
  `insert`, `operator`, `pending`) and a `count` are context keys.
- Modal editing applies in the prose editor and in list or tree panels:
  `j`/`k` to move, `/` to filter, and so on. In normal mode the caret is a
  block, keys that aren't bound do nothing (they never type), and the status
  bar shows the mode and any pending count or operator.
- Selection model: Helix-style motions select (`w` selects the word and the
  space after it); Vim-style motions move, and `v` starts a selection. Both
  treat the cursor as covering a character. `d`, `c`, `y` and `p` use the
  system clipboard. In Vim, a line deleted with `dd` or yanked with `yy`
  pastes as a line; Helix pastes after the selection, so lines selected with
  `x` paste as lines anyway.
- **Prose motions and text objects** live in `longhand-core` (`motion`), on
  the visible text: hidden Markdown markers are skipped, so `w` never lands on
  a `*`. Prose conventions:
  - An apostrophe between letters is part of the word (*didn't*, *Mara's*).
  - A sentence ends at `.`, `!`, `?` or `…` (with closing quotes) followed by
    a space, except after a common abbreviation (*Mr.*, *Dr.*, *St.*), or when
    the next word is lowercase: *“Is she here?” he asked* is one sentence.
  - A paragraph is a run of non-blank lines; `}`/`]p` go to paragraph starts.
  - Dialogue is a quoted span (curly or straight quotes); an unclosed quote
    runs to the end of its paragraph, as in multi-paragraph speech.
- **Text objects**: word (`w`), long word (`W`), sentence (`s`), paragraph
  (`p`), dialogue (`q` or `"`), line (`l`) and scene (`S`), inner or around.
  In Helix they follow `mi`/`ma` (`mis` selects a sentence); in Vim they
  follow an operator or `v` (`das`, `ciq`, `vip`).
- Vim departures, for prose: `V` selects the current line (like Helix `x`)
  rather than starting a line-wise visual mode; `o`/`O` open a new paragraph
  (a blank line between), since a single newline is not a paragraph break in
  Markdown.
- **Pickers** (Helix-style `space` leader; in Vim mode a configurable leader;
  in Standard mode Ctrl-chords):
  - scenes
  - entities
  - all objects
  - commands
  - annotations of the open scene (milestone 4)
  - recent items
- A **command palette** in every keymap (`Ctrl+Shift+P` in Standard, a leader
  key in Helix and Vim), plus a `:` command line in the modal keymaps. The
  `:` line is the palette itself, with exact aliases that win over fuzzy
  matches (`:w` saves, `:q` quits).
  - It lists **every command** in the app, with its keybinding in the active
    keymap and fuzzy matching on the name. Recently used commands come first.
  - Commands are registered in one place, so a new feature is in the palette
    as soon as it exists: every action in the app's command namespaces
    (`longhand`, `workspace`, `scene_editor`, `picker`) is listed. Modal
    editing primitives (`modal::NextWordStart`) and GPUI Kit's own actions
    can be bound but aren't listed. The palette, the keymap files and the menus all use
    the same command names.
  - Commands that need an argument (such as "Move scene to chapter…") ask for
    it in the palette itself, with a second fuzzy list.
- The binder has a filter field (`Ctrl+F` or `/` in the tree): it narrows
  the tree to matching scenes and entities, keeping the chapters and types
  they're in; Enter moves to the results and Enter again opens the scene.
- In an entity sheet, the form and the prose are two stops: `Ctrl+Alt+F` (or
  `g f` in normal mode) goes to the form, `Escape` or `Ctrl+Alt+P` back to
  the prose. Tab moves through the form's controls.
- Every frequent action is keyboard-reachable. Settings screens are allowed to
  be mouse-first.

### Themes

- Themes are TOML files. Longhand has its own default light and dark themes.
- **Bundled theme collections.** Every color theme that ships out of the box
  with **kitty**, **Ghostty** and **Helix** is bundled, converted to Longhand
  themes, and can be picked by name from a fuzzy theme picker with live
  preview.
  - Helix themes map Helix scopes (`ui.background`, `ui.selection`,
    `ui.statusline`, `markup.italic`, `diagnostic.error`, …) to Longhand UI
    tokens.
  - kitty and Ghostty themes are terminal palettes: background, foreground,
    cursor, selection and the 16 ANSI colors. Longhand derives its UI tokens
    from them (panels and borders by mixing background and foreground; accents
    and the semantic palette from the ANSI colors).
  - The conversion runs at **build time** from pinned snapshots of the
    upstream theme sets. The generated themes are embedded in the binary, so
    nothing is fetched at runtime.
  - Each theme keeps its upstream name, author and license, shown in the
    picker and in an "About themes" page. Themes whose license doesn't allow
    redistribution are left out.
  - Where one theme exists in more than one collection (Gruvbox, Dracula,
    Catppuccin, …), the Helix version is preferred because it carries the most
    UI detail. Duplicates are listed once.
- **User themes**: Helix, kitty (`.conf`) and Ghostty theme files can also be
  imported by the user with the same conversion.
- **Prose typography** (font, size, line height, measure) is configured
  separately from the color theme.
- **The semantic palette** (thread colors, entity types, knowledge states) is
  a separate, colorblind-safe palette that every theme adjusts for contrast.
  Information is never conveyed by color alone.

**In the app (milestone 7).**

- **`crates/longhand-theme`** (no GUI dependencies) holds the theme
  format, the Helix, kitty and Ghostty converters, the color math and the
  semantic palette. The app uses it, and so does the app's `build.rs`,
  which converts the bundled snapshots and embeds the result.
- **Format.** A Longhand theme sets a small set of base tokens; the rest of
  GPUI Kit's theme colors are derived from them, and any GPUI Kit color key
  can also be set directly to override what is derived:

  ```toml
  name = "Gruvbox Dark"
  mode = "dark"                  # light | dark
  author = "…"
  license = "MIT"
  source = "helix:gruvbox"       # collection:name; absent for hand-written themes

  [colors]                       # base tokens
  background = "#282828"
  foreground = "#ebdbb2"
  # muted, border, panel, accent, selection, cursor, status_bar,
  # info, success, warning, danger,
  # red, green, yellow, blue, magenta, cyan (and bright_*)

  [overrides]                    # GPUI Kit theme keys, as in its JSON themes
  # "tab_bar.background" = "#1d2021"

  [semantic]                     # optional; derived when absent
  # thread-1 … thread-8
  ```

- **Defaults.** Longhand Light and Longhand Dark are hand-written. With no
  theme set, Longhand follows the system's light or dark appearance.
  `config.toml`:

  ```toml
  [theme]
  name = "Gruvbox Dark"   # one theme, always; or:
  light = "Longhand Light"
  dark = "Longhand Dark"  # follow the system with these two
  ```

- **Snapshots** of the upstream sets live in
  `crates/longhand-theme/upstream/{helix,kitty,ghostty}/`, theme files and
  license files only, with `upstream/SOURCES.toml` naming each repository
  and the commit taken. `cargo xtask themes update` refreshes them and
  rewrites the license report.
- **Licenses.** Each theme's license is taken from its file's header
  (kitty), its collection's per-theme credits, or its collection's license.
  A theme whose license can't be established as allowing redistribution is
  left out, and listed with the reason in `upstream/EXCLUDED.md`.
- **Duplicates** are matched on the name, lowercased, without punctuation
  or a trailing "theme"; Helix wins, then kitty, then Ghostty.
- **Terminal palettes** (kitty, Ghostty): panels and borders mix the
  background toward the foreground (about 4% and 12%), muted text about
  55%; the accent is the ANSI blue, or the cursor color if it's distinct;
  the selection is the palette's own or the background mixed 30% toward
  the accent; info, success, warning and danger are the ANSI blue, green,
  yellow and red.
- **The semantic palette** starts from Okabe–Ito (colorblind-safe), eight
  slots `thread-1` … `thread-8`. Each theme shifts their lightness (in
  OKLCH) until each has at least 3:1 contrast with the background. Thread
  colors, revision passes and knowledge states use it; knowledge states
  keep their icons.
- **Theme picker** ("Choose theme…": `Ctrl+K Ctrl+T`; `leader T`): every
  theme, bundled and user, with its mode, collection and author, filtered
  as you type. Moving through the list previews the theme live; Enter
  keeps it and writes `[theme] name` to `config.toml`; Escape restores
  the one before.
- **User themes.** "Import theme…" asks for a file (Helix `.toml`, kitty
  `.conf`, Ghostty), detects the format, converts it, writes it to
  `~/.config/longhand/themes/<slug>.toml` and applies it. Longhand theme
  files put there by hand load too; a user theme with a bundled theme's
  name wins. A file that can't be read is reported and skipped.
- **About themes** is a page of the manual, generated by `build.rs`:
  every bundled theme with its collection, author, license and upstream,
  and the excluded ones with the reason.
- **Prose typography** in `config.toml`, separate from the theme:

  ```toml
  [prose]
  font = "Literata"          # default: the platform's serif
  size = 17                  # px
  line_height = 1.6
  measure = 70               # characters per line, of the prose font
  paragraph_spacing = 0.5    # rows, between paragraphs (§5)
  ```

- Settled while building it:
  - **Where Ghostty's themes come from.** Ghostty keeps none of its own:
    its `build.zig.zon` pins a release tarball of
    [iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes)
    (`iterm2_themes`), whose `ghostty/` directory is what Ghostty ships.
    The snapshot takes the release tag Ghostty pins (checked: the
    tarball's files are the same as `ghostty/` at that tag), and
    `SOURCES.toml` records the Ghostty commit it was read from.
  - **Licenses, per collection** (`crates/longhand-theme/src/license.rs`):
    - *Helix* (repository MPL-2.0): a theme's own `# License:` comment,
      else a file in `runtime/themes/licenses/` named after it, else
      MPL-2.0. A few themes ported from GPL sources say so only
      upstream; those are recorded by hand after reading their sources
      (Modus, Kaolin, Naysayer, Emacs: GPL-3.0).
    - *kitty* (kitty-themes, GPL-3.0): a theme's `## license:` header,
      else the repository's GPL-3.0. 190 files have no header.
    - *Ghostty*: iTerm2-Color-Schemes is MIT as a collection, but its
      `licenses.yml` records research into each theme's own license;
      what it marks `unknown` or `nonfree` is left out (582 unknown, 18
      nonfree, and one theme missing from it). A theme it marks nonfree
      is left out of the other collections too (Monokai Pro: five Helix
      variants).
  - **Copyleft themes aren't bundled.** Compiled into the binary, a
    GPL, LGPL, AGPL or CC-BY-SA theme would put Longhand (Apache-2.0)
    under its terms, so those are left out like unlicensed ones (275,
    most of them kitty themes without a header). MPL-2.0 is file-level
    and its source ships in the repository, so Helix's themes are in.
    Anyone can still import a copyleft theme for themselves.
  - **Counts** at the first snapshot: Helix 189 bundled (29 left out),
    kitty 211 (273), Ghostty 488 (757); 888 in all, plus Longhand's two.
    Left out: 606 for their license, 275 copyleft, 10 Helix themes that
    can't be converted (they have no `ui.background` and show the
    terminal's own), 168 duplicates. `upstream/EXCLUDED.md` lists each
    with the reason, and "About themes" repeats it. A Helix theme whose
    parent (`inherits`) is left out is left out too. The snapshots hold
    only the bundled themes and the license files (4.6 MB).
  - **Legibility is enforced, not trusted.** Derivation keeps text at
    4.5:1 against the background (12 bundled themes have their
    foreground adjusted, e.g. Poimandres White), muted text at 4:1, the
    accent at 3:1, and selected text at 2.5:1 against the selection
    (trying smaller mixes toward the accent when a theme's own selection
    is too strong). A test checks every bundled theme.
  - **What derivation leaves to GPUI Kit.** Button variants
    (`button.primary.*` etc.) unless overridden; GPUI Kit derives them
    from the base colors. `chart.1`–`chart.5` are the semantic palette's
    first five slots.
  - **The semantic palette.** Okabe–Ito's black is `thread-8`; dark
    themes lighten it to a gray. Knowledge states: Suspects `thread-7`
    (yellow), Knows `thread-3` (green), Believes falsely `thread-2`
    (vermilion), Forgot `thread-4` (pink); Unaware is muted text.
    `theme::semantic_color("thread-N")` gives a slot's color, for
    revision passes.
  - **Picker.** The theme in use is listed first. Typing previews the
    top match, as moving does. Closing the picker any way but Enter
    restores the theme from before.
  - **Names.** `[theme]` names match exactly, else ignoring case and
    punctuation (`gruvbox_dark_hard` finds "Gruvbox Dark Hard"). An
    unknown name is reported in the status bar and Longhand's own theme
    for the appearance is used.
  - **The themes directory** (`$XDG_CONFIG_HOME/longhand/themes/`)
    holds Longhand theme files only; a Helix, kitty or Ghostty file put
    there is reported as needing "Import theme…". Import writes the
    converted theme with a comment naming the file it came from; a
    Helix theme's `inherits` is looked up beside the file, then among
    Helix's own themes (all of them, bundled or not). "Reload keymaps"
    reads the themes directory again too.
  - **Measure.** Characters are measured as the average advance of a
    sample of English prose (letters, spaces, punctuation) in the prose
    font at the prose size, as GPUI's text system shapes it; the column
    is `measure` of those plus the editor's padding. Entity and record
    sheets use the same width. `[prose] font` wins over the
    `LONGHAND_PROSE_FONT` variable, which wins over the built-in list of
    serifs. Size is clamped to 8–72 px, line height to 1–3, measure to
    20–200.
  - `cargo xtask shot --theme NAME` (repeatable) screenshots in a theme,
    through a private `XDG_CONFIG_HOME`.

### Help

- **In-app manual**: Markdown bundled into the binary, shown in its own view,
  and searchable through the same fuzzy finder. `F1` opens the section for
  the focused panel.
- **Tooltips** on every control, showing the keybinding for the active
  keymap.
- **Fuzzy search and filtering** everywhere a list appears.

**In the app (milestone 7).**

- **The manual** is Markdown in `crates/longhand/manual/`, one file per
  chapter, embedded in the binary. It is written for writers, not as a
  design record: how to do things, every command and setting, and the
  defaults (Harper's rules that are off, for instance). Chapters: Getting
  started; Writing (scenes, the three views, the Markdown dialect,
  autocorrect); Structure and the binder; Keyboard (presets, keymap files,
  pickers, the palette); The story bible; Annotations, spelling and
  grammar; Story records and views; Revision; Goals and progress; Agents
  (MCP, provenance, proposals, Review); Files and version control;
  Import and export (milestone 8); Appearance (themes, typography, focus mode); Configuration reference;
  About themes (generated).
- It opens as a read-only page in the editor area, rendered with GPUI
  Kit's Markdown view, with the chapter list beside it. Links between
  chapters work (`[pickers](keyboard.md#pickers)`).
- **Keys in the manual** are written as the command's name in braces,
  `{workspace::Save}`, and shown as its binding in the active keymap
  (`Ctrl+S`; `leader w` in Helix), or "not bound".
- **F1** (every preset) opens the section for the focused panel: a table
  from key context (SceneEditor, EntitySheet, Binder, Inspector,
  BottomPanel, the story views, record sheets, the calendar and type
  editors, Progress, the pickers) to a section. "Search the manual"
  (`Shift+F1`; `leader h`) is a picker over every section (chapter ›
  heading), matching headings and text; Enter opens it there.
- **Tooltips.** Every button and control has one; for a command it shows
  the binding in the active keymap, from one helper, so it follows
  keymap changes.
- When behavior changes, the manual changes with it (`AGENTS.md`).

Settled while building it:

- **The page is one Markdown view per section** (split at `##` and `###`
  headings), in one scrolled column, so a link to a heading scrolls there
  without changing GPUI Kit. Anchors are GitHub's (`#keymaptoml` for
  "keymap.toml"). The chapter list shows the open chapter's `##` sections
  under it. HTML comments in the source (the milestone-7 check marks) are
  not shown. External links open in the browser.
- **Where it is** is "chapter#section", kept in the UI state
  (`views.manual.location`), so the manual opens where it was left. In the
  binder's terms it is one item, `manual:`. Back and Forward return over
  followed links, chapter changes and F1 jumps.
- **Keys of its own** (`manual::*`, the `Manual` context; the page and
  chapter list are `ManualPage`, so letters still type in the find
  field). Standard: arrows, Page Up/Down and Space, Home/End, `[` and `]`
  for chapters, Alt+Left/Right for back and forward, Ctrl+F, F3 and
  Shift+F3 to find in the chapter, Escape to the binder. Helix and Vim:
  `j`/`k`, Ctrl+D/U, `g g` and `g e` (`G` in Vim), `/`, `n`/`N`, Ctrl+O/I,
  and the leader pickers. Find matches ASCII case-insensitively and
  highlights every match in the chapter.
- **A command's keys outside its context** (for the manual and tooltips)
  are looked up in typical places, in order: the prose editor (in normal
  mode for Helix and Vim), an entity sheet's prose, the workspace, then
  each panel and view; in the first place that has one, the last binding
  wins, as when pressed. Keys are written as typed: `Ctrl+Alt+V T`,
  `Space v t`, `g g`, `] r`, `Shift+F1`; a letter after a modifier or a
  chord prefix is upper case, modal sequences keep their case. Pickers show
  keys the same way.
- **The F1 table** (`manual::CONTEXT_HELP`, the innermost context wins):
  Picker → keyboard.md#pickers (the command palette →
  #the-command-palette); Manual → getting-started.md#getting-help;
  Progress → goals.md#the-progress-view; CalendarEditor, RecordSheet,
  TimelineView, KnowledgeView, ThreadGraph → their sections of story.md;
  TypeEditor → bible.md#entity-types; EntitySheet → bible.md#entity-sheets;
  SceneEditor → writing.md; Inspector → structure.md#the-inspector;
  BottomPanel → agents.md#review (annotations.md#spelling-and-grammar on
  the Diagnostics tab); Binder → structure.md#the-binder; anything else →
  getting-started.md. A test checks every entry names a real section.
  Pickers are dialogs outside the workspace, so F1 in one closes it and
  hands the workspace the picker's section.
- **Search the manual** matches section titles fuzzily, then sections
  whose text has every word of the query, with the words around the first
  shown in place of the detail. The Everything picker lists the sections
  too ("Manual"), after the novel's own items.
- **About themes** is generated by the theme crate; until it lands, a
  stub in `manual.rs` (`about_themes_markdown`).
- **Tooltips**: `keys::tooltip(label, action, cx)` gives "label (keys)";
  `keys::tip` makes a tooltip for an element that isn't a button. It
  replaces GPUI Kit's `tooltip_with_action`, which showed only a binding's
  first keystroke, and only in the context it was given.

---

## 9. Import and export

**Export**
- **Project archive**: the project folder zipped, without `.git` by default.
  It uses the `.longhand` extension and its own MIME type
  (`application/x-longhand`), so it opens with a double-click and is unpacked
  into a folder.
- **Manuscript**: produced natively, without Pandoc as a dependency:
  - DOCX in Standard Manuscript Format, plus ODT, via Rust writer crates
    chosen in milestone 8;
  - EPUB, built natively;
  - PDF, by generating Typst markup and compiling it with Typst embedded as a
    library;
  - a single Markdown file (Pandoc-compatible, so Pandoc can still be used
    by hand for anything else).

**Import**
- **Scrivener `.scriv`**: parse `.scrivx` for structure, convert the RTF
  documents into scenes, and map synopses and labels into frontmatter.
- **DOCX / Markdown**: an assisted split. The user chooses split rules
  (headings, scene-break markers) and previews the resulting chapters and
  scenes before importing.

**In the app (milestone 8).**

*The manuscript model.* Every export goes through one model,
`longhand_core::manuscript`, built from `structure.toml` and the scenes
with no GUI: a `Book` (title, byline, language, chapters) whose chapters
hold scenes, and whose scenes hold blocks. Blocks: paragraph, heading
(levels 2–6), block quote, scene break, centered block (`::: centered`),
footnote definition, raw (anything outside the dialect, kept verbatim).
Inlines: text, emphasis, strong, small caps (`[x]{.smallcaps}`), footnote
reference, raw. The parser is pulldown-cmark plus a small pass for the
Pandoc fenced divs and bracketed spans, which `markdown::spans` doesn't
recognize yet (the editor can use the same pass later). Footnote labels are
local to a scene; the model numbers them through the book, so two scenes'
`[^1]` don't collide. Each writer (Markdown, DOCX, ODT, EPUB, Typst for
PDF) takes a `Book` and options, and is tested on the model without files.

*What is exported.* The chapters and scenes of `structure.toml`, in order.
Scenes outside the structure are never exported. A **status filter**
leaves out scenes below a status (default: none left out; "Final only",
"Revised and up" are the common choices). Chapter titles are headings;
scene titles are not exported (they are the writer's labels), and
consecutive scenes of a chapter are separated by a scene break. Synopses,
annotations, revision marks and story records are never exported.

*Settings.* Per project, in `longhand.toml`, committed with the book:

```toml
[export]
byline = "M. K. Hale"           # the name on the cover; default: author
scene_break = "* * *"           # between scenes, except in a manuscript (#)
include = "draft"               # the lowest status exported; default: all
cover = "research/cover.jpg"    # the EPUB's cover image, optional
```

Per writer, in `config.toml`, because it is personal and isn't for the
project's history or its agents: the contact block of a standard
manuscript (`[export] legal_name`, `contact` as lines: address, email,
phone). Empty is allowed; the cover then has the byline only.

*The Export dialog* (`workspace::Export`, "Export…", `Ctrl+Shift+X`;
`leader x`) asks for the format and, for each, its few options, with the
filter; Export then asks for the file with the system save dialog, in the
folder used last (UI state), first `exports/` in the project. New
projects' `.gitignore` lists `exports/`; an existing project gets the line
the first time it exports there. The status bar reports "Exported 84,210
words to Harbour.docx", with the path in its tooltip. Exporting runs off
the UI thread; errors are reported, never half-written files (write to a
temporary file, then rename).

*Formats.*

- **Markdown**: one file, Pandoc-compatible. YAML metadata (`title`,
  `author`, `lang`), `# ` chapter headings, the scene break as `* * *`,
  fenced divs and bracketed spans as written, footnotes renumbered.
- **DOCX in Standard Manuscript Format**, with `docx-rs` (writer only;
  MIT, it reuses the `zip` the tree already has). Letter or A4 (from the
  locale, changeable), 1-inch margins; Times New Roman 12 pt, or Courier
  New (an option); double-spaced, half-inch first-line indents, no space
  between paragraphs. Cover page with no header: legal name and contact
  block top left, approximate word count top right ("about 84,000 words":
  nearest 1,000 from 10,000 words, nearest 100 below), title and byline
  centered halfway down. Every other page has the header "Surname / TITLE /
  page" at the right, with a real page-number field. Each chapter starts
  on a new page, a third of the way down, its title centered. Scene breaks
  are a centered `#`. Italics stay italics. "END" closes the manuscript.
  Block quotes are indented half an inch more on both sides; footnotes are
  Word footnotes.
- **ODT**, the same layout, written by hand (no crate writes ODT):
  `mimetype` first and stored, `META-INF/manifest.xml`, `meta.xml` (with
  the word count), `styles.xml` (page layouts, a first-page master for the
  cover, the header with `<text:page-number>`), `content.xml`.
- **EPUB 3**, written by hand (`epub-builder` would pull in another `zip`
  major and defaults to EPUB 2): `mimetype` first and stored,
  `container.xml`, the OPF (`dc:identifier` is `urn:uuid:` + the project
  id, `dc:language` from `[language] dialect`, `dcterms:modified`),
  `nav.xhtml`, one XHTML file per chapter, a small stylesheet (first-line
  indents, no indent after a heading or scene break, the scene break
  centered), the cover image if set. Footnotes are endnotes per chapter,
  linked both ways (`epub:type="noteref"`/`"footnote"`).
- **PDF**, by generating Typst markup and compiling it with Typst (0.15)
  embedded. Two layouts: **Book** (a reading copy: 5.5 × 8.5 in or A5,
  Libertinus Serif, running heads, chapter openings on a new page) and
  **Manuscript** (the DOCX layout above, in Courier Prime, OFL, bundled).
  Typst is a large dependency (about 135 crates the tree doesn't have) and
  its embedding API changes with every minor release, so it lives in its
  own crate, `longhand-pdf`, which the app uses behind the `pdf` cargo
  feature (on by default). `longhand-core` and `longhand-mcp` never build
  it. Without the feature the dialog doesn't offer PDF.

*Project archive.* "Export project archive…" (`workspace::ExportArchive`)
zips the project folder into `<Title>.longhand`: the files under one
folder named like the project's, without `.git` unless "Include history"
is checked, and never `exports/`. Opening a `.longhand` (Open project…,
the command line, or a double-click) asks where to unpack it (default:
beside the archive, in a folder named after it; an existing folder is
never overwritten, " (2)" is added), unpacks, starts a git repository if
the archive had none (first commit "Unpacked from Harbour.longhand") and
opens the project. The project id is kept: it is the same book. Entries
that would land outside the folder (`..`, absolute paths, links) are
refused. Desktop integration: `longhand install-desktop` writes a desktop
entry and a shared-mime-info package for `application/x-longhand`
(`*.longhand`) and `longhand.toml` under `~/.local/share` and runs
`update-mime-database` and `update-desktop-database`; the manual explains
it. On Linux only, for now; other systems are for packaging.

*Import.* Both kinds of import first build a plan (chapters, scenes with
their Markdown and metadata, notes, research files, and warnings) without
touching anything, show it, and only then write it. Scenes get ids from
their titles like new scenes do. The import is one commit ("Imported 42
scenes from Harbour.scriv").

- **Scrivener** (`app::ImportScrivener`, "Import Scrivener project…", on
  the welcome screen and in the palette) makes a **new project**. It reads
  the `.scrivx` with `roxmltree`, Scrivener 3 (`Files/Data/<UUID>/`) and 2
  (`Files/Docs/<n>.rtf`) alike, picking the layout from the ids the binder
  actually has. The Draft folder becomes the manuscript: each top-level
  folder, or text with children, is a chapter (its own text, if any, is
  its first scene); its texts are scenes, deeper levels flattened into it
  in order; each top-level text with no children is a chapter of one
  scene. Folders that hold only folders (parts) are flattened, their
  titles lost, with a warning (structure has no parts yet). Synopsis →
  `synopsis`; status → `status` when its name matches one of ours
  (otherwise `scrivener_status`, kept), label → `label`;
  `IncludeInCompile = No` → `compile: false`, kept and warned about.
  Document notes become `notes/<scene>.md`. The Research folder: texts to
  `notes/`, other files (images, PDFs) copied to `research/`, keeping the
  folder tree. Trash is skipped. RTF goes to Markdown through our own
  converter (no crate handles Scrivener's RTF: code pages, `\uN` with
  `\ucN`, Cocoa line breaks, pictures to skip): paragraphs, italic, bold,
  page breaks dropped, typographic characters kept as Unicode; anything
  else is plain text. Inline comments and footnotes in the RTF are dropped
  with a warning for now.
- **DOCX or Markdown** (`workspace::ImportManuscript`, "Import
  manuscript…") adds chapters to the **open project**, after the last
  chapter (a new project is New project… then this). DOCX is read with our
  own forgiving reader over `word/document.xml` and `styles.xml` with
  `quick-xml` (docx-rs's reader hangs on some damaged files): paragraphs,
  heading levels from the style's outline level, italic, bold, page
  breaks, centered paragraphs, block quotes from Quote styles, footnotes.
  The **split** view (in the editor area) shows the rules on the left and
  the result on the right, updated as the rules change: chapters start at
  a heading of level 1 (or 2), or at a line matching a pattern ("Chapter
  12", "XII"); scenes start at a scene-break line (`***`, `* * *`, `#`,
  a centered short line of symbols), at a heading one level down, or at a
  page break. Chapter titles come from the heading or line that starts
  them; scene titles from a scene heading, or "<chapter> – <n>". Each
  chapter and scene shows its word count and first words; Import writes
  the result.

*Agents.* No MCP tools for import and export in this milestone.

*Testing.* Writers have golden tests over a small `Book` (the XML parts
compared after normalizing). Opt-in tests run `epubcheck` and LibreOffice
(`soffice --convert-to pdf`) when installed, to catch files that are
well-formed but rejected. The sample project gets a footnote, a centered
block, small caps and a block quote; `cargo xtask` gains `export
<format>` (export the sample headlessly, for looking at the files) and
fixtures for imports: a small Scrivener 3 and Scrivener 2 project and a
DOCX, made by hand.

**Settled while building it (milestone 8).**

- *Manuscript model.* `[language] dialect` holds a spelling name
  (`british`), so `Book.language` maps it to a tag (`en-GB`); a value
  shaped like a tag is kept, anything else is `en-US`. Soft line breaks
  are spaces; empty quotes and centered blocks are dropped. Fenced divs are
  found at the top level and in block quotes, not in lists or footnotes;
  a span of another class than `smallcaps` stays raw. A `#` alone on a
  line is a scene break (CommonMark reads it as an empty heading).
  `BookOptions { min_status: None }` keeps every scene;
  `BookOptions::for_project` gives the project's `[export] include`.
- *Markdown.* Thematic breaks are written as they are, any other scene
  break as an escaped paragraph (`\#`). A footnote reference with no
  definition is written escaped, so it can't take another scene's number.
  Straight quotes and `--` aren't escaped: Pandoc's smart typography may
  act on them.
- *All three manuscripts (DOCX, ODT, PDF) agree.* The cover is unnumbered
  and the first page of text is page 1. Every paragraph is indented, the
  first after a title or break too. The running head is "Surname / TITLE /
  n", the title in capitals, shortened past 30 characters (subtitle, then a
  leading article, then whole words). The cover shows the title as typed
  and "by <byline>", left out when the byline is empty. Headings inside a
  scene are centered paragraphs, level 2 bold and deeper italic; chapter
  titles are real level-1 headings (navigation panes, PDF bookmarks). Raw
  blocks are plain text with their line breaks. Footnotes are single-spaced.
  In a PDF manuscript, small caps are capitals (Courier Prime has none).
- *DOCX.* `docx-rs` is vendored (`vendor/docx-rs/LONGHAND.md`) for small
  caps, the footnote mark (`w:footnoteRef`, without which Word shows no
  number), core properties (title, creator, language) and `w:lang`. The
  created and modified dates are the export time.
- *ODT* is ODF 1.2, with a `settings.xml` so LibreOffice keeps the space
  above a chapter title at the top of a page; `meta:word-count` is exact.
- *EPUB.* Each chapter's notes are `<aside epub:type="footnote">` in an
  endnotes section at its end, linked both ways; a second reference to a
  note gets its own id. Navigation labels are English.
- *PDF.* Typst 0.15.1 with `typst-assets`' fonts (no typst-kit, no system
  fonts, no network) and Courier Prime 3.018 (OFL, `crates/longhand-pdf/
  fonts/`). Every text the writer typed is emitted as a Typst string, never
  parsed as markup. No creation date, so the same book gives the same
  bytes. Book layout: page numbers run from the title page, chapters open
  on odd pages, no running head on openings or blanks. Comemo's cache is
  evicted after each export.
- *Archive.* Symlinks, special files and non-UTF-8 names are skipped and
  listed (`ArchiveSummary::skipped`). Unpacking treats a history from an
  archive as untrusted: its `.git/config` is replaced by a fresh default
  (remotes aren't carried over), and `hooks/`, `info/attributes`,
  `config.worktree`, `worktrees/`, `commondir` and object alternates are
  left out; a `.git` that is a file starts a fresh history.
- *Scrivener.* A missing `IncludeInCompile` means not compiled (Scrivener
  writes it only when checked; seen in real 2.x and 3 projects, not
  documented). Status names: To Do → idea; In Progress, First Draft →
  draft; Revised Draft → revised; Final Draft, Done → final; ours match
  without case; others go to `scrivener_status`. A sub-folder's title is
  kept as `scrivener_folder` on its first scene. Footnotes and inline
  annotations are escaped text in Scrivener's RTF (`{\Scrv_fn=…}`), and
  comments are `scrivcmt://` links; all are counted and dropped. A Scrivener
  import makes two commits ("Created project", then "Imported …").
- *DOCX reader and split.* A pattern with letters also matches "Chapter
  12: The Return" (the whole line is the title); a bare `#` pattern never
  does, and Roman numerals must be well formed, so "Mix" isn't one. With
  no chapter start at all, the text is one chapter "Chapter 1"; text
  before the first is "Front matter"; headings above the chapter level
  ("Part One") are left out with a warning. Bold and italic from a
  heading's or quote's paragraph style are ignored. Table of contents and
  hidden text are skipped; tables become paragraphs. A scene's own notes go
  to `notes/<id>.md` under a link back to it.
- *In the app.* Page size defaults from the locale (Letter in the US,
  Canada and most of Latin America). `install-desktop` also registers
  `application/x-longhand-project` for `longhand.toml`. Because the Linux
  portal can't pick files and folders together, "Open project archive…"
  is its own command. The folder watcher ignores `exports/`. The welcome
  screen has its own palette. The book is built on the UI thread
  (`Project` isn't `Clone`) and written on a background one.

---

## 10. Milestones (proposed)

| # | Milestone | Contents |
|---|---|---|
| 0 | Skeleton and spike | GPUI Kit window, open/create project, manifest, binder; **prose editor spike** — *done* |
| 1 | Writing | Scene editor (three views), structure editing, word counts, autosave, git auto-commit — *done* |
| 2 | Keyboard | Keymap system, Helix and Vim presets, pickers, command palette, prose text objects — *done* (annotation picker moves to milestone 4) |
| 3 | Bible | Entity types and sheets, auto-linking, inspector — *done* (`link`/`no-link` overrides move to milestone 4) |
| 4 | Annotations | Comments, suggestions, link overrides, re-anchoring, Harper; gutter, overview ruler and spacing in the prose editor (vendored GPUI Kit, §5) — *done* (paragraph spacing of less than a row moves to milestone 7) |
| 5 | Agents | `longhand mcp`, AGENTS.md/.mcp.json generation, provenance, proposals, Review panel, watching the project folder — *done* (timeline, knowledge and thread tools, and `list_stale`, move to milestone 6; History is unscheduled) |
| 6 | Story views | Calendars, timeline, knowledge matrix, thread graph, staleness; their MCP tools (`get_timeline`, `get_knowledge`, `get_threads`, `upsert_event`, `upsert_fact`, `upsert_thread`, `list_stale`) — *done* (a thread graph drawn to scale, with zoom, is unscheduled; long values in the inspector's detail rows are cut off instead of wrapping, for milestone 7) |
| 7 | Polish | Themes (bundled kitty, Ghostty and Helix collections, theme picker, user import), manual, stats and goals, revision passes, focus mode, typewriter scrolling, typographic autocorrect, paragraph spacing in the prose editor, wrapping long values in the inspector — *done* |
| 8 | Interchange | The manuscript model; export to Markdown, DOCX and ODT (Standard Manuscript Format), EPUB 3, PDF (Typst, book or manuscript); the `.longhand` project archive and desktop integration; Scrivener import; DOCX and Markdown import with an assisted split — *done* (parts in the structure, imported footnotes and comments, and History, remotes and adding images are unscheduled) |

---

## Risks

These need to be checked early, mostly as part of the milestone 0 spike.

1. **Prose editor.** Spike done in milestone 0; see
   [`docs/spikes/prose-editor.md`](spikes/prose-editor.md). GPUI Kit's
   Milestone 1 settled it: all three views use one GPUI Kit `TextareaState`,
   with hidden markers as inline tokens. Milestone 4 moved it to the
   code-editor mode (`EditorState`) for the overview ruler and spacers.
   `gpui-base` is vendored since milestone 2 (block caret, tokens in the code
   editor; `vendor/gpui-base/LONGHAND.md`). Milestone 7 added rows of
   different heights, for paragraph spacing (§5).
2. **Git push.** Push runs the system `git` binary (see §7). If `gix`'s own
   push support turns out to be mature enough, that could change later; it
   isn't needed for anything else.
3. **Lossy WebP encoding.** The `image` crate only writes lossless WebP.
   Lossy WebP needs libwebp, through the `webp` crate (a C dependency). If
   that's a problem, JPEG becomes the default.
4. **Re-anchoring annotations after edits made outside the app.** Fuzzy
   matching can't be perfect, so the orphaned-annotation UI has to be good,
   not an afterthought.
5. **Typst as a library.** It is a large dependency and its embedding API
   changes between versions. It could be put behind a cargo feature.
   *Milestone 8:* Typst 0.15 lives in its own crate, `longhand-pdf`, behind
   the app's `pdf` feature (§9). Its embedding API has broken at every
   minor release (0.13, 0.14, 0.15), so expect a small port every few
   months; the `World` is ours (about 150 lines), with no wrapper crate.
6. **Theme licenses.** The kitty, Ghostty and Helix theme sets are collections
   of themes by many authors, under several licenses. Redistribution needs to
   be checked per theme, and attribution kept, before they are bundled.
   *Milestone 7:* checked per theme from what each collection records
   (headers, Helix's license files, iTerm2-Color-Schemes' `licenses.yml`),
   plus by hand for a few Helix themes ported from GPL sources; what can't
   be established, and copyleft themes, are left out and listed
   (§8, Themes). Residual risk: the per-theme records are the collections'
   own, not legal review, and a theme's header can be wrong; a theme's
   name and author are kept in "About themes", and `cargo xtask themes
   update` redoes the check on every refresh.
7. **Harper coverage.** English only; rules tuned for fiction (dialogue,
   deliberate fragments) may need configuration, or a vendored fork.
