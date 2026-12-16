# Revision tools

- **Comments**: margin notes (annotations), threaded, resolvable.
- **Suggestions**: proposed replacements from people, Harper or agents, with
  Apply and Reject.
- **Revision passes**: named passes ("Pass 2 – dialogue") with a color.
  Edits made while a pass is active are marked so they can be reviewed.
  [Scene reviews](improvements/revision-progress.md) record a separate
  decision per pass, even without edits.
- **[Snapshots](improvements/snapshots-and-backups.md)** name whole drafts in History. Compare with the current project or open a draft as an independent copy.
- **[Scene cuts](improvements/coming-back-tomorrow.md#scene-cuts)** keep passages and named alternatives with the scene for comparison and restoration.

**Revision passes in the app (milestone 7).**

- Passes are defined in `longhand.toml`; `color` is a slot of the semantic
  palette ([Themes](ui/themes.md)), so it stays readable in every theme:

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
