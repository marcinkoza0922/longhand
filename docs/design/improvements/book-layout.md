# Book layout (milestone 41, done)

Design a print edition of a finished manuscript. Keep the familiar
[book PDF](../import-export/export.md) as the starting point. Build a
visual editor over Longhand’s Typst templates, with a live preview of
the actual pages. Writers can use every control without editing Typst.

## From a draft to a book

- Choose a manuscript and name an edition, such as *Paperback* or
  *Large print*. Store each edition’s choices in a versioned project file
  keyed to its book. Leave the prose and other editions alone.
- Set trim size, facing pages, inside and outside margins, gutter, body
  font, size and leading. Map [draft styles](draft-formatting.md) onto
  print styles. Show missing faces and substitutions. Keep draft-only
  highlights out of the print edition by default.
- Use the [chapter and scene templates](chapter-and-scene-templates.md)
  for titles and ornaments. Control opening on a right-hand page, space
  above the title, drop caps, first paragraphs and how short lines fall
  at a page boundary.
- Add and order front and back matter, including a title page,
  dedication, contents and acknowledgements. Set running heads, folios
  and where numbering restarts. Show blank pages and where a header
  is suppressed. Keep this material out of drafting goals.

## Trust the preview

Use the same book model, fonts, Typst compilation and PDF for preview
and export. Reuse [submission preview](submissions.md) navigation. Jump
to a chapter, compare facing pages and inspect at print size. Render
away from the editor thread. Label an older preview while rendering and
on failure. Export only a successful result for the current settings
and text. Standard Manuscript Format keeps its fixed conventions.

Keep the existing optional PDF build. Without it, preserve edition
settings when saving the project. Keep project text inert when producing
Typst input. Editing arbitrary Typst source is outside this milestone.

**Check** two editions of the same book with a long title, alternating
POVs, a footnote near a page boundary, an intentional blank and a missing
font. Compare preview and output page counts, openings, headings and
folios. Switch back to a standard submission and verify the draft and
submission settings are unchanged.

## Implementation

- **Export › Manuscript › PDF › Book** offers the reading copy and
  the selected book’s editions. An edit stays in the dialog until
  **Save edition**. **Make a copy** starts a separate entry. Export can
  write an unsaved design. Selection, status filter, private highlights
  and submission presets remain separate from edition settings.
- The version 1 table in [the manifest](../project-layout.md) has a
  stable slug. Each write checks the original against disk and patches
  one key. Book ID changes carry the editions with the rest of the book
  settings. Readers without the editor retain the tables as extra keys.
- Map style IDs before the shared sample builder resolves scenes, notes
  and headings. A reset clears the named properties before applying
  print font and size. Explicit runs still override the result.
  Use the same bundled font catalogue as reading copies. A missing
  family uses Libertinus Serif and keeps its requested name on disk.
- Each ordered matter item begins a page. Contents and chapter jumps
  follow the laid-out headings and openings, including hidden titles.
  Physical position controls sides and blank pages. Logical numbering
  starts on the first page, the first body page or the first chapter.
  Extra pages never enter the manuscript model or word totals.
- The editor debounces changes. Both Typst compilation and conversion
  of the current page or spread to SVG run on background workers.
  The last displayed sheets can remain visible with a warning after
  invalidation. Export checks the current proof, saved edition and
  project again after the file chooser. Print size uses 96 logical
  pixels per inch and depends on display scaling.
