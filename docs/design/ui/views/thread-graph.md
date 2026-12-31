# Thread graph

Threads is a manuscript view. The first visit opens **Scenes** at **Compact**.
Opening Threads keeps both sidebars as they are. The toolbar wraps like
Corkboard and Outline. **Display** sits at the right end, after the shared
planning filters in Scenes. Use the same searchable menu as Corkboard.
Keep it open while the writer adjusts the graph. **Lanes** has its own menu.
The **Scenes** and **Events** switch (`M`) stays in the toolbar. Follow
the selected scene to an event it depicts or an event to its scene. Prefer
the same lane, then the first visible counterpart. If there is none, select
the lane title. Keep event spacing and zoom when returning to Events.

Rename and Delete in the graph follow its selection. Highlight the matching
binder row when visible. Keep the chapter as the graph's scope even as the
selection moves.

## Scenes

- Keep one column for every scene in the current section or manuscript,
  grouped by enclosing section. Count direct tags, inherited section tags
  and events as on the corkboard. Use a hollow mark or dashed border and
  the word “Inherited” when a scene has no direct tag in that lane.
  Name the source sections and events in its tooltip.
- In **Display**, **Overview** fits the width with points, **Compact** shows scene titles
  and **Cards** adds words and POV. Use `+`, `-` or Ctrl with the wheel
  to change detail, `=` to fit. A second radio group sets spacing. `S` switches between
  **Equal** and **By words**. Leave a minimum width for
  unwritten scenes and legibility at each level.
- Share **Filter** and **Clear** with the [other planning
  views](manuscript.md#filtering-items). Leave filtered-out columns in
  place, dimmed and unavailable for editing. Label a gap between appearances
  with the intervening scene and word counts where space permits. Flag a
  filtered appearance instead of presenting it as a gap.
- Click an empty intersection or drag a scene to another thread to add
  a direct tag. The node menu and **Lanes** offer **Change threads…**,
  **Remove from thread** for direct tags and **Open to the side**.
  Use the workspace’s pending metadata and autosave. These operations
  leave manuscript order, section tags and events alone.

## Following a thread

Select a lane title to see the summary, scene and event counts, last
appearance, distance to the end, longest gap by words and skipped
sections. Scene distances use the full scope even when filtered.
Unplaced scenes have no distance or connecting thread line. Gaps
are observations, never automatic findings. **Open in Outline** sets
the shared thread filter and keeps other filters.

**Lanes** (Space in Standard, `A` in Helix and Vim) and the lane menu
let the writer pin threads (`P`),
show one in isolation (`O`), edit or delete it. Pinning brings those
lanes together at the top and dims unrelated lanes. Drag a title or use
Alt+Up/Down to reorder within pinned or unpinned lanes. **Lanes** can
also hide groups by kind, keeping pinned threads, and reset the layout.
Resize the title column at its edge. A miniature graph with a draggable
viewport appears at the bottom when the graph overflows horizontally.
Store the lane layout and scene display choices with the local view
state. The thread files still specify event order.

## Events

Each thread is a horizontal lane in its color; its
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

## To scale (milestone 10)

A second way to space the graph out: along story time, so the distance
between two events shows how far apart they happen. The one-column-per-event
layout above stays the default.

- **Switching.** **Display** offers **By order** and **To scale** as radio
  choices. `s` switches between them in every keymap. The toolbar has
  **−**, **+** and **Fit** in To scale and a summary
  ("3 threads · 12 events · 2 undated"). The spacing and the zoom are kept
  in UI state with the selection and the scroll position. Switching keeps
  the selection, and scrolls to it.
- **The x axis** is the default calendar's tick line (`Span` ticks are
  seconds), linear within each stretch. A node's left edge is at its
  event's start. A fuzzy time (a year, a month, a range) makes its node as
  wide as the span when that is wider than a node, so it reads as a bar;
  its title stays at the left edge of the view while the bar is scrolled
  through. Undated events (and those whose time doesn't resolve) come
  after all the dated ones, past the dashed divider, a column each as in
  By order.
- **Breaks.** An empty stretch wider than 640 px at the current zoom (no
  node starts or runs through it) is cut down to a 96 px break, drawn as
  two short slanted lines across the axis and the lanes, labelled with its
  length on the axis ("25 years", from `Calendars::gap`). So a prologue 25
  years before the story doesn't leave screens of empty space. Breaks are
  worked out again at each zoom level.
- **Crowding.** Nodes in a lane that would overlap, or come closer than the
  usual gap between columns, are stacked in **sub-rows**, as in a Gantt
  chart: each node goes in the first row it fits in, from the left, and the
  lane grows by a row's height for each. Every title stays readable.
- **Edges** still never cross a node, but they no longer have the grid's
  gaps to run in. Between nodes in the same row with nothing in between,
  a thread edge is a straight line. Otherwise a route leaves the node from
  the bottom (or the top, towards a row above; a `leads_to` link in the
  same row leaves from the top), runs along the free channel between rows,
  goes down or up across the rows in between at a point where none of them
  has a node (the nearest one to the two nodes), and runs along the channel
  next to the other node into it. A shared event's nodes start at the same
  time, so its line is straight down when no node is in the way. Runs that
  overlap in a channel get different levels, as before.
- **Zoom.** `+` and `-` zoom in and out by a quarter (also `Ctrl+=` and
  `Ctrl+-` in Standard), around the selected node's start if it is dated
  and in sight, else the middle of the view; `=` (also `Ctrl+0` in
  Standard) fits the dated events to the view's width as if there were no
  breaks, so all of story time is in sight, and the graph stays fitted as
  the view is resized until it is zoomed. (Fitting with breaks would fit
  any sparse story at the closest zoom, each event alone between breaks.) `Ctrl` with the wheel zooms around the pointer. The
  graph opens fitted the first time. Zoom goes from fitted (or a thousand
  years across the view, if that is less) down to an hour across 400 px,
  and stops before the graph would be wider than 4,000,000 px (pixel
  positions are `f32`). In By order, the zoom keys do nothing and the
  zoom controls are hidden.
- **The axis** labels whole units of the default calendar: years (every
  1, 2, 5, 10, 20, 50, … years), months, days or hours, the finest whose
  labels are at least 96 px apart, each with a tick line down through the
  lanes, faintly. A label that would run into the one before it is left
  out (the hours after a day's longer label). The left edge always says
  what it is in (the year, month or day; the day when the axis is in
  hours), pushed out by the next label, as the year is in By order.
- **Keys.** As in By order, with sub-rows taken as rows: Left and Right go
  along the lane in time order (by start, then row); Up and Down go to the
  nearest node by x in the row above or below, which may be in the same
  lane, else the next lane's nearest row, or its title.
