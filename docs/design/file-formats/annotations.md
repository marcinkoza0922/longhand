# Annotations

Annotations are stored **outside the scene file**, one JSONL file per scene,
in the style of the W3C Web Annotation text-quote selector. Codex feedback uses
`entry-annotations/<entry>.jsonl` with [typed locations](../improvements/unified-review/records.md#locations).

```json
{"id":"a7f3","kind":"comment","author":"agent:claude","created":"2026-12-13T10:02:00Z",
 "anchor":{"quote":"nobody was waiting","prefix":"evening tide, and *","suffix":"*.","hint":142},
 "body":"Earlier draft had the harbourmaster here — intentional cut?","status":"open"}
{"id":"b210","kind":"suggestion","author":"harper","anchor":{…},"replacement":"its","status":"open"}
{"id":"c004","kind":"link","anchor":{…},"target":"captain-reyes"}
{"id":"c006","kind":"link","anchor":{…},"target":"michael-reinford","field":"born"}
{"id":"c005","kind":"no-link","anchor":{…}}
```

Kinds:
- `comment`: a margin note.
- `suggestion`: carries a `replacement` and has an **Accept** button. Acceptance
  requires an unambiguous match to the original passage or insertion point.
- `link`: a manual entity link, optionally targeting a specific Codex `field`
  (and `field_value` for list items such as `aliases`).
- `no-link`: suppresses an automatic link.
- `todo` and `provisional`: draft marks on scene prose that stay in the
  collated manuscript and exports, flagged with a warning in Collate and
  Export. Clearly distinguished in the editor (enclosed in a rounded,
  color-coded filled box, with an amber box and contrast-checked text for
  `todo`, and a cyan box and contrast-checked text for `provisional`) even
  on a clean page unless explicitly hidden. Neither mark underlines text, so
  spelling and grammar underlines work normally inside them. Text cannot be
  marked as both `todo` and `provisional` at the same time; marking or
  placing an overlapping mark of the opposite kind replaces the existing
  one. Clearing the mark from the hover card, context menu or inspector
  removes the annotation and leaves the prose intact.
- `reader-highlight` is a [private highlight](#highlights)
  owned by the writer, anchored like a comment. The optional
  `highlight_color` stores a literal `#RRGGBB` or a built-in
  [slot](../ui/themes.md#page-appearance). Gold keeps the name `gold`. Continue
  to read `green`, `blue`, `pink` and `red` from existing highlights.
  Missing or unknown values display as gold. Keep it outside draft
  formatting, manuscript exports and agent annotation lists.
- `next-time`, `cut` and `scene-version` belong to the writer
  ([milestone 26](../improvements/coming-back-tomorrow.md)). Each marks
  a point. A reminder's `body` is its text. A cut's `body` is a standalone
  Markdown fragment, `original` the exact source removed, and `replacement`
  any delimiters and spaces left behind. A version keeps its name in
  `body` and the scene's prose in `original`. These
  stay out of the agent's annotation lists. The reminder's separate Inbox
  copy is searchable like any note.

**Re-anchoring.**
- When text is edited inside the app, annotation positions are updated exactly.
- When files change outside the app, annotations re-attach by fuzzy matching
  on the quote plus its prefix and suffix. Anything that can't be placed
  confidently goes to an **Orphaned annotations** list for manual placement.

**In the app** (milestone 4):

- A project loads every scene's
  annotations when it opens and attaches them to the prose, so `link` and
  `no-link` overrides apply in the mention index for every scene, not only
  the open one. A line that doesn't parse is reported as a problem and kept
  verbatim on save; unknown keys and kinds survive a round trip.
  Unsupported kinds such as `revision` remain private and have no controls.
  See [Removing Previous Edits](../improvements/remove-previous-edits.md).
- Fields: `id` (short random hex, unique in its file), `kind`, `author`
  (`human` for the writer, `harper`, `agent:<name>`, `reader:<name>`), `created` (RFC 3339,
  UTC), `anchor`, `body`, `replacement` (suggestions), `target`, `field`,
  `field_value` (links), `reply_to` and `status` (`open`, `resolved`,
  `applied`, `rejected`). `anchor.hint` is the byte offset of the quote in
  the prose.
- A [returned draft](../improvements/returned-drafts.md) adds a
  `returned` object with the `submission` UUID, `file_blake3`, stable
  `item` fingerprint and original `anchor`. A suggested insertion has
  an empty quote. Accept checks the original target even after a save
  refreshes the live anchor. An unsafe replacement stays pending.
- Format 13 saves the original suggestion target as `expected`. For older
  records capture the returned anchor or saved anchor before attaching to
  live text. Write it on the next annotation save. Decisions add
  `decided_at`. A suggestion can carry an `issue` slug.
- The core also reads `entry-annotations/<entry>.jsonl` for comments,
  replies and text suggestions. See [Review records](../improvements/unified-review/records.md)
  for the slot and evidence fields.
- **Threads**: a reply is a `comment` with `reply_to` set to the first
  comment's id and no anchor of its own. Resolving resolves the thread.
- **Re-anchoring.** An edit before an anchored range shifts it; an edit
  inside it grows or shrinks it; an edit that removes all of it orphans
  the annotation (nothing is deleted). The stored quote, prefix, suffix and
  hint are rewritten from the prose on every save. Attaching runs in
  order: the quote at the hint, then the occurrence of the quote whose
  prefix and suffix match best, then a fuzzy match of the quote (edit
  distance at most a quarter of its length, with the prefix and suffix
  breaking ties); otherwise orphaned.
  - Edges: inserting exactly at a range's start shifts it and at its end
    leaves it alone (neither grows it); an edit overlapping one side from
    outside trims that side; replacing exactly the range's text keeps the
    annotation on the new text.
  - Away from the hint, a place must be *confident*: about two words of
    the prefix and suffix match (or all of one side, at the scene's start
    or end), or the quote is long (32 bytes or more). Otherwise a comment
    on a deleted "Mara" would jump to the next "Mara"; it is orphaned
    instead.
  - Saving new prose re-attaches the scene's annotations in memory the
    same way; the editor then saves them with their exact ranges.
- Scene comments use the selected prose or the word at the cursor. Suggesting can also start at a cursor.
  The prompt quotes the passage as displayed, while the anchor and the
  replacement field keep the source text. Replies still work at the cursor.
- In the editor, a comment's range gets a faint background and a gutter
  icon that previews the comment on hover. A suggestion shows its replacement struck-through-and-inserted on
  hover, with **Accept** and **Reject**. Annotations for the open scene are
  listed in the inspector (with the orphans, each with **Place at
  selection**) and in the annotation picker. Comments and suggestions
  hidden by `resolved`, `applied` or `rejected` are kept in the file and
  shown in the inspector under "Closed".
- The editor saves annotations with the scene: same autosave, same commit.
  Annotation-only changes (adding a comment) schedule a save too.
- **Undo.** Applying, rejecting and resolving are steps of the editor's
  undo history: an apply goes with its text edit, a reject or resolve is a
  step that changes no text. Undoing one puts the annotation's status and
  place back (an applied suggestion is open again on its original text);
  redo does it again. Adding, placing and deleting are not undo steps.
  Undoing a prose deletion restores the exact locations of comments,
  suggestions and issue passages it detached. Leave earlier orphans
  and passages placed manually since the deletion alone.
- **Deleting** a comment that has replies, or a note whose body someone
  else wrote (an agent, Harper), asks first, from every way of deleting
  (card, command, inspector). The writer's own notes go at once.
- Comments, replies and suggestions may run to several lines: in their
  dialog Enter starts a new line, Ctrl+Enter (or the button) submits and
  Escape cancels. Cards show every line; the inspector, the first.
- `link` and `no-link` are made from the editor ("Link selection to
  entity…", "Don't link here") and removed from the hover card.
- Keys: in Helix and Vim, annotation commands are a `leader c` group
  (`c` comment, `s` suggest, `r` reply, `d` resolve, `a` accept, `x`
  reject, `l` link, `n` don't link, `u` remove link, `D` delete), `]c`/`[c`
  move between them, and `leader A` opens the annotation picker (`leader a`
  is "fix diagnostic", as code actions are in Helix). In Standard they are
  `Ctrl+Alt+…` chords (`M` comment, `Shift+M` suggest, `.`/`,` next and
  previous) and `Ctrl+Shift+O` opens the picker.
- [Issues](../improvements/unified-review/issues-page.md) opens in the editor and lists feedback and checks across the selected scope.

## Highlights

The scene editor and Continuous draft share each highlight. **Highlighter**
paints a stroke on release, recolors overlapping highlights and joins
touching highlights of the resulting color. A click alone leaves no mark.
Shift+click erases the shortest highlight under the pointer. Each change
is one undo step. Right-click, Escape or a second click on **Highlighter**
ends the tool.

**Story › Highlight** toggles a highlight for the selection or switches
the tool on or off at a cursor. **View › Marks › Highlights** controls
visibility independently of Clean page. The bottom panel lists highlights
by scene or project and offers color changes and removal.
The [project palette](../improvements/custom-colors/README.md) supplies
display names. Group marks by stored color identity and preserve existing
RGB Gold and legacy names when accepting an unchanged choice.

A writer’s `ignored-proofreading` line stores a UUID, text slot, rule, diagnostic kind and exact anchor. Its sidecar identifies the document. Notes use `annotations/notes/<note path>.jsonl`. These lines have no feedback status or replies.
