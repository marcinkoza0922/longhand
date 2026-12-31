# Find and replace

Searching and replacing across the novel (milestone 11), beyond the open
document's own find (`Ctrl+F`). [Milestone 38](../improvements/codex-renaming.md)
adds a review of mentions when a name in the Codex changes.

## Find in project

- **Find** follows the active file, even after changing panes. In a
  combined Draft it searches the scene being edited, falling back to the
  top scene. Project search includes changes in the other Draft children.
- **Find in Project** (`workspace::FindInProject`, `Ctrl+Shift+F`; `leader
  /` in Helix and Vim; Edit menu) opens the bottom panel’s
  **Search** tab with the query field focused and the selection (or the word
  under the cursor) in it. **Replace in Project**
  (`workspace::ReplaceInProject`, Edit menu) opens the same tab with the
  replace field focused.
- **Options** include Match case, Whole word and Regular expression
  (Rust `regex`). An invalid expression shows the reason under the field.
  The app remembers the options and the four independent areas in the UI
  state. **Manuscript** includes scenes and folder titles. **Codex**
  includes entries and story records. **Notes** and **Research** cover
  the corresponding pages and folder names. Showing Replace clears
  Research until the writer selects it again.
- Earlier designs included [planning fields](../improvements/planning-fields.md)
  and editorial guidance as separate scopes. MCP exact search still
  accepts the `planning` scope.
- **Results** are grouped by document in the scope's order (scenes in
  reading order under their chapters), each match one row: the line, cut
  around the match, with the match highlighted. The tab's title counts
  them: the tab shows the count of matches, and the line under the fields
  the whole of it ("42 matches in 17 scenes"; "documents" when not all are
  scenes). Searching runs as you type, off the UI thread, against the
  files and the open document's unsaved text. The list stops at 5,000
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
  selected; a field's match opens its sheet. A note opens
  in the editor, or as a form if it has [fields](../sections/notes.md).
- **Empty matches** of a regular expression (`a*`, `^`) are skipped.

## Replace

- **Replace** must be checked for either replacement shortcut to work.
  It replaces the selected match and moves to the next. **Replace all**
  builds the full list of editable matches in the current scope. The
  displayed results can still be updating, so the confirmation counts
  the proposed edits directly. It names a single document and excludes
  documents in Suggesting. Approval applies only to those edits. A change
  to the query, scope, replacement or edits requires a fresh confirmation.
  With a regular expression, `$1` and `${name}` refer to capture groups.
- **Matching case** (an option, on by default when Match case is off):
  a match in capitals gets the replacement in capitals, one capitalised
  gets it capitalised (`harbour` → `port`: `Harbour` → `Port`). Any other
  match gets the replacement as typed (it isn't lowercased).
- **Open prose** changes through the editor, including mounted scenes in
  either Draft pane. Each editor has one undo step for Replace all.
  Names, titles and other fields change through the project and can be
  restored in History. **Closed documents** are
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
