# Import and export

- [Export](export.md): the manuscript model, the Export dialog, Markdown, DOCX, ODT, EPUB and PDF, the project archive.
- [Import](import.md) covers Scrivener projects and the assisted split for DOCX, ODT, RTF, Markdown and plain text manuscripts.
- [Adding documents to the project](../improvements/adding-documents.md) proposes how binder drops and file pickers use these readers.

Export supports individual manuscripts and [draft styles](../improvements/draft-formatting.md)
with [chapter and scene templates](../improvements/chapter-and-scene-templates.md)
and [submissions](../improvements/submissions.md).
Compare [returned drafts](../improvements/returned-drafts.md) against
recorded DOCX exports. [Book layout](../improvements/book-layout.md)
adds print editions with a live PDF preview.

**Export**
- **Project archive**: the project folder zipped, without `.git` by default.
  It uses the `.longhand.zip` extension and its own MIME type
  (`application/x-longhand`), so it opens with a double-click and is unpacked
  into a folder.
- **Manuscript**: produced natively, without Pandoc as a dependency:
  - DOCX in Standard Manuscript Format, plus ODT, via Rust writer crates
    chosen in milestone 8;
  - EPUB, built natively;
  - PDF, by generating Typst markup and compiling it with Typst embedded as a
    library;
  - a single Markdown file (Pandoc-compatible, so Pandoc can still be used
    by hand for anything else).

**Import**
- **Scrivener `.scriv`**: parse `.scrivx` for structure, convert the RTF
  documents into scenes, and map synopses and labels into scene details.
- **DOCX / ODT / RTF / Markdown / plain text**: an assisted split. The user chooses split rules
  (headings, scene-break markers) and previews the resulting chapters and
  scenes before importing.
