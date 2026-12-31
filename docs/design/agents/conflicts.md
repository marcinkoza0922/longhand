# Conflicts

If an agent changes a file that is open in the GUI with unsaved edits, the GUI
shows a merge prompt. Because agents can't write to scenes, this can only
happen with Codex, timeline, knowledge and thread files.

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
- Binder, inspector, entity names (links, dictionary) and the Issues tab
  follow external changes.
- Settled while building it:
  - `refresh` reads only files whose stat (mtime, length, inode) changed,
    and compares content with memory: scenes and sheets as the text
    Longhand would write, annotations files with what was last read or
    written, TOML files by value (reformatting isn't a change). So any
    write that also updates memory (the app's, the agent-write helpers')
    is never an external change. Files modified within 2 s of a refresh
    are read again next time (a same-tick rewrite could keep the stat).
    Record suggestions aren't held in memory, so any change under `suggestions/`,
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
  - Originally an external deletion closed the document even when dirty.
    [SAVE-019](../../spec/persistence.md#save-019) supersedes that behavior.
    A clean document closes with a notice. A dirty document stays open
    for Save a copy, Discard or Cancel. An entity sheet whose
    type changed reopens if it has no unsaved edits.
  - **Keep mine** writes without the on-disk check (the project already
    holds the disk version); for a scene it saves the editor's annotations
    too (merging), for an entity type it saves the type. The inspector's
    unsaved edits are written as well; **Reload** drops them.
  - A scene edited in the inspector from a story view isn't the open
    document, but conflicts the same way if its file changes.
  - Edits that can't be saved (a conflict, a failed write, an invalid type
    or calendar) are never dropped silently: opening something else,
    closing or replacing the project, closing the window and Quit ask first
    (`workspace/leave.rs`). The system ending the session can't be held up
    to ask.
