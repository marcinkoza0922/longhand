# Find and replace

Searching and replacing across the novel (milestone 11), beyond the open
document's own find (`Ctrl+F`). [Milestone 38](../improvements/codex-renaming.md)
adds a review of mentions when a name in the Codex changes.

## Find in project

- **Find in Project** (`workspace::FindInProject`, `Ctrl+Shift+F`; `leader
  /` in Helix and Vim; Edit menu) opens a fourth tab of the bottom panel,
  **Search**, with the query field focused and the selection (or the word
  under the cursor) in it. **Replace in Project**
  (`workspace::ReplaceInProject`, Edit menu) opens the same tab with the
  replace field focused.
- **Options**: Match case, Whole word, Regular expression (Rust `regex`; an
  invalid one says why under the field). Scope: **Manuscript** (scenes, in
  reading order; the default), **Codex** (entity sheets and story
  records, their prose and their fields' text), **Everything** (both,
  plus notes and saved editorial guidance), **Planning fields** or
  **Editorial**. The options are kept in the UI state.
- **Editorial** searches the saved style sheet, standing instructions
  and the writer's parts of agent instructions. Skip the generated block
  and retain file offsets for navigation. These matches are read-only in
  Search, including in Everything. A hit opens the guide for editing.
  The MCP exact search accepts `scope = "editorial"` too.
- **Notes and Research.** Find on a page and Find in Project search the
  title, observations and saved bookmark fields. Use the live observations
  from both panes. Search the current source and each excerpt’s text and
  source snapshot separately. Label excerpts in capture order and navigate
  by ID. Select the matching text in the inspector without opening the URL.
  Check the saved fields before opening the page. Requery on a stale hit.
  Reveal the inspector and reuse the pane holding the page. Keep focus
  in the results for panel navigation. From outside the panel, stepping
  to a saved field focuses that field.
  Exact MCP search in Everything includes Notes titles and observations
  with inline links, plus raw repair text. Exclude structured fields and
  Research from agent results, snippets and counts. Fuzzy search covers
  scenes and entity sheets.
- **Planning fields** searches the labels and displayed answers of
  [scene and section fields](../improvements/planning-fields.md).
  A hit opens the field's control. Replace and Replace all are disabled
  for this scope. Agents can pass `scope = "planning"` to exact search.
  Byte offsets refer to the displayed label and answer.
- **Results** are grouped by document in the scope's order (scenes in
  reading order under their chapters), each match one row: the line, cut
  around the match, with the match highlighted. The tab's title counts
  them: the tab shows the count of matches, and the line under the fields
  the whole of it ("42 matches in 17 scenes"; "documents" when not all are
  scenes). Searching runs as you type, off the UI thread, against the
  files and the open document's unsaved text. Editorial guidance uses
  the saved version only. The list stops at 5,000
  matches (the count doesn't); Replace all isn't limited.
- **What is searched** is the text the writer wrote: a scene's Markdown
  body, without its front matter. Markdown markers count as text in the
  buffer (`*very*` is found by `very`, and by `*very*` too).
  Annotations live outside the scene file
  ([Annotations](../file-formats/annotations.md)), so comments are not
  searched; the annotation picker finds those.
- **Keys** in the tab: Up and Down (`j`/`k`) through the results, Enter
  opens the document at the match with it selected and keeps the keyboard
  in the panel, Escape goes to the editor. `F4` and `Shift+F4` go to the
  next and previous result from anywhere, as `F7` does for Project review. The tab
  has key contexts of its own (`Search`, `SearchResults`, `SearchQuery`,
  `SearchReplace`) rather than `BottomPanel`, so the panel's single-letter
  keys never take what is typed in its fields. `Alt+C`, `Alt+W`, `Alt+R`
  and `Alt+P` switch the options, `Alt+S` the scope; Enter in the
  replacement field replaces, `Ctrl+Alt+Enter` replaces all.
- **Where a match opens**: a scene's or sheet's prose with the match
  selected; a field's match opens its sheet. A note (Everything) opens
  in the editor, or as a form if it has [fields](../sections/notes.md).
- **Empty matches** of a regular expression (`a*`, `^`) are skipped.

## Replace

- **Replace** replaces the selected match and moves to the next; **Replace
  all** replaces every editable match in the selected scope, after a confirmation that
  counts them ("Replace 42 matches in 17 scenes?"). With a regular
  expression, `$1` and `${name}` in the replacement are its groups.
- **Bookmarks.** Skip saved source fields and excerpts. Recheck live
  ranges before writing or renaming a page.
- **Notes and Research.** Select Research explicitly for project-wide
  replacements there. Search includes raw damaged web reference blocks.
  Protect the opening fence through the closing newline, or through EOF
  if the closing line is missing within 1 MiB. Recompute the boundary
  from unsaved text in either pane. Skip matches crossing it, including
  edits expanded by formatting. Keep filenames and separate observations
  eligible. Repair the block by hand and reopen to see observations alone.
- Count eligible changes and their documents across the full scope before
  confirmation. Explain protected matches without asking for confirmation
  when there are no changes. Count actual changes in History.
- **Matching case** (an option, on by default when Match case is off):
  a match in capitals gets the replacement in capitals, one capitalised
  gets it capitalised (`harbour` → `port`: `Harbour` → `Port`). Any other
  match gets the replacement as typed (it isn't lowercased).
- **Open documents** are changed through their editor, so each change is
  an undo step there (Replace all in it is one step) and annotations move
  exactly. The open entity sheet's or record's fields are the exception:
  the sheet is saved, its fields changed through `longhand-core`, and the
  sheet shown again. **Closed documents** are
  changed through `longhand-core`, which moves their annotations as an edit
  in the app would, rather than leaving them to fuzzy re-anchoring.
- **One commit.** Replace all saves everything it touched and checkpoints
  it as one commit ("Replace “Calder” with “Kader”: 42 in 17 scenes"), so
  History can show and restore it as a whole. What was unsaved or
  uncommitted before is committed first, so that commit holds only the
  replacement. Replacing one match is an ordinary edit, committed when
  idle.
- **Agents** don't get replace: they change prose only through suggestions
  (principle 3). `longhand mcp`'s read-only `search` tool gains the same
  options, which returns matches with their scene and offset. Its fuzzy
  search stays the default; passing `match_case`, `whole_word`, `regex` or
  `scope` switches to the exact search of Find in Project (scope
  `everything` unless given), listing each match with its document,
  field, paragraph and byte offset into the field's text.

## Names that follow the Codex

[Renaming from the Codex](../improvements/codex-renaming.md) starts from
[entity links](entity-links.md) and lets the writer approve individual
mentions. Find in Project remains available for other uses of the old name.
