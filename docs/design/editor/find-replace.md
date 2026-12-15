# Find and replace

Searching and replacing across the novel (milestone 11), beyond the open
document's own find (`Ctrl+F`). A later step, keeping names in the prose in
step with the story bible, is sketched at the end and still to be planned.

## Find in project

- **Find in Project** (`workspace::FindInProject`, `Ctrl+Shift+F`; `leader
  /` in Helix and Vim; Edit menu) opens a fourth tab of the bottom panel,
  **Search**, with the query field focused and the selection (or the word
  under the cursor) in it. **Replace in Project**
  (`workspace::ReplaceInProject`, Edit menu) opens the same tab with the
  replace field focused.
- **Options**: Match case, Whole word, Regular expression (Rust `regex`; an
  invalid one says why under the field). Scope: **Manuscript** (scenes, in
  reading order; the default), **Story bible** (entity sheets and story
  records, their prose and their fields' text), or **Everything** (both,
  plus notes). The options are kept in the UI state.
- **Results** are grouped by document in the scope's order (scenes in
  reading order under their chapters), each match one row: the line, cut
  around the match, with the match highlighted. The tab's title counts
  them ("Search — 42 in 17 scenes"). Searching runs as you type, off the UI
  thread, against the files and the open documents' unsaved buffers.
- **What is searched** is the text the writer wrote: a scene's Markdown
  body, without its front matter. Markdown markers count as text in Source
  view terms (`*very*` is found by `very`, and by `*very*` too).
  Annotations live outside the scene file
  ([Annotations](../file-formats/annotations.md)), so comments are not
  searched; the annotation picker finds those.
- **Keys** in the tab: Up and Down (`j`/`k`) through the results, Enter
  opens the document at the match with it selected and keeps the keyboard
  in the panel, Escape goes to the editor. `F4` and `Shift+F4` go to the
  next and previous result from anywhere, as `F7` does for Review.

## Replace

- **Replace** replaces the selected match and moves to the next; **Replace
  all** replaces every match in the results, after a confirmation that
  counts them ("Replace 42 matches in 17 scenes?"). With a regular
  expression, `$1` and `${name}` in the replacement are its groups.
- **Matching case** (an option, on by default when Match case is off):
  a match in capitals gets the replacement in capitals, one capitalised
  gets it capitalised (`harbour` → `port`: `Harbour` → `Port`).
- **Open documents** are changed through their editor, so each change is
  an undo step there and annotations move exactly. **Closed documents** are
  changed through `longhand-core`, which moves their annotations as an edit
  in the app would, rather than leaving them to fuzzy re-anchoring.
- **One commit.** Replace all saves everything it touched and checkpoints
  it as one commit ("Replace “Calder” with “Kader”: 42 in 17 scenes"), so
  History can show and restore it as a whole.
- **Agents** don't get replace: they change prose only through suggestions
  (principle 3). `longhand mcp` gains a read-only `search` tool with the
  same options, which returns matches with their scene and offset.
- In an active revision pass, replacements are marked like any other edit.

## Later: names that follow the story bible (to be planned)

When the writer renames a character or place on its sheet (or changes an
alias), Longhand could offer to update the prose to match. Not part of
milestone 11. What planning has to settle:

- **What counts as the name.** Automatic links already find an entity's
  name and aliases in the prose ([Automatic entity links](entity-links.md)),
  including possessives. The update would start from those matches, plus
  the link overrides that point at the entity, not from plain text search,
  so a different "Mara" with a `no-link` is left alone.
- **Partial names.** Renaming "Mara Calder" to "Mara Kader": should "Calder"
  alone change? Probably per alias, shown before anything is done.
- **How the writer approves it.** Likely as a batch of suggestions, one per
  match, listed in Review, so each can be applied or rejected with the tools
  that exist, and "Apply all" is one step. The alternative is a preview like
  Replace all, applied in one commit.
- **Other files.** Story records, other sheets' prose, notes; agents' open
  proposals that mention the old name.
- **When to ask.** On saving the sheet with a changed name, a one-line
  offer ("Update 63 mentions of Mara Calder?"), never automatically.
