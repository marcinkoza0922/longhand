# Book layout (milestone 41, planned)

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
