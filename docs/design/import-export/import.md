# Import

For DOCX and ODT the reader maps supported text and paragraph properties
to [draft formatting](../file-formats/scenes.md#draft-formatting). It
resolves inherited styles locally and flags unsupported formatting in the
preview. The HTML clipboard reader accepts a subset of inline CSS and
semantic tags. Paste as plain text uses only the text representation.

**In the app (milestone 8).**

*Import.* Both kinds of import first build a plan (chapters, scenes with
their Markdown and metadata, notes, research files, and warnings) without
touching anything, show it, and only then write it. Scenes get ids from
their titles like new scenes do. The import is one commit ("Imported 42
scenes from Harbour.scriv").

For imports into a [series](../improvements/multiple-manuscripts.md), pick
the target manuscript from the selection or open scene. Ask the writer when
the destination is ambiguous. The preview names the destination and keeps
its ID until import. Map headings to the levels inside that manuscript.

- **Scrivener** (`app::ImportScrivener`, "Import Scrivener project…", on
  the welcome screen and in the palette) makes a **new project**. It reads
  the `.scrivx` with `roxmltree`, Scrivener 3 (`Files/Data/<UUID>/`) and 2
  (`Files/Docs/<n>.rtf`) alike, picking the layout from the ids the binder
  actually has. The Draft folder becomes the manuscript: each top-level
  folder, or text with children, is a chapter (its own text, if any, is
  its first scene); its texts are scenes, deeper levels flattened into it
  in order; each top-level text with no children is a chapter of one
  scene. Folders that hold only folders are parts (since milestone 16);
  above those, flattened with a warning. Synopsis →
  `synopsis`; status → `status` when its name matches one of ours
  (otherwise `scrivener_status`, kept), label → `label`;
  `IncludeInCompile = No` → `compile: false`, kept and warned about.
  Document notes become `notes/<scene>.md`. The Research folder: texts to
  `notes/`, other files (images, PDFs) copied to `research/`, keeping the
  folder tree. What has no scene to go with becomes a note as well: the
  synopsis and notes of folders and of images and other files, and the text
  of the Draft and Research folders themselves. File names are cut to 190
  bytes, so they fit common file systems in any script. Trash is skipped. RTF goes to Markdown through our own
  converter (no crate handles Scrivener's RTF: code pages, `\uN` with
  `\ucN`, Cocoa line breaks, pictures to skip): paragraphs, italic, bold,
  page breaks dropped, typographic characters kept as Unicode; anything
  else is plain text. Inline comments and footnotes in the RTF are dropped
  with a warning for now.
- **DOCX, ODT, RTF, Markdown or plain text** (`workspace::ImportManuscript`, "Import
  manuscript…") adds chapters to the **open project**, after the last
  chapter. On the welcome screen it makes a **new project** (milestone
  25). The same split preview uses the default levels. Create project…
  suggests a folder beside the source and uses the Scrivener import’s
  project creation and history. Both build in a temporary folder beside
  the chosen destination and rename it into place on success. The title
  comes from the file name without its extension. Only the chapters shown
  are in the new novel.
  Standalone RTF uses the Scrivener RTF reader and passes its warnings to the split preview.
  DOCX is read with our
  own forgiving reader over `word/document.xml` and `styles.xml` with
  `quick-xml` (docx-rs's reader hangs on some damaged files): paragraphs,
  heading levels from the style's outline level, italic, bold, page
  breaks, centered paragraphs, block quotes from Quote styles, footnotes,
  and endnotes (as footnotes). ODT reads `content.xml` with named styles
  from `styles.xml` and automatic styles from the document. It follows
  paragraph and character style inheritance, takes heading levels from
  `text:h`, and maps line and page breaks, notes, quotes, centering, bold
  and italic into the same blocks as DOCX. Both readers bound individual
  XML parts to 256 MiB. Page layout, images, comments and change history
  stay outside the manuscript. Accepted imports write HTML scenes.
  The split preview shows warnings above the chapters. DOCX and ODT
  report comments, tracked changes, objects, hidden text and flattened
  tables once per kind, including occurrences in notes. These warnings
  survive changes to the rules. The original stays in place.
  The **split** view (in the editor area) shows the rules on the left and
  the result on the right, updated as the rules change: chapters start at
  a heading of level 1 (or 2), or at a line matching a pattern ("Chapter
  12", "XII"); scenes start at a scene-break line (`***`, `* * *`, `#`,
  a centered short line of symbols), at a heading one level down, or at a
  page break. Chapter titles come from the heading or line that starts
  them; scene titles from a scene heading, or "<chapter> – <n>". Each
  chapter and scene shows its word count and first words; Import writes
  the result.

**Settled while building it (milestone 8).**

- *Scrivener.* A missing `IncludeInCompile` means not compiled (Scrivener
  writes it only when checked; seen in real 2.x and 3 projects, not
  documented). Status names: To Do → idea; In Progress, First Draft →
  draft; Revised Draft → revised; Final Draft, Done → final; ours match
  without case; others go to `scrivener_status`. A sub-folder's title is
  kept as `scrivener_folder` on its first scene. Footnotes and inline
  annotations are escaped text in Scrivener's RTF (`{\Scrv_fn=…}`), and
  comments are `scrivcmt://` links; all are counted and dropped. A Scrivener
  import makes two commits ("Created project", then "Imported …").
- *Markdown.* A `---` at the very start opens frontmatter only if the next
  line isn't blank and the block is a YAML mapping; otherwise it is a scene
  break, and nothing is left out.
- *Emphasis (RTF, DOCX and ODT).* Markdown doesn't count a `*` between
  punctuation and a letter on the wrong side (`*wait—*he said`), so the
  punctuation goes outside: `*wait*—he said`. Both importers place their
  markers with `import::emphasis`.
- *DOCX reader and split.* A pattern with letters also matches "Chapter
  12: The Return" (the whole line is the title); a bare `#` pattern never
  does, and Roman numerals must be well formed, so "Mix" isn't one. With
  no chapter start at all, the text is one chapter "Chapter 1"; text
  before the first is "Front matter"; headings above the chapter level
  ("Part One") are parts (below). Bold and italic from a
  heading's or quote's paragraph style are ignored. Table of contents and
  hidden text are skipped; tables become paragraphs. A scene's own notes go
  to `notes/<id>.md` under a link back to it.

**Parts (milestone 16).** Both imports make sections of the level right
above the chapters. The open project's own levels are used; if it has only
one, parts are left out, with a warning.

- *DOCX, ODT and Markdown.* Text between a part's heading and its first chapter
  becomes a chapter titled like the part. One heading alone above every
  chapter is taken for the book's title and left out, with a warning,
  unless it reads as a numbered part ("Part One", "Book 2", "Act III").
  When level-1 headings read like that and have level-2 headings under
  them, the rules start at level 2.
- *The split view* shows each part above its chapters.
