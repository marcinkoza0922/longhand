# Returned drafts (milestone 37, done)

An editor comments on a sentence in chapter three. The writer has
rewritten the sentence since sending the sample. **Compare returned
draft…** shows all three versions and lets the writer decide what to
keep. [Import document](../import-export/import.md) adds
new material.

## Compare before changing anything

1. Choose a returned DOCX and the [submission](submissions.md) it came
   from. Show the book, date and included chapters. Keep the returned
   file untouched. An unavailable baseline needs recovery or a different
   selection before comparison.
2. Read the original export, the editor’s text and comments, and the
   current scenes. Recognize plain edits and tracked insertions and
   deletions. Avoid counting the same change twice. Report unsupported
   markup in the preview, including changes to objects and tables.
3. Match passages against the sent sample using its paragraph map,
   headings, order and surrounding words. Follow scene IDs into the
   current draft. Let the writer confirm ambiguous matches, inspect
   unmatched passages and place a comment manually. A missing chapter
   or the end of a word-limited sample implies no deletion.
4. Show proposed edits, comments, already applied changes and conflicts
   separately. If both people changed the same passage, show sent,
   returned and current text together. Never guess at a replacement
   when the target moved or disappeared.

## Bring selected items into Issues

Create only the writer’s chosen [comments and suggestions](../file-formats/annotations.md).
Keep their attribution, the associated export and a stable identity for
each imported item. Repeating a comparison must not duplicate them.
Recheck anchors before writing and when applying. A comment can stand
alone. An insertion needs an explicit position and enough surrounding
text for the writer to verify it. Leave uncertain edits pending.

Use the existing Apply, Reject, reply and undo actions. Keep unresolved
items accessible after reopening. Preserve earlier annotations, emphasis,
footnotes and pass marks. Cancelling comparison leaves the project alone.

**Check** one returned chapter first. Include a repeated line, a changed
comment anchor, an insertion, an edit the writer already made and a
tracked deletion. Then compare a partial export after a split and reorder.
Reopen Project review, reject one item, apply another, undo and compare again.
Verify that only deliberate applications changed prose.

## Implementation decisions

- **Compare returned draft…** opens beside each recorded Word export in
  **Snapshots and backups…**. The palette starts with the list of
  recorded DOCX exports. Both require available history. Check the pinned revision and source ranges,
  then compare the saved export text with the reader’s copy and both
  panes’ live text on a background thread. Cancelling needs no save.
- Use the pre-revision text to align paragraphs and the accepted
  text to find edits. Preserve revision and comment bylines. Plain
  edits use the last editor from document properties if available.
  Headings narrow the search. Missing paragraphs alone never imply
  deletion. Only offer a new paragraph between consecutive matching
  neighbours. Report unsupported content and keep note text, objects,
  tables and layout changes out of the comparison.
- Look first in the scene with the recorded ID. Offer a choice for
  repeated text and exact matches in other scenes in the same book.
  Compare the writer’s and reader’s edits at word boundaries. Show
  overlaps and unmatched text for manual review. A comment can be
  placed on the writer’s selection or a current paragraph. Check
  proposed replacements on a copy through the manuscript parser.
- **Add to Project review** saves both panes and checks every selected target
  before writing scene annotations. The annotation identity belongs to
  the submission and reader item, independent of the current scene and
  the DOCX package bytes. Repeating the comparison skips open and
  closed items. A partial write can be retried. Reject or resolve an
  item to keep that decision on file. Deleting it removes the record.
