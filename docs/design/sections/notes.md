# Notes and Research

Both sections use the same page editor. A page can have ordered attachments
stored in [item records](../improvements/notes-and-research/storage.md#persistent-identity-and-attachments).
The binder lists pages, folders and other files in either section. The
desktop project search includes Research pages. Agent search uses Notes.
Quick captures continue to use `notes/Inbox.md`.

In either section, a bookmark or damaged reserved web block prevents
template changes, moving to the Codex and combining pages in either order.
Check every folder member before consolidation and both panes before saving,
including raw repairs awaiting a reopen. Offer **Create folder** and explain
how to copy observations to an ordinary page. Each page keeps its attachments.
Bookmarks can own reference files. Pages are ineligible as targets.
Only shared item operations that require format 14 trigger the upgrade.

For a bookmark Inbox, **Quick Note…**, **Send selection to notes** and
**Next time…** append to observations through the normal note save path.
Keep the source and excerpts byte for byte and update the open editor.

Whatever the writer wants to keep, organised as they like. Notes are loose
where the Codex is canonical: nothing links to them, and nothing depends on
them. Before this milestone `notes/` was only written by imports and read
by search.

## Folders and files

- **Notes are the files in `notes/`**, and folders on disk are folders in
  the binder, at any depth. There is no list of them anywhere else: what
  the writer moves in the file manager moves in the app.
- **A note's name is its file's name** (`Ideas for act two.md`), with no id
  and no frontmatter needed. Renaming the note renames the file. Characters
  a file system refuses are refused with a message, and a taken name gets a
  number, as imports do.
- **Order**: folders first, then notes, alphabetically, numbers by value.
- **`.md` and `.txt` files are pages** unless a reference identity
  overrides the extension. Other files open in the reference viewer.
  hidden files and symbolic links are skipped. Text must be UTF-8
  without NUL characters to open in the note editor.
- A new novel's Notes is empty, and the row is shown even so.

## In the binder

- **A line sets Notes apart** from the Manuscript, the Codex and Story Tools:
  Notes is where things go that fit nowhere else, and is the freest. It is
  a row of the tree that can't be selected; the arrow keys step over it
  (GPUI Kit's tree stopped at such a row, so this is a change to the
  vendored one). When a filter leaves nothing above Notes, there is no
  line.
- **Folders start collapsed**, and Notes itself expanded. What the writer
  expands stays so while the project is open; a filter expands everything
  it leaves and doesn't change that.
- **Folders have a folder icon**, since an empty one would look like a
  note.

## In the app

- **New note** and **Add research…** target the top of Notes and Research respectively.
  **New page…**, **New folder…** and **Add files…** use the selected folder or the
  parent of the selected file. **New page…** defaults to Notes. The binder menu
  also offers **New note from template…**, **Rename…**, **Move to folder…** and **Delete…**.
  `Ctrl+Shift+M` moves notes as it moves scenes.
- **Deleting** asks and commits a snapshot first. A folder's
  dialog counts hidden files too. It names local references that History cannot
  recover and counts links whose originals stay untouched. Other ignored or
  oversized files block deletion.
- **A note opens in the prose editor**, with its views, spelling and
  grammar, history and find. Names of Codex entries are linked in it, to
  open them; that doesn't count as a mention, and the inspector's
  "Mentioned in" stays about scenes. A `.txt` file keeps literal punctuation.
- **Web underlines** follow Entry Links in editable Notes and Research
  bodies, including typed notes. Mark the address or Markdown label
  (the destination for an empty label). Keep the source editable and
  leave fields, reference files and Codex entries outside web analysis.
  See [Web references](../improvements/notes-and-research/README.md#2-web-references).
- **Search results** in notes open the note, where they couldn't before,
  and **Go to anything** lists notes with their folder.
- **Changes from outside** reload as for scenes. UI state is kept by path
  and follows a rename made in the app.

## Web reference pages

**File › Add web page…** and the command palette offer both roots and
their folders, including hidden Research. The current folder comes first,
with Notes as the fallback. The writer supplies the filename stem and
address. Creation saves a local Markdown page and focuses empty observations.

An editable Markdown page in either section can keep its current source
and ordered excerpt snapshots in a [fenced header](../file-formats/README.md#web-references-in-pages).
Each record needs a URL and can include a single-line author, publication
and Gregorian access date. The writer edits the observations below the
header. **More › Edit source…** saves the previous page in History before
changing the source. Earlier quotations retain their complete source snapshots.

**Show excerpts** in More, Edit and the palette opens the inspector and
focuses the capture-order list. Show **Excerpts** alongside **Attachments**
when present. Hide empty groups and respect the writer’s inspector choice
on return. Up and Down select by ID. Enter or a click reveals the selectable
plain quotation, original address and optional attribution. Escape returns
to the list and then to the page. Render only visible previews and load
the full text only on reveal.

````markdown
```longhand-web-v1
{"url":"https://example.test/harbor","author":"Ada Vale","accessed":"2024-02-29"}
{"id":"12345678-abcd-4abc-8def-123456789abc","text":"The tide turns at noon.","url":"https://example.test/harbor","author":"Ada Vale","accessed":"2024-02-29"}
```
Could the ferry leave before lunch?
````

Use the filename stem as the sole title. Publish the complete header with
empty observations in the chosen folder. Stage and sync the file there,
recheck the folder, role and name reservations, then publish without
replacing an existing file. Creation needs no format change, item record,
external grant or network access.

The header fits in 1 MiB including fences, each quotation in 64 KiB and
each address in 8,192 UTF-8 bytes both before and after browser encoding.
Older clients may edit, replace or search the raw records or treat Research
as files. Use updated clients to maintain the page.

## Notes with fields

**New note from template…** offers the novel's entity types. The note gets
the type's fields, shown as a form above the prose, as on a sheet:

```markdown
---
template: character
aliases: [the ferryman]
---

Maybe Tobin's father? Decide before Part Two.
```

- **It isn't an entity.** Its name and aliases aren't linked, nothing can
  refer to it, it isn't in the inspector, and agents' entity tools don't
  list it. The header says "Note · Character fields".
- Templates are the entity types: there is no second format to define. A
  blank note can have a template set later, or removed (its fields and any
  time-spanned `changes` stay in the file). Timed changes can be edited on
  typed notes just as on Codex sheets and travel with the note when moved
  between Notes and the Codex.
- Frontmatter without `template` is the writer's own, from another tool
  perhaps. It is shown as text and never rewritten. A `template` that
  names no type shows the fields read-only.
- A type's field called `template` or `codex_id` can't be edited in a note,
  which needs those keys itself.

## To the Codex and back

- **Move to Codex…** makes the note an entry: of its template's type, or of
  one the writer picks. The file's name becomes the entry's name, its
  fields and prose are kept, and its provenance is `human`. The note's file
  goes, and the new sheet opens.
- **Move to Notes…** does the reverse, into a folder the writer picks. It
  says how many references and links the entry has, as deleting it does:
  they are left and point nowhere.
- **Going back restores them.** The note keeps the entry's id, as
  `codex_id` in its frontmatter, and Move to Codex uses it again if it is
  free. The group and any field the type doesn't have are kept the same
  way.
- Each is one commit, after a snapshot.

## Agents

Notes are the writer's scratch space. Agents find and read them with
`search` (scope `everything`), as today, and have no tool to write them.
The generated `AGENTS.md` says that notes aren't canon: what they say isn't
evidence for a Codex entry or a finding.

## Not in this milestone

Templates other than entity types, links to notes, pictures in notes, and
`research/` in the binder.

## Testing

- Core: names (case, reserved characters, numbers), folders moved and
  deleted, links leading out of the project, unlisted files; a round trip
  from the Codex to Notes and back keeps the id, fields, group and prose.
- App (`crates/longhand/src/workspace/tests/notes.rs`): the line above
  Notes, with a filter and without; opening a note never changes its file;
  renames and moves follow the open note; deleting a folder with files
  version control leaves out; changes from outside; the Codex and back.
- Fuzzing: `files` checks that a note is written as it was read.

## Quick notes

**Edit → Quick Note…** (`Ctrl+Shift+J`) uses one `notes/Inbox.md`. Saving
with `Ctrl+Enter` appends a Markdown heading with the local date and,
in a scene, its title, then the text. Escape keeps the draft, including
the original heading, until saved or the project closes. An open Inbox
in either pane follows the change. **Send selection to notes**, also on
the prose context menu, copies the selection there in one step. The
writer decides whether to delete the original.

[Next time](../improvements/coming-back-tomorrow.md#next-time) also writes to the
Inbox. Each save leaves a copy there and a live reminder in the scene.
