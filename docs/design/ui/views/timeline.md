# Timeline view

**Timeline view.** Time runs down the page, one row per event or dated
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
  apply in Both. The controls and cycle key preserve the last choice until
  Story or Reading is active again.
- **Narrow panes.** Put the date, gap and chapter in the strip above the
  title. Share column geometry with the bar and lane overlay. In Both,
  narrow the space for the connecting lines as well.
- **Both** pairs the dated, placed scenes (row *k* is the *k*-th in
  story order beside the *k*-th in reading order), then lists the scenes
  it can't pair. Left and Right choose the column Up and Down follow;
  the selected scene is highlighted on both sides. Lines of scenes told
  out of sequence are drawn stronger, the selected one strongest.
- **Keys.** Home/End and Page Up/Down (`g g`, `g e` or `G`, `Ctrl+D`,
  `Ctrl+U`) move too; Escape goes to the binder. A click selects, a
  double click opens. The order and lanes are kept in UI state; the
  selection starts at the top.
