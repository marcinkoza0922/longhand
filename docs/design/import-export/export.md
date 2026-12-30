# Export

[Submissions](../improvements/submissions.md) adds presets, paragraph
limits, a preview and optional export records to this dialog.
[Book layout](../improvements/book-layout.md) adds named print editions
to the Book PDF and page navigation to both PDF layouts.

## Chapter and scene templates

[Templates](../improvements/chapter-and-scene-templates.md) resolve a visible opening separately from the binder title and a marker on each incoming scene. Continuous draft and the export preview use the same resolver. Each writer emits a break only between written scenes, keeping breaks within the prose independent. Standard manuscripts use the binder title and centered `#`. Draft DOCX, ODT and manuscript PDF join EPUB, Markdown and book PDF in using the template choices.

## Draft formatting

Resolve [draft styles](../file-formats/scenes.md#draft-formatting)
and use white-page RGB for built-in colors. Text backgrounds require opt-in. Omit [highlights](../file-formats/annotations.md#highlights).
Standard manuscripts keep
emphasis and small caps. Draft copies use native Office properties, CSS
in EPUB, bracketed Markdown spans or bundled PDF fonts.

## The book

The core builds a `Book` from `structure.toml` and scene files. It holds
the title, byline, language, divisions and chapters. Chapters contain scenes. Each scene contains paragraphs,
headings (levels 2–6), block quotes, scene breaks, centered blocks
(`::: centered`), footnote definitions or raw blocks. Inlines include
text, draft styles, emphasis, strong, small caps (`[x]{.smallcaps}`) and footnote
references. The parser supplements pulldown-cmark with a pass for Pandoc
fenced divs and bracketed spans. It preserves unsupported markup verbatim.
Footnote labels are local to a scene. The model numbers them across the
book to avoid collisions. Each writer (Markdown, DOCX, ODT, EPUB, Typst
for PDF) takes a `Book` and options.

For a [series](../improvements/multiple-manuscripts.md), Export selects
one manuscript before filtering scenes and numbering chapters and notes.
It starts with the active book. Misplaced chapters block export. Archives
include everything.

The export builds its `Book` through [Collation](../sections/collation.md),
walking non-excluded binder items in reading order (or the writer's
ephemeral Collate choices when launched from Collate).
[Hints](../sections/manuscript-levels.md#collation-hints) and hierarchy
auto-detection determine divisions, numbered chapters, unnumbered special
sections (Prologue, Interlude, Epilogue, etc.) and scene breaks; `group`
folders are transparent. Unplaced scenes stay outside the export. A
**status filter**
leaves out scenes below a status (default: none left out; "Final only",
"Revised and up" are the common choices). The default heading is the chapter title.
Scene titles are not exported (they are the writer's labels), and
consecutive scenes of a chapter are separated by a scene break. Synopses,
annotations, revision marks and story records are never exported.

*Settings.* Per project, in `longhand.toml`, committed with the book:

```toml
[export]
byline = "M. K. Hale"           # the name on the cover; default: author
scene_break = "* * *"           # between scenes, except in a manuscript (#)
include = "draft"               # the lowest status exported; default: all
cover = "research/cover.jpg"    # the EPUB's cover image, optional
```

Per writer, in `config.toml`, because it is personal and isn't for the
project's history or its agents: the contact block of a standard
manuscript (`[export] legal_name`, `contact` as lines: address, email,
phone). Empty is allowed; the cover then has the byline only.

*The Export dialog* (`workspace::Export`, "Export…", `Ctrl+Shift+X`;
`leader x`) asks for the format and, for each, its few options, with the
filter; Export then asks for the file with the system save dialog, in the
folder used last (UI state), first `exports/` in the project. New
projects' `.gitignore` lists `exports/`; an existing project gets the line
the first time it exports there. The status bar reports "Exported 84,210
words to Harbour.docx", with the path in its tooltip. Exporting runs off
the UI thread; errors are reported, never half-written files (write to a
temporary file, then rename).

Manuscripts and archives require successful saves in both panes before
the dialog and again before writing. Conflicts or save failures stop the
export and leave the destination untouched.

The [optional snapshot name](../improvements/snapshots-and-backups.md)
in Export applies to the whole project at export time. Longhand records
the name after the manuscript is written successfully.

For EPUB, **Cover** shows a thumbnail and **Choose…** and **Remove**,
shared with Project settings. JPEG, PNG, WebP and GIF are accepted.
Choosing a picture already in the project uses its relative path.
An outside picture is copied unchanged into `research/` under a free name.
The choice writes just `export.cover` immediately, keeping the manifest's
comments. Removing the cover keeps the image file. The contact block in
manuscript formats links to the writer's Settings.

*Formats.*

- **Markdown**: one file, Pandoc-compatible. YAML metadata (`title`,
  `author`, `lang`), `# ` chapter headings, the scene break as `* * *`,
  fenced divs and bracketed spans as written, footnotes renumbered.
- **DOCX in Standard Manuscript Format**, with `docx-rs` (writer only;
  MIT, it reuses the `zip` the tree already has). Letter or A4 (from the
  locale, changeable), 1-inch margins; Times New Roman 12 pt, or Courier
  New (an option); double-spaced, half-inch first-line indents, no space
  between paragraphs. Cover page with no header: legal name and contact
  block top left, approximate word count top right ("about 84,000 words":
  nearest 1,000 from 10,000 words, nearest 100 below), title and byline
  centered halfway down. Every other page has the header "Surname / TITLE /
  page" at the right, with a real page-number field. Each chapter starts
  on a new page, a third of the way down, its title centered. Scene breaks
  are a centered `#`. Italics stay italics. "END" closes the manuscript.
  Block quotes are indented half an inch more on both sides; footnotes are
  Word footnotes. DOCX and ODT mark generated cover and end paragraphs
  with distinct style IDs (`LonghandCover`, `LonghandCoverTitle` and
  `LonghandEnd`) so reading an export skips the cover and closing mark
  while preserving the writer’s own centered text.
- **ODT**, the same layout, written by hand (no crate writes ODT):
  `mimetype` first and stored, `META-INF/manifest.xml`, `meta.xml` (with
  the word count), `styles.xml` (page layouts, a first-page master for the
  cover, the header with `<text:page-number>`), `content.xml`.
- **EPUB 3**, written by hand (`epub-builder` would pull in another `zip`
  major and defaults to EPUB 2): `mimetype` first and stored,
  `container.xml`, the OPF (`dc:identifier` is `urn:uuid:` + the publication
  id, `dc:language` from `[language] dialect`, `dcterms:modified`),
  `nav.xhtml`, one XHTML file per chapter, a small stylesheet (first-line
  indents, no indent after a heading or scene break, the scene break
  centered), the cover image if set. Footnotes are endnotes per chapter,
  linked both ways (`epub:type="noteref"`/`"footnote"`).
- **PDF**, by generating Typst markup and compiling it with Typst (0.15)
  embedded. Two layouts: **Book** (a reading copy: 5.5 × 8.5 in or A5,
  Libertinus Serif, running heads, chapter openings on a new page) and
  **Manuscript** (the DOCX layout above, in Courier Prime, OFL, bundled).
  Only the app builds `longhand-pdf`, behind the default `pdf` feature.
  Disabling it removes PDF from the dialog.

*Project archive.* "Export project archive…" (`workspace::ExportArchive`)
packs the named project folder into `<Title>.longhand.zip`, excluding
`exports/` and including `.git` only with "Include history". Opening an
archive (Open project…, command line or double-click) prompts for a
destination, defaulting to an unused sibling such as `Harbour.longhand`
or `Harbour (2).longhand`. Longhand unpacks it, initializes any missing
repository (first commit "Unpacked from Harbour.longhand.zip") and
opens the project with its original ID. Entries
that would land outside the folder (`..`, absolute paths, links) are
refused. Generated [folder icons](../project-layout.md) stay local.

The [Notes and Research Phase 1 proposal](../improvements/notes-and-research/files.md#portable-archives)
adds an independent choice to package linked research with the project.

On Linux, `longhand install-desktop` registers `longhand.desktop`, hicolor
icons and MIME associations for `*.longhand.zip` and `longhand.toml`.
Wayland matches the app ID. X11 gets a bitmap. Windows embeds the icon
in the executable. macOS installation creates a per-user app bundle.

*Agents.* No MCP tools for import and export in this milestone.

*Testing.* Golden tests compare normalized XML for a small `Book`.
Run `cargo nextest run --run-ignored only external_checks pdfcraft` to
check Office files with WordCraft and LibreOffice, EPUBs with epubcheck
and calibre, and PDFs with PDFCraft. Set `LONGHAND_REQUIRE_CHECKERS=1`
to fail on missing tools or `LONGHAND_EXPORT_KEEP` to keep the files
and renders. Use `cargo xtask export <format>` to export the sample.

**Settled while building it (milestone 8).**

- *Manuscript model.* `[language] dialect` holds a spelling name
  (`british`), so `Book.language` maps it to a tag (`en-GB`); a value
  shaped like a tag is kept, anything else is `en-US`. Soft line breaks
  are spaces; empty quotes and centered blocks are dropped. Fenced divs are
  found at the top level and in block quotes, not in lists or footnotes;
  a span of another class than `smallcaps` stays raw. A `#` alone on a
  line is a scene break (CommonMark reads it as an empty heading).
  `BookOptions { min_status: None }` keeps every scene;
  `BookOptions::for_project` gives the project's `[export] include`.
- *Markdown.* Thematic breaks are written as they are, any other scene
  break as an escaped paragraph (`\#`). A footnote reference with no
  definition is written escaped, so it can't take another scene's number.
  Straight quotes and `--` aren't escaped: Pandoc's smart typography may
  act on them.
- *Empty scenes* are left out of every format, with the scene break they
  would get (`Chapter::written_scenes`).
- *All three manuscripts (DOCX, ODT, PDF) agree.* The cover is unnumbered
  and the first page of text is page 1. Every paragraph is indented, the
  first after a title or break too. The running head is "Surname / TITLE /
  n", the title in capitals, shortened past 30 characters (subtitle, then a
  leading article, then whole words). The cover shows the title as typed
  and "by <byline>", left out when the byline is empty. Headings inside a
  scene are centered paragraphs, level 2 bold and deeper italic; chapter
  titles are real level-1 headings (navigation panes, PDF bookmarks). Raw
  blocks are plain text with their line breaks. Footnotes are single-spaced.
  In a PDF manuscript, small caps are capitals (Courier Prime has none).
- *DOCX.* `docx-rs` is vendored (`vendor/docx-rs/LONGHAND.md`) for small
  caps, the footnote mark (`w:footnoteRef`, without which Word shows no
  number), core properties (title, creator, language) and `w:lang`. The
  created and modified dates are the export time.
- *ODT* is ODF 1.2, with a `settings.xml` so LibreOffice keeps the space
  above a chapter title at the top of a page; `meta:word-count` is exact.
- *EPUB.* Each chapter's notes are `<aside epub:type="footnote">` in an
  endnotes section at its end, linked both ways; a second reference to a
  note gets its own id. Navigation labels are English.
- *PDF.* Typst 0.15.1 with `typst-assets`' fonts (no typst-kit, no system
  fonts, no network) and Courier Prime 3.018 (OFL, `crates/longhand-pdf/
  fonts/`). Every text the writer typed is emitted as a Typst string, never
  parsed as markup. No creation date, so the same book gives the same
  bytes. Book layout: page numbers run from the title page, chapters open
  on odd pages, no running head on openings or blanks. Comemo's cache is
  evicted after each export.
- *Parts (milestone 16).* `Book::divisions` are the upper sections that
  are `in_book` and have a chapter in the book, with their rank among the
  levels used; `Book::contents` walks them and the chapters in order. A
  book without any is exactly what it was. A title page has the title
  halfway down (a chapter's is a third), and chapters follow on a new page.
  DOCX and ODT use Heading 1 for the top level used and the next for those
  under it; Markdown shifts the headings inside scenes as well, to at most
  level 6; EPUB has `part-N.xhtml`, nested in `nav.xhtml` and `toc.ncx`.
  LibreOffice ignores the space above a DOCX title after a page break, for
  parts as for chapters; Word doesn't.
- *Archive.* Symlinks, special files and non-UTF-8 names are skipped and
  listed (`ArchiveSummary::skipped`). Unpacking treats a history from an
  archive as untrusted: its `.git/config` is replaced by a fresh default
  (remotes aren't carried over), and `hooks/`, `info/attributes`,
  `config.worktree`, `worktrees/`, `commondir` and object alternates are
  left out; a `.git` that is a file starts a fresh history. The `.git` of a
  repository inside the project (a clone in `research/`) is left out both
  when packing (and listed as skipped) and when unpacking: its config could
  run programs.
- *In the app.* Page size defaults from the locale (Letter in the US,
  Canada and most of Latin America). `install-desktop` also registers
  `application/x-longhand-project` for `longhand.toml`. Because the Linux
  portal can't pick files and folders together, "Open project archive…"
  is its own command. The folder watcher ignores `exports/`. The welcome
  screen has its own palette. The book is built on the UI thread
  (`Project` isn't `Clone`) and written on a background one.
