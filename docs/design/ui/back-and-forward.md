# Back and Forward (milestone 21, done)

Following a name, a search result or a finding has a way back. Each
[pane](side-by-side.md) remembers the places the writer was in, as document
and cursor, and goes through them.

- **Keys**: `Alt+Left` and `Alt+Right` in Standard; in Helix and Vim also
  `Ctrl+O` and `Ctrl+I`, except while inserting, where they are Standard's
  (Open project and Italic). The mouse's side buttons, and the Go menu.
- **What counts as a place.** One where the writer typed, clicked or had the
  keyboard. Looking through the binder with the arrows opens documents on the
  way, and they don't count.
- **Jumps within a document** count too: to a search result, a finding's
  passage, or a comment picked by name.
- **Going somewhere new** forgets what was forward, as in a browser.
- A place whose document was deleted, or is in the other pane, is skipped. One
  whose document was renamed or moved is followed.
- Each pane keeps 100 places, until the project closes.
- **The manual** goes through its own pages first, then on to what was open
  before it. Settings closes to the place before it.
- **On the welcome screen** the mouse's Back button retraces manual pages,
  then returns to Settings, the import preview or the welcome screen.
  Forward restores the views and pages you left. Opening a new view clears
  that history.

`workspace/places.rs`. The cursor is the one the document was left at; the
scroll position and the undo history come back with
[the document itself](../improvements/first-fixes.md#undo-and-the-cursor-are-kept).
