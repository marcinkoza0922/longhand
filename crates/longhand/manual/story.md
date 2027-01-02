# Events, facts, threads and views
<!-- keywords: story, the story, story records, views, plot, plotting, chronology, worldbuilding, timeline, progress, knowledge, knowledge matrix -->

Alongside your scenes and other Codex entries, Longhand keeps four kinds of
story information:

- **Events** (`codex/events/*.md`): first-class Codex entries for things that
  happen in the story's world, with a story time, location, participants,
  threads, depicting scenes, and full prose notes.
- **Facts** (`codex/facts/*.toml`): atomic canonical claims (including lazily
  promoted Codex field values) and who knows them when.
- **Threads** (`threads/*.toml`): plotlines and subplots across scenes,
  sections, and events.
- **Issues** (`issues/*.toml`): problems noticed in the story, such as a
  contradiction or a loose end (see [Issues](#issues)).

Dates are counted in a [calendar](#calendars), which is part of the Codex.

In the binder, **Events** sits right alongside **Characters** and **Locations**
under **Codex** (sorted in story order). Below a **World** divider sit
**Timeline**, **Knowledge Matrix**, and **Calendars**; **Timeline** and
**Knowledge Matrix** are always visible even when empty. **Issues** sits under
**Editorial**, and **Threads** is a manuscript view alongside **Corkboard**,
**Outline**, and **Draft**. Items written from scenes that have changed since
are marked "● stale".

## Switching views
<!-- keywords: views, switch view, dashboard -->

Open views from the binder, the **View** menu, or with their keys:

| View | Where | Key |
|---|---|---|
| [Timeline](#the-timeline) | **Codex** tab › **Timeline** (or **View** menu) | {workspace::OpenTimeline} |
| [Knowledge Matrix](#the-knowledge-matrix) | **Codex** tab › **Knowledge Matrix** (or **View** menu) | {workspace::OpenKnowledge} |
| [Threads](#the-thread-graph) | Manuscript header (**Threads**) or **View** menu | {workspace::OpenThreads} |
| [Issues](#issues) | **Story › Issues** | {workspace::OpenIssues} |
| [Progress](goals.md#the-progress-view) | **View › Progress** | {workspace::OpenProgress} |
| **Choose story view…** opens a quick view picker. | | {workspace::OpenStoryView} |

Each view stays as you left it (its order, filters, scroll and selection)
while you are in another one or in a scene. The inspector shows what is
selected in the view.

When the header is short of space, the key hints and then the group labels
disappear. Hover over the information icon to read a summary that doesn't
fit. In a very narrow pane you can scroll the header sideways.

In the binder:

| Click | Opens |
|---|---|
| **Timeline** | The timeline |
| **Knowledge Matrix** | The knowledge matrix |
| An event under **Codex › Events** | Its Codex entry (fields + prose notes) |
| **Issues** (under **Editorial**) | Feedback across the project |

## Calendars
<!-- keywords: dates, fantasy calendar, custom calendar, weekdays, julian, chinese, hebrew, islamic, persian, holidays, festivals -->

Every date in a project is counted in a calendar. A novel set in our world
starts with the Gregorian calendar built in. To add another real-world
calendar or invent one for your world, click **+** on **Codex** and choose
**Calendar** (or run **New calendar…** from the **Codex** menu, the command palette,
or the Calendars row).

You can choose from:

- **Fictional / custom calendar**: define your own day length, number of days
  in a week, months and total year length, leap-year rule, syncing, and
  in-universe holidays or multi-day festivals.
- **Real-world & historical calendars**: **Gregorian**, **Julian**, **Chinese
  (Lunisolar)**, **Hebrew**, **Islamic (Hijri)**, **Persian (Solar Hijri)**
  and **French Republican**. All real-world calendars have 24-hour days and
  sync automatically with Gregorian and with one another — so a story set in
  medieval China can use the Chinese calendar while showing exact Gregorian
  and Julian equivalents at a glance.

### The calendar editor

A calendar opens in the **Visual** editor. Choose **TOML** to edit the raw
file by hand. **Date converter & sync** sits beside the editor or below it
in a narrow pane. You can scroll each area separately.

- **General & day length**: set the calendar's name (fictional calendars only;
  built-in real-world calendars keep their fixed name), era label (such as `AC`
  or `AH`) and day length in hours.
- **Week structure**: add or remove days in a week, name each weekday, and
  choose the weekday of year 1, month 1, day 1.
- **Year & months**: see the total days in a year, use **Quick setup** to
  apply uniform month lengths or split a total year length evenly across
  months, and add, rename, reorder or resize individual months.
- **Leap years**: optionally add extra leap days to any month on a repeating
  cycle (`every`, `except every`, `unless every`).
- **Sync with another calendar**: align any date in a fictional calendar with
  any date in another calendar (for example `1182-01-14 = 2024-03-21`). Both
  calendars must share the **same day length**; calendars with a different
  number of hours per day cannot be synced.
- **Important dates & holidays**: kept slightly out of sight in a collapsible
  section. Expand it to add your own annual or one-time holidays and multi-day
  festivals (such as a 7-day festival) at the top, or view curated built-in
  holidays (with synced Gregorian dates on non-Gregorian real-world calendars)
  below.
- **Date converter & sync**: enter any date to see its weekday,
  equivalent dates in every synced calendar, and any holidays falling on that
  day, along with the month list for that year and timeline placement.

While the calendar has a mistake, it isn't saved and keeps its last valid
file. {calendar_editor::GoToProblem} switches to TOML mode and moves the
cursor to the problem.

The built-in Gregorian calendar opens read-only; click **Make editable copy**
in its header to save `codex/calendars/gregorian.toml` in your project.

### Writing a calendar

A calendar is a file in `codex/calendars/`:

```toml
name = "Calder Reckoning"
epoch_label = "AC"         # written after the year: "14 Thaw 1182 AC"
hours_per_day = 24         # an hour is always 60 minutes
weekdays = ["Firstday", "Tideday", "Midweek", "Marketday", "Restday"]
first_weekday = "Tideday"  # the weekday of the first day of year 1
epoch = { date = "1-01-01", at = "803-03-21", calendar = "gregorian" }

[[month]]
name = "Thaw"
days = 30

[[month]]
name = "Seedfall"
days = 31

[leap]
every = 4                  # years divisible by 4…
except_every = 100         # …except those divisible by 100…
but_every = 400            # …but including those divisible by 400
month = "Thaw"
extra_days = 1

[[holiday]]
name = "Festival of Tides"
month = 1
day = 14
days = 7
note = "Seven days of harbour bonfires."
```

- For real-world presets, set `system` to `gregorian`, `julian`, `chinese`,
  `hebrew`, `islamic`, `persian` or `french_republican`; months and weekdays
  are supplied automatically.
- For fictional calendars (`system = "custom"`, the default), `name` and at
  least one `[[month]]` are required; month and weekday names must differ.
- `epoch` aligns `date` in this calendar (default `1-01-01`) with `at` in
  another calendar that has the same `hours_per_day`.
- `[leap]` adds `extra_days` to `month` in leap years. `except_every` and
  `but_every` refine the rule as the Gregorian calendar does.
- `[[holiday]]` marks an annual or one-time (`year = …`) date or multi-day
  festival (`days = 7`) with an optional `note`.
- Years can be 0 or negative; year 0 is the year before year 1.

When edited in TOML mode, comments and layout are kept as you typed them.

### The default calendar
<!-- keywords: real dates, standard calendar -->

Dates are shown in the project's **default calendar**, set on the
Timeline page of [Manuscript settings](settings.md#manuscript-settings), or in
`longhand.toml`:

```toml
[timeline]
calendar = "calder"
```

Without it, the default is the Gregorian calendar. A date written in
another calendar is shown in the default one, with its own calendar named
in brackets.

## Times
<!-- keywords: time of day, duration, chronology -->

Scenes, events and dates in the Codex all use the same kind of time.
Wherever you type one (an event's **Time**, a scene's time in the
inspector or the [outline](planning.md#the-outline)), it is a single line.
The button beside the field [chooses one](#choosing-a-date) instead.

| You type | It means |
|---|---|
| `14 March 1182, 18:00` or `1182-03-14T18:00` | a moment |
| `14 March 1182`, `March 1182`, `1182` (or `1182-03-14`, `1182-03`) | a whole day, month or year |
| `3 – 5 March 1182`, or `1182-03 to 1182-05` | from the start of one to the end of the other: "spring of 1182" |
| `after the-wedding + 2d` | two days after the event or scene `the-wedding` |
| `before the-letter - 1d 6h` | a day and six hours before it |
| `after event:the-wedding` | the same time as the event, when a scene has the same ID |

Offsets are numbers with `w` (weeks), `d` (days), `h` (hours), `m`
(minutes) or `s` (seconds), and may be combined: `1d 6h`. A relative time
keeps the length of what it refers to, so "two days after the wedding" is a
whole day if the wedding is.

Months are your calendar's own: with the calendar above, `14 Thaw 1182 AC`.
The era can be left out, and so can the end of a long month's name, as in
`14 Sept 1182`. A month that only another of your calendars has is read in
that calendar. When you come back to the field, the date is in numbers,
which is how it is kept in the file.

At the end you can add:

- `in <calendar>` for a date written in another calendar:
  `1182-03 in calder`.
- A label in double quotes, shown instead of the dates:
  `1182-03 to 1182-05 "spring of 1182"`.

Under the field, Longhand shows the date as it resolves, or what is wrong
with it. An empty field means no time.

### Choosing a date
<!-- keywords: date picker, pick a date, calendar button, time panel, set time -->

The button with a calendar, beside a scene's or an event's **Time** and a
Codex entry's dates, opens a panel where you choose instead of type:

- **On a date**: the calendar (defaulting to Gregorian if no calendar has been
  added to the Codex), the required year (`*`), and optionally the month, day
  and hour from your calendar's own.
- **Between**: the same for two dates, from the start of one to the end of
  the other.
- **After or before**: an event or a scene, found by name, and by how many
  weeks, days, hours and minutes. With none of those, it is right after or
  right before. If what you choose moves in time, this moves with it.

The line at the bottom shows the date it comes to. **Set date**, or `Enter`
in a field, writes it in the form, as if you had typed it. A Codex entry's
date is always on a date.

## Events, facts and threads
<!-- keywords: plot points, secrets, clues, subplots, storylines -->

Make them with **New ▾** at the top of a view, with **New event…**, **New
fact…** and **New thread…** from the command palette, or with **+** on
**Events** in the binder. **New fact…** opens the visual structured fact builder
(or switch to **Freeform** for a single custom sentence). You can also click
**Add…** inside a Codex entry's **Relationships**, **Likes & dislikes**,
**Places**, or **Affiliations** sections to open the modal directly, click any
fact tag to edit it, or click the **eye** icon beside any canonical Codex field
to lazily promote it into a tracked fact.

Open an event from **Codex › Events**, the Timeline, or the Thread Graph; open a
fact from any Codex entry's **Facts** / **Knowledge** section or from the
Knowledge Matrix; open a thread from the Thread Graph or inspector.

Hover over a shortened file path below the title to see the full path.

### Event, fact and thread forms
<!-- keywords: record sheets -->

**Event** entries open as full Codex entries (fields at the top, free-form prose
notes below, scrolling as one document): **When** (see [Times](#times)),
**Location** and **Participants** (Codex entries), **Leads to** (events it
causes), **Depicted in** (scenes that show it on the page), **Threads**,
**Summary**, and **Facts** about the event. Event titles do not auto-link in
manuscript prose by default, though any explicit **Aliases** do.

**Threads** and **Facts** open in their own form, saved after a pause like
a scene. At the top: its title, its kind and ID, and who wrote it; if it
is stale, the scenes that changed and **Mark up to date** (see
[Staleness](#staleness)).

**Thread**: Title; **Kind** (Main plot, Subplot or Arc; a new thread is a
subplot); **Color** (Automatic, or one of eight colors); Summary; **Events**,
numbered in the
thread's order, each with its date, and with buttons to move it up or down
or remove it. Choose **Add event…** and add the thread to **Threads** on
the event. An event appears in the thread once both links are in place.
Under **Unlinked events**, choose **+** to finish linking an event that
already names this thread. Removing either link ends membership. A scene
can still belong through its own tags or a folder.

**Fact**: the statement (auto-generated from live entry names for structured or
field-backed facts, or custom phrasing); optional **Codex field** link when
lazily promoted from a canonical Codex field; optional **Structure** (`Subject →
Relation → Target` with an optional qualifier such as *father* or *older
sister*); optional **Active during** span (`From` / `Until` a scene, event or
date — when a fact changes over time, click the calendar icon on a Codex row to
end the old fact and optionally start a replacement at the same story point);
**Truth** (True or False: a fact can be a lie that characters believe);
**About** (Codex entries this fact describes — multi-subject facts appear
automatically on every listed entry); and **Who knows**: for each character (or
**The reader**, for dramatic irony), the changes in what they know:

- the **state**: Unaware, Suspects, Knows, Believes otherwise or Forgot;
- **when**: from the start, on a calendar date, at a scene, or at an event (click to choose);
- what they believe or suspect instead, who or what they learned it from
  (typed, or **Entry…** to pick one), and an optional **Note**.

Project-specific relations can be added inline via **Custom relation…** in the
fact builder and are stored in `codex/predicates.toml`.

**Change…** adds a change to a character, **Add character…** adds someone
(unaware from the start), and × removes a change or a character. A
character keeps at least one change; to take them out, remove the
character.

References are chips: click one to open it, × to remove it, and **Add…**
to pick another with a fuzzy picker, or [make
it](keyboard.md#making-what-isnt-listed).

Editing one that an agent wrote makes it yours (see
[Provenance](agents.md#provenance)).

### Keys in the forms

- Tab and Shift+Tab move between the fields and buttons.
- {record_sheet::FocusForm} goes to the first field.
- Escape leaves a field for the form; Escape again goes back to the binder.
- With an item of a list focused (Tab to it): {record_sheet::MoveItemUp}
  and {record_sheet::MoveItemDown} move one of a thread's events up and
  down its order, and {record_sheet::RemoveItem} removes it.

### A scene's place in the story
<!-- keywords: scene time, when a scene happens, chronology -->

The inspector shows a scene's **Time** (typed or [chosen](#choosing-a-date), with the date under
it; a scene with no time of its own takes it from the events it shows), its
**Threads** (chips; **Add…** puts the scene in a thread), the **Events
shown** in it, and what is **Based on this scene**.

For an event, fact or thread, the inspector shows its details and
**Referenced by**: everything that refers to it.

### Renaming, changing IDs, deleting

As for the Codex's entries, from the binder's context menu or with the
event, fact or thread selected:

- **Rename…** ({workspace::RenameItem}) puts the cursor in the title if it
  is open, or asks. Renaming a calendar changes its `name`.
- **Change ID…** ({workspace::ChangeItemId}) renames the file and updates
  every reference to it (in scenes, events, facts, threads and
  `longhand.toml`).
- **Delete…** ({workspace::DeleteItem}) commits a snapshot first and says
  how many references are left pointing nowhere. If you delete the default
  calendar, dates are shown in the Gregorian calendar until you name
  another in `longhand.toml`.

## The timeline
<!-- keywords: chronology, order of events, flashbacks -->

Choose **Open the timeline** ({workspace::OpenTimeline}). To date a scene,
select it and set **Time** in **Details**. Time runs
down the page, one row per event or dated scene, with the date, the gap
since the row before ("3 days later") and, for a scene, its place in the
book ("Ch 2, sc 1").

It has three **orders**; {timeline_view::CycleOrder} switches between them,
or click one in the header:

- **Story**: in the order things happen. A scene told out of sequence is
  marked as a **flashback** or **flash-forward**. Events and scenes known
  only to a year, a month or a range are drawn as bars down to where they
  end. At the end, **Undated** lists what has no time yet, and
  **Unresolved** what has a time that doesn't work out (with why).
- **Reading**: in the order of the manuscript, each event after the first
  scene that shows it. **Not in reading order** lists events no scene
  shows, and scenes outside the manuscript.
- **Both**: the scenes in story order beside the same scenes in reading
  order, joined by lines, so you can see the shape of a non-linear book.
  Left and Right choose the column that Up and Down move in.

When changing orders moves the selected item, it briefly highlights in
its new position.

**Lanes** ({timeline_view::CycleLanes}) add columns: none, one per POV
character (a filled marker for the scene's POV, a ring for an event the
character takes part in), or one per thread, in its color.
**Both** keeps your lane choice for when you return to **Story** or
**Reading**. You can change lanes in either single order.

In a narrow pane, look above each title for its date and chapter.
In **Both**, dates appear on the story side and scene positions on the
reading side.

Up and Down (`j` and `k` in Helix and Vim) select a row, Page Up and Page
Down move a page, Home and End go to the ends (`g g` and `g e`, or `G` in
Vim). {timeline_view::OpenSelected} opens the selected event or scene, and
Escape goes back to the binder. A click selects a row; a double click
opens it. The inspector shows the selected row.

## Continuity in a scene
<!-- keywords: POV, point of view, dramatic irony, secrets, reveal, reader, flashback, who knows what, evidence, track this scene -->

Does Mara already know who her father is? Open a scene or select it on the
corkboard or outline. Once the novel has a [fact](#event-fact-and-thread-forms),
**Continuity** on the **Story** tab of the [inspector](structure.md#the-inspector) shows what
the POV character and **The reader** know through that scene.

In the sample novel, open *The Audience*. Mara suspects the truth.
The reader knows it. Click *The Summer House* beside the reader’s answer
to revisit the reveal. Click the statement to edit the fact.

- The POV follows story time. If the scene has no usable date, Longhand
  says so and uses manuscript order. Choose a POV to see their answer.
- The reader follows manuscript order, even in a flashback. An event
  counts at the first scene that shows it. An unplaced scene has no
  reading position.
- **Unknown** means there’s no answer on file or a change can’t be placed.
  **Unaware** means there is a history and the person doesn’t know yet.
  **Conflicting states** means two different answers took effect at the
  same step. Check the changes in the fact’s form.

Continuity starts with facts relevant to the scene—changes here, conflicts,
stale or tracked facts, and active knowledge involving the scene's POV or
mentioned entries—and offers **Show all** for the rest. Expand a fact's
sources link to inspect its other source scenes, or choose **Track** to watch
the current scene's prose for staleness. To try this with your own novel,
create a fact and give the character and **The reader** their own changes.
An agent is optional.

## The knowledge matrix
<!-- keywords: who knows what, secrets, reveals, clues -->

Open it from **Codex › Knowledge Matrix** or with **Open the knowledge matrix**
({workspace::OpenKnowledge}). It tracks what characters know about existing
Codex facts (rows) across characters (columns), with the reader's column at the
right. In a narrow pane, the fact label shrinks to keep a character in
view. In the smallest panes the reader scrolls with the other characters.
Use the arrow keys to move between cells and read the selected fact below.

Click **Select fact…** to find a saved fact and briefly highlight its row. To track a Codex field
(such as a character's alias) or an event, choose a row marked **Create
fact…**. Review the statement and click **Create fact** to save it.
In an empty matrix, start with **Create fact…**.

Click **Add character…** to add a character or the reader and choose what
they know. The inspector follows the same position and order as the grid.
Each cell shows what that character knows of the fact at the current point
in the story, as an icon and a word: unaware, suspects, knows, mistaken (believes
otherwise) or forgot. A cell where the reader knows more than the character has
a dashed outline: dramatic irony. Facts whose subjects have been removed stay
visible marked **Unlinked**. A legend under the grid explains the marks.
When space is short, choose **Show legend** to see the key and **Show
history** to return to the selected cell’s details. Scroll there for more.

### Stepping through the story

The **scrubber** above the grid is the current point: the start, a scene
or an event, with its title, chapter and date. Step through it in
**reading order** or **story order** ({knowledge_view::SwitchOrder}):

| | Keys |
|---|---|
| **Knowledge: step forward** | {knowledge_view::StepForward} |
| **Knowledge: step back** | {knowledge_view::StepBack} |
| **Knowledge: go to the start** | {knowledge_view::FirstStep} |
| **Knowledge: go to the end** | {knowledge_view::LastStep} |

A cell whose state changes at this step is highlighted. Click the track
under the scrubber to jump.

### Setting what a character knows
<!-- keywords: learns, finds out, reveal -->

Move between cells with the arrow keys (`h` `j` `k` `l` in Helix and Vim);
Ctrl+Home and Ctrl+End go to the first and last fact (`g g` and `g e` in
Helix, `g g` and `G` in Vim). The selected cell's
history is listed under the grid.

- {knowledge_view::Activate} on a cell opens a menu of states; the one you
  choose takes effect at the scrubber's step.
- Or set it directly: {knowledge_view::SetUnaware} unaware,
  {knowledge_view::SetSuspects} suspects, {knowledge_view::SetKnows} knows,
  {knowledge_view::SetBelievesFalse} believes otherwise,
  {knowledge_view::SetForgot} forgot.
- {knowledge_view::RemoveChange} removes the change at this step.
- Escape closes the menu.

Left from the first column selects the fact itself; Enter then opens it.
{knowledge_view::OpenFact} opens the selected fact from any cell, and
{knowledge_view::OpenCharacter} the column's character.

A change that can't be placed in the current order (at an event no scene
shows, or a scene with no time) has a warning mark in its cell; the
history says why.

## The thread graph
<!-- keywords: plot lines, storylines, swimlanes -->

Choose **Threads** above the manuscript or use **Open the thread graph**
({workspace::OpenThreads}). Each row follows one thread. Choose **New ›
New thread…** to start one. Select its title to see its summary and
where it last appears. A warning mark means the thread is stale.

**Rename…** and **Delete…** apply to the selected scene, event or thread.
To act on a chapter, select it in the binder.

Choose **Scenes** for manuscript order or **Events** for story order.
Switch between them with {thread_graph::ToggleMode}. Try selecting *The Summer
House* in the sample novel and switching to Events. The selection follows
the event the scene shows, decades earlier. If several items match, Longhand
prefers the same thread. If none match, look at the lane title.

### See where a subplot disappears

Open **Display** to the right of the filters. Choose **Overview**
({thread_graph::ZoomFit}) to fit the manuscript. **Compact** shows scene
titles and **Cards** adds word counts and POV.
Use {thread_graph::ZoomIn} and {thread_graph::ZoomOut} or hold `Ctrl` and
turn the wheel. In **Display**, choose **Equal** for equal columns
or **By words** to give long scenes more room. Short scenes keep a minimum
width. {thread_graph::ToggleSpacing} switches between the two.

Between appearances, the line shows how many scenes and words the reader
passes over when the count fits. Select the thread title for the longest gap
by words, the last scene and the sections the thread skips. These figures
cover the whole manuscript or the section you opened. Unplaced scenes
appear at the end and don’t count toward distances. The [filters](planning.md#filtering-items)
you use here also apply on the corkboard and outline. Filtered scenes
keep their space. Choose **Clear** to see them again.

### Change the scenes in a thread

Click an empty intersection or drag a scene onto another lane to add it.
Its other threads and its place in the manuscript stay the same.
Right-click a scene or select it and open **Lanes** ({thread_graph::LaneActions}).
Choose **Change threads…**, **Remove from thread** or **Open to the side**.

A hollow point or dashed outline marks a scene that inherits a thread from
a section or an event. Hover over the scene to see which one.
To remove that membership, edit the section’s
threads in the inspector or open the event. Removing a direct tag can
leave a scene in the lane if it also inherits the thread.

### Compare threads

- Select a thread and choose **Pin thread** ({thread_graph::PinThread})
  to bring it to the top. Pin others to compare them.
- **Show only this thread** ({thread_graph::OnlyThread}) hides other lanes.
  Choose **Show all threads** to bring them back. **Open in Outline** filters
  the outline to that thread and keeps your other filters.
- Drag a lane title or use {thread_graph::MoveLaneUp} and {thread_graph::MoveLaneDown}
  to move it among other pinned or unpinned lanes. Drag the edge of the
  title column to resize it. Open **Lanes** to hide main plots, subplots or
  arcs, or choose **Reset lane layout**. Pinned threads stay visible when
  you hide a group. Longhand remembers your layout on this device.

### Move around the graph

The arrow keys (`h` `j` `k` `l` in Helix and Vim) move between nodes: along
a lane, and to the nearest node in the lane above or below. Left from a
lane's first node selects the lane's title. Home and End go to the lane's
first and last node (`g h` and `g l` in Helix, `0` and `$` in Vim).

- {thread_graph::OpenSelected} opens the selected scene, event or the thread
  whose title is selected.
- {thread_graph::OpenThread} opens the selected node's thread.
- Escape goes back to the binder.

A click selects, a double click opens. Scroll with the wheel (Shift for
sideways) or drag the background. When the graph extends past the right edge, drag the highlighted area in the miniature graph at the bottom.
In a short pane, the miniature graph hides to make room for the selection.
Scroll the details below the graph to read the full summary.

### To scale
<!-- keywords: time gaps, proportional -->

In **Events**, open **Display** and choose **By order** for one column
per event or **To scale** to space events along story time. The gap
between two nodes then shows how much time passes. Switch between the
two with {thread_graph::ToggleSpacing}.

- A node starts at its event's time. An event known only to a year, a
  month, a day or a range is a bar as long as that time, when it's longer
  than a node; its title stays in view while you scroll through it.
- When events in a thread are too close for their nodes to fit side by
  side, the lane grows extra rows, so every title stays readable. The
  arrow keys go through the rows: Up and Down go to the nearest event in
  the row above or below, Left and Right in time order.
- A long stretch with nothing in it (a prologue twenty years before the
  story) is cut short: a break, marked with two slanted lines, with its
  length on the axis ("25 years").
- The axis along the top is labelled in your default calendar's years,
  months, days or hours, depending on the zoom.
- Undated events come after the dated ones, past the dashed line, as by
  order.

In **To scale**, use **+** ({thread_graph::ZoomIn}) and **−**
({thread_graph::ZoomOut}) to zoom around the selected event. **Fit**
({thread_graph::ZoomFit}) fits all of story time in the view.
`Ctrl` with the wheel zooms around the
pointer. The spacing and the zoom are remembered with the project's view
state.

## Issues
<!-- keywords: plot holes, contradictions, inconsistencies, continuity errors, loose ends, problems, findings -->

An **issue** links a story problem to passages, Codex entries or fields.
Mara says she has never left the city. Three chapters earlier she
grew up by the sea. An agent reports issues when you ask it to look for
problems (see [Finding problems](agents.md#finding-problems)); you can note
your own. Each has a kind: contradiction, plot hole, loose end,
unexplained, continuity or other.

### In the text

The passages of open issues have a faint orange underline, an icon in
the gutter and a tick on the scrollbar. Point at the tick for a preview.
Point at the underlined passage to see what is wrong,
what this passage has to do with it, and the issue's other passages;
click one of those to go to it. **Show or hide issues in the prose**
(also **View › Marks › Issues**) hides the marks.

Use **Next issue passage** and **Previous issue passage** in the command palette to visit the passages of every open issue in reading order,
from scene to scene. They have no key until you [give them
one](keyboard.md#changing-keys).

### Reviewing feedback

For one scene or entry, open **Review** in the inspector. Select an item
under **Issues** to see its passages, evidence and replies. The editor jumps
to the first placed passage in the current document. Choose
**Show in Issues** to open the item on the project page and briefly
highlight its heading.


Open **Issues** ({workspace::OpenIssues}) from **Story** or the fixed
**Editorial** row below the binder. Its count includes your open comments,
issues and suggestions. The page also lists stale entries and story items and available
spelling and grammar results. Press {workspace::ShowDiagnostics} for
the checks in the current document. See [Checking the project](annotations.md#checking-the-project).

For a stale entry, event, fact or thread, choose **Review changes** to compare each changed
scene with its earlier text in History. Check any missing scenes before
choosing **Mark up to date**.

Search by author, passage, reply or proposed wording. Combine the scope,
type, author and status filters. Choose a chapter to see items linked to
any of its scenes. **Closed** shows past decisions. Choose **Clear filters**
({issues_view::ClearFilters}) or run **Open issues** to clear search and
return to open items across the project. Your order stays in place.
The count includes every match, even in collapsed groups. In a narrow pane,
expand **Filters** to change the conditions. Search inside **Scope** or
**Author** to narrow the choices. Press Escape to cancel a choice.

To report a problem, select the passage in a scene or open the relevant
Codex entry. Choose **Story › Report issue…**.

Select an open comment and choose **Resolve** or run **Resolve comment**
({scene_editor::ResolveComment}) to close it from Issues.

Select an item to see its discussion, evidence and locations. Read the
highlighted passage below the decisions. In a wide pane the source has
its own scrolling column. Drag the dividers to adjust the widths.
For an item with several locations, choose **Preview** beside the one
you want to read. **Recorded excerpt** shows the text saved with the
item when Longhand can’t locate the current passage.

Use **Jump to**
or **Open to the side** beside a location. Press Enter or double-click to
visit the first available source in scope. In a narrow pane, Enter shows
the details first. **Back to list** returns to the selected row. Use Back
after visiting the source to resume your review.

Choose **Reply…** to discuss a comment or issue. Open a related suggestion
with **Preview**. Accepting a suggestion leaves the issue open until you
resolve it.

### What to do about one

Use **Issues**, the card in the text or the scene’s **Review** tab.

- **Dismiss…**: it isn't a problem. You can say why; agents read the
  reason, and don't raise the issue again.
- **Resolve**: you have fixed it. Longhand never resolves an issue by
  itself, even when its passages change.
- **Reopen** a dismissed or resolved one.
- **Delete…** ({workspace::DeleteFinding} in the view) removes it. An agent
  may raise it again.

### Noting your own

Select text in a scene and choose **Story › Report Issue…**. Pick a kind,
write a summary and optionally add evidence or mark the issue **Uncertain**.
In a Codex entry, choose **Story › Report Issue…** or right-click a field label. An issue can
start with a single entry or field.

Use **Add to issue…** on another source to connect it to the same problem.
In **Issues**, choose **Add location…** to pick an entry, field or scene.
For a scene, select the passage and choose **Add to issue…** to return to
that issue. Add a location note if useful. Choose **Suggest change…** on
an open issue to propose a correction to one of its locations.

Passages move with the text as you edit. If you delete a passage's text,
look for the issue under **Issues** in the scene’s **Review** tab,
where **Place at selection** attaches it to the text you have selected.

## Staleness
<!-- keywords: stale records, out of date, outdated, needs update, review changes, still correct, track this scene, source -->

To keep a fact tied to a passage you wrote, open the scene and choose
**Track this scene** under the fact in [Continuity](#continuity-in-a-scene).
Longhand remembers the whole scene as a source. **Stop tracking** removes
that link. Neither changes when a character learns the fact.

When an agent writes an entry, event, fact or thread from your scenes, it
keeps note of the text of those scenes. If you then change one of them, what
it wrote is **stale**: it may no longer match what you wrote. It is marked
"● stale" in the binder and listed in **Stale records** in Issues. Its form and the inspector name the scenes that
changed.

For a stale fact, choose **Review changes** in the inspector or the fact’s
form. Lines marked − show the earlier text and + shows the current draft.
Longhand follows [earlier scene IDs](files.md#finding-a-version-under-an-earlier-name).
If it can’t find the earlier text in the scene’s history, it says
so. **Open scene** takes you to the draft. **Edit fact** opens the form.
Both leave the warning in place.

If the fact still holds, **Still correct** marks all its sources up to
date and drops links to deleted scenes. Tracking a scene or marking a
fact up to date saves a local checkpoint for future comparisons. Reviewing
the sources leaves the fact’s authorship alone.

Check it against those scenes and fix what needs fixing. Then **Mark up to
date** ({workspace::MarkUpToDate}), also a button on the form, tells
Longhand it has been checked. Changing a scene's status or title doesn't
make anything stale; only its prose counts.

## Reviewing what agents wrote
<!-- keywords: ai, unreviewed, mark confirmed -->

Events, facts and threads an agent wrote are marked "Generated, not
reviewed" until you check them. **Approve agent item**
({workspace::MarkConfirmed}) on the selected event, fact or thread marks it
as reviewed; editing it marks it as yours. After that, agents can only
propose changes to it. See [Provenance](agents.md#provenance).

## Exploring manuscript datasets
<!-- keywords: query, count words by chapter, group rows, moving average, manuscript position -->

Choose **Project › Explore Manuscript Datasets…** or search for “datasets” in the command palette. Longhand saves both panes first. The table uses that saved draft and shows its revision. Changes from another application refresh it. The table leaves your manuscript order and outline filters alone.

To find out how many words Mara narrates in each chapter of the sample novel, start with **Scenes**.

1. Choose **Add filter**, **POV**, then **equals**. Enter the Codex ID `mara-voss`.
2. Choose **Group by** and pick **Chapter**. The table counts scenes for each chapter.
3. Choose **Calculate** and pick **Sum · Words**. The two totals are 610 and 129. Select a source count to see the scenes behind that total. Choose a scene to open it.
4. Choose **Calculate › Gap between matches · words**. The 82 words in the flashback still count toward the distance between Mara’s scenes. The gap excludes the scenes at either end.

Use the first two buttons to switch datasets and scope. Choosing the current dataset again keeps your changes. Switching to a different dataset, section level or Codex type resets the query and chart but keeps the scope. In a series, select a book or choose **Project** explicitly. Unplaced scenes have no position. Choose a specific Codex type to include its fields. Remove a condition with its ×.

Open **Columns** to see which columns are visible. Check a column to add it at the end, or uncheck one to hide it. Keep at least one selected. **Show all columns** restores the first 64 available columns in their original order. When the table groups rows, you can choose among the grouping columns. The calculation stays visible.

**Expand list** gives each list item a row. An event with two participants then counts twice. **Count present** skips missing answers and counts zero and No. A moving average uses the chosen number of rows in the chosen order. Missing measurements stay missing. Previous and Next change the page while totals use all matches.

For a date you added to a scene or section, enter the same date or date and calendar you use in the inspector. Comparisons use the start of the date on the project calendar.

**Issues** has one row per issue. **Scenes** and **Entries** list the linked sources once each. Choose **Project** to include issues linked only to Codex entries. Open a row to see the issue in **Issues**. **Reviews** shows the latest decision for each scene, including a reopened review.

An agent can use `list_datasets`, `describe_dataset` and `query_dataset` to read the same saved data. It can follow the source IDs in a result. These tools cannot edit the draft.

## Custom views
<!-- keywords: charts, bar, scatter, line, tension, plot, distribution, heatmap, matrix, swimlane, network, table, graphics -->

Choose **Project › New View…** ({workspace::NewView}). Start with the same saved data and controls as [Exploring manuscript datasets](#exploring-manuscript-datasets). Choose **Save…** to name the view. Reopen it with **Custom Views…** ({workspace::CustomViews}). Save again to change its name or definition. **Duplicate** makes a separate copy. **Delete** removes just the selected view. Close without saving to discard a preview.

If **Custom Views…** flags an older view, select it to edit its TOML. Change `findings` to `issues` and the `finding` column to `issue`. Remove references to `pass` from Reviews. Save the repaired view or create a new one. Longhand keeps the original file until you save.

To see how much space each kind of scene takes, add a scene choice field called Purpose in Project settings and fill in a few scenes. In a new view, group by Purpose, calculate **Sum · Words**, then choose **Chart… › Bar**. Choose Purpose horizontally and the sum vertically. Select a bar or use **Inspect mark…** to reach its scenes. For a total, **Highlight in outline** marks the contributing scenes. **Back** ({workspace::Back}) returns to the view. The table gives you the same source links for crowded or overlapping marks.

For a line of tension, use a numeric scene field. Choose **Line**, then **Start words** and **Tension**. A long scene puts more space before the next point. Choose **Position** for equal spacing. Use **Color** for POV. A blank answer leaves a gap. The line follows the row order, so choose manuscript order to follow the draft.

Use a distribution for counts by value, or a heatmap or matrix for counts by two fields. A timeline can use an event's **Tick** for calendar order and **Title** for a lane. Try a swimlane for threads by position. For networks, choose the two ends of each connection. Use **Expand list** first to see a separate link for each participant in an event.

In a series, choose **Follow current book** to reuse the question across books. Choose a book by name to pin the view to it. Check the book ID above the results. Use **Table** to switch from a plot to its rows and **Chart** to return. Use the zoom buttons to spread out crowded marks. The view remembers zoom and the selected source on this device. The project keeps the definition in `views/<id>.toml`. Charts and answers stay out of manuscript exports.

## Drawing with layers
<!-- keywords: custom view TOML, data sources, scale, arrows, plot payoffs -->

Choose **Expose layers** on a chart, then **Layers…** to add a copy, change a mark, hide, reorder or remove a layer. Use **Edit TOML** for bindings, bounds and additional sources. Preview checks the text. If a field is missing, choose a replacement or edit the key in TOML. A failed preview keeps your input for repair. Keep the file ID when editing a saved view.

For example, add a scene reference field with key `payoff`. Set it on a clue scene to the scene that explains the clue. Paste this definition in a new view and choose **Preview**.

```toml
version = 1
name = "Clues and payoffs"
id = "clues"

[sources.clues]
source = "scenes"
filter = [{field = "custom.payoff", op = "present"}]

[scales.place]
type = "manuscript-words"
label = "Words"

[scales.lane]
type = "categorical"

[[layers]]
source = "clues"
mark = "arrow"
x = {field = "scene", scale = "place"}
x2 = {field = "custom.payoff", scale = "place"}
y = {field = "title", scale = "lane"}
```

Select an arrow to open its start or end. Change the place scale to `manuscript-scenes` to space scenes equally. A deleted endpoint produces a warning. The table still shows the stored ID. Each source is a dataset query, and all layers inherit the view's book and scope. Use up to 16 sources, 16 layers, 5,000 result rows and 4,000 marks. For larger results, filter or group the data, or use Explore Manuscript Datasets to page through it.
