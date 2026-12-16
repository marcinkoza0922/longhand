# Reliability (milestone 24, done)

The [novelist’s review](novelist-review.md) asks whether a writer can
trust the page, come back tomorrow and send the right words to an editor.
This milestone covers four ways that trust could be lost.

- **Pasting and editing.** [Formatted scenes](../editor/README.md#editing-across-formatting)
  take paragraphs, line breaks and emphasis from a matching HTML clipboard
  fragment. Edits to hidden emphasis markers and text are one undo step.
  `workspace/tests/reliability.rs` follows a passage through Standard, Vim
  and Helix, splits it inside italics, deletes across the boundary, undoes,
  reopens the HTML and reads back the DOCX and ODT.
- **Import.** The [split preview](../import-export/import.md) flags
  comments, change tracking, unsupported objects, hidden text and tables
  before the chapter list. Changing the split rules keeps those warnings.
  Reviewing a returned draft against an earlier version is separate work.
- **Export.** [Manuscripts and archives](../import-export/export.md)
  check both panes twice, before showing the dialog and before writing.
  The writer can resolve a conflict and try again without losing the open
  text or replacing an earlier export.
- **Project files.** Commands that edit [novel settings](../ui/novel-settings.md)
  change the relevant keys in the latest `longhand.toml`. Renaming the
  default calendar also checks the manifest before changing any references.
  The file format stays at version 4.
