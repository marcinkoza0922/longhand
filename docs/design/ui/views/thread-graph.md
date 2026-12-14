# Thread graph

**Thread graph.** Each thread is a horizontal lane in its color; its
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
