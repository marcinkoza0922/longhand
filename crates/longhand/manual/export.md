# Import and export
<!-- keywords: compile, output, publish -->

Longhand assembles your scenes into a Word or OpenDocument manuscript, an EPUB e-book, a PDF or a Markdown file with any images alongside it. To back up or move the whole project, export it as a **project archive**.

## The Export dialog
<!-- keywords: compile, print, save as, publish, submit -->

**Export…** ({workspace::Export}) opens the Export dialog. Choose a format,
set its options and check the preview. **Export…** in the dialog (or
`Enter`) asks where to save the file.

The options and preview scroll independently. The top of the preview
shows the selected book, chapters, scenes, exported word count, filters
and exclusions. In a smaller window, choose a format by file extension
above **Options** and scroll down for **Save snapshot**.

- The first time, it opens in the project's `exports/` folder. After that, it opens in the folder you exported to last.
- The file is named after the novel's title, such as `Harbour.docx`. If you type a name without the extension, Longhand adds it, and asks before replacing a file that already has that name.

In a [series](structure.md#writing-a-series), check **Manuscript** before exporting. Longhand starts with the selected or open book, or the first book if none is active. The title, byline, EPUB cover, chapter order and footnotes belong to that book. Choosing or removing its cover here changes only that book. To inherit the shared cover again, reset the book’s cover in **Project settings › Export**. If the structure is misplaced, correct it in the binder before exporting.

Longhand saves both panes before exporting a manuscript or a project archive.
It checks again after you choose a file. If a save fails or a file has
changed on disk, export stops and the destination stays untouched. Resolve
the problem in the pane with unsaved edits, then export again. If the
draft or settings changed since the preview, check the refreshed copy
and choose **Export…** again.

Export runs in the background so you can go on writing. When it's done,
hover over the status bar message to see where the file is. A failed
export leaves no half-written file.

To keep a [snapshot](files.md#snapshots-and-backups), enter a name under
**Save snapshot**. It covers the whole project, including scenes left out
by the status filter. The name appears in History only after a successful
export. Leave the field blank to export without naming a draft.

`Escape` closes the dialog without exporting. Longhand remembers the format you chose, and the PDF options, for the next time.

### Submissions and reader copies
<!-- keywords: agent, sample, chapter range, word limit, beta reader, preset, sent, record -->

Export opens on **Manuscript**, with the whole book selected. Switch to
**Submission** for a standard Word manuscript or **Beta reader** for a
book PDF without a contact block. In builds without PDF support, Beta
reader starts with draft formatting in Word. For a manuscript, clear
**Include contact block** to leave your details off this copy.
To edit the shared contact lines, choose **Close Export and open Settings**
below **Contact**. This closes the dialog without exporting. You can also
press `Tab` from **Contact**, then `Enter` or `Space`.

For the first three chapters up to 10,000 words, enter `1-3` in
**Chapters** and `10000` in **Word limit**. You can also enter a list
such as `1, 3-5`. Longhand uses the book’s chapter numbers and reading
order. Clear either field to remove that limit.

Longhand applies **Scenes** first, then stops at the last complete
paragraph that fits. If the first paragraph is too long, raise or clear
the limit. The count includes headings you wrote inside scenes. It
excludes generated titles, breaks and footnotes, so it can differ from
the status bar. Notes referenced in the sample travel with it. The warning
counts TODO and provisional passages only where they appear in the sample.

Check the opening, ending, any partial chapter and the scenes under
**Included in reading order**. For PDF, wait for the pages and use
**First**, the arrows or **Last** to look through them. Other formats
show approximate layout because the reader controls pagination.

**Save preset** keeps the format, styling, **Embed images** choice, status filter, chapter
numbers and limit for this project on this device. Submission and Beta
reader remember their choices separately when you export. Check the
numbers again after moving chapters or choosing a different book.

Choose **Keep a record of this export** to save the sample with a
[snapshot](files.md#snapshots-and-backups) of the whole project. The
name is optional. The entry includes the exported passages, chapter
order, settings and a fingerprint of the file. Your contact block
stays out of the entry. Save a copy with contact details outside
the project or in `exports/`. If recording fails after the file is
written, **Retry recording** leaves that file alone.

Export saves a local copy. After you send it, choose **Mark as
sent** beside its entry in **Snapshots and backups…**.

### Comparing a returned draft
<!-- keywords: Word, DOCX, reader comments, tracked changes, redline, editor, compare returned draft -->

Choose **File › Version Control › Snapshots and Backups…**. Beside the
recorded Word export the reader received, choose **Compare returned draft…**.
The palette command asks you to pick the export first. If History is
unavailable, open the original project or an archive with history.
**File › Import › Document…** adds new material even for a returned draft.

Check the book, date and included chapters. The preview shows **Sent**,
**Returned** and **Current** together. It counts plain edits and tracked
changes once. Missing chapters and the rest of a shortened sample stay
untouched. Check the warnings for content such as tables and objects.

- Use the arrows to step through items or click a group to jump to it.
  Press **Space** to select a suggestion or comment, or to clear it.
  Brackets mark the proposed target. Empty brackets show an insertion point.
- For **Check match**, confirm the scene and paragraph. For a comment
  that moved, press **P** or choose **Place comment…** and search for a
  paragraph. To use an exact passage, highlight it in the scene before
  starting the comparison. It appears first in the placement list.
- Check **Conflicts** and **Unmatched** against the reader’s file.
  Decide how to edit these passages yourself. You can keep a comment
  independently of any edit. Already applied and previously imported
  items need no further import.

Choose **Add to Issues** or press **Ctrl+Enter**. **Escape** cancels.
[Issues](story.md#issues) opens at the first new item with **This import**
selected. Choose **Reply…** or **Resolve** on a comment. Choose **Accept**
to apply a suggestion or **Reject** to keep your wording. Undo reopens the
suggestion. Comparing the file again skips previously imported items.

### What is exported
<!-- keywords: exclude, leave out -->

- The parts, chapters and scenes of the manuscript, in the binder's order. Unplaced scenes are never exported.
- [Templates](structure.md#templates) control chapter headings and breaks between scenes. Scene titles stay in the project. A scene with no text is left out, without a break of its own.
- Italics, bold, block quotes, centered blocks, small caps and footnotes come along as you wrote them (see [the Markdown dialect](writing.md)). Footnotes are numbered through the whole book.
- Never exported: synopses and other scene details, comments and suggestions, the Codex and the story's events, facts and threads.

**Scenes** chooses which scenes go in by their status: **All scenes**, **Outline and up**, **Draft and up**, **Revised and up** or **Final only**. A chapter left with no scene is left out, and so is a part left with no chapter. The line under it counts what will be exported: "12 chapters, 48 scenes, 84,210 words". The choice starts at the project's `include` setting (see [Export settings](#export-settings)).

### Draft formatting

For Word, OpenDocument and manuscript PDF, choose **Draft formatting** to use
your chapter headings, scene breaks and draft styles. Check the first
heading and the breaks under Options after setting the status filter.
**Standard manuscript** uses the binder titles, centered `#` breaks and conventional
typography and keeps emphasis and small caps. It leaves out colors,
text backgrounds, underlines and strikethrough.

EPUB, book PDF and Markdown use templates automatically. EPUB readers
may override your choices. PDF uses the bundled
fonts and falls back to Libertinus Serif. Markdown spells out the
formatting on bracketed spans, which other programs may ignore. Markdown
puts a two-line heading on one line and marks a hidden chapter with an HTML comment.
Longhand never copies fonts from your computer.

Choose **Include text backgrounds** to share the background colors set
in **Format › Characters › Text Background…**. Private [highlights](annotations.md#highlights)
always stay out of manuscript exports. This setting has no effect on
the original or on a project archive, which includes the scene files
and style definitions.

### Parts in the book
<!-- keywords: part title, acts, divider page -->

Right-click a folder or document in the binder and choose **Item settings…**
to set **Opening**. You can also change it in the inspector.
In a print edition, **Continue** lets the text flow, **New page** starts
a fresh page and **Recto** starts on the next available right-hand page.
**Reveal after page turn** starts on the next spread, so the reader
has to turn the page to see the reveal. In a single-page edition it
starts on a fresh page. To reveal something halfway through a document,
place the cursor before the reveal and choose **Reveal after page turn**
from the arrow beside **Split** in Draft. The new Section starts at the
reveal. At the end of the document, use the arrow beside **New** to
open a blank Section with that opening.
**Use edition default** restores the edition's choice. An opening applies
to the first heading or text that survives the selection. If several
choices meet there, the closest one wins. EPUB readers control page sides,
so **Recto** and **Reveal after page turn** request a new page.
Reading mode flows continuously.

Clear **Show in contents** to omit an entry from print contents,
bookmarks and EPUB navigation. Its heading and text stay in the book.
Visible children move up in the contents. Check **Show in contents** to restore
the entry.

A part's title comes before its first chapter: on a page of its own, centered, in Word, OpenDocument and PDF; as a page of its own, with its chapters under it in the table of contents, in EPUB; and as a heading above the chapters' in Markdown. **Volume**, **Book** and **Act** also print their titles. To group documents without adding a heading, choose [Collation hint…](structure.md#levels) on the folder and select **Group**.

### The exports folder
<!-- keywords: output folder, where exported files go -->

Exports go in the project's `exports/` folder unless you choose another. The first time you export there, Longhand adds `exports/` to the project's `.gitignore`, so exported files are never committed to the project's history, and they are never put in a project archive. You can delete them whenever you like.

## Formats
<!-- keywords: file types, output format -->

### Standard manuscript: Word and OpenDocument
<!-- keywords: shunn, submission, libreoffice -->

By default **Word (DOCX)** and **OpenDocument (ODT)** are laid out in Standard Manuscript Format, the plain layout agents, editors and publishers expect:

- Letter or A4 paper, with one-inch margins.
- Times New Roman, or Courier New, at 12 points; double-spaced, with paragraphs indented and no space between them.
- A cover page: your name and contact details at the top left, the approximate word count at the top right ("about 84,000 words": to the nearest thousand, or the nearest hundred for short works), and the title and byline in the middle of the page.
- A header on every other page: "Surname / TITLE / page".
- Each chapter starts on a new page, a third of the way down, with its title centered. Scene breaks are a centered `#`, and "END" closes the manuscript.

The options:

- **Paper**: Letter or A4. It starts as the usual paper where you live, from your system's language settings.
- **Font**: Times New Roman or Courier New. Switch to manuscript PDF and the same choice gives you Tinos or Courier Prime.
- **Name** and **Contact**: the name you write under (for contracts), and the lines under it, such as your address, email and phone, one per line. Fill them in once: they are kept in your own `config.toml`, not in the project, and used for every novel. Leave them empty and the cover shows only the byline.

Longhand keeps the paper, the font and your contact details in `config.toml` under `[export]` when you export (see [Configuration](configuration.md#export)).

The byline is the name on the cover: `byline` in the project's settings, or else the project's `author`. The surname in the header is the last word of your name, or of the byline.

### EPUB
<!-- keywords: ebook, kindle, e-reader -->

**EPUB 3** is an e-book for reading devices and apps. Each chapter is a section of the book, listed in its table of contents. Footnotes become notes at the end of their chapter, linked both ways. The book's language comes from the project's spelling dialect.

Under **Cover**, click **Choose…** to pick a JPEG, PNG, WebP or GIF. The same control is in **Project settings › Export**. A picture already in the project stays where it is. Longhand copies an outside picture into `research/`, keeping the original. Check the thumbnail or click **Remove** to leave the book without a cover. Removing the cover keeps the picture on disk. The choice is saved immediately, even if you cancel the export.

### PDF
<!-- keywords: print, printable -->

**PDF** has two layouts:

- **Book** makes a reading copy in Libertinus Serif at 5.5 × 8.5 inches or A5. You can also [design a print edition](#print-editions).
- **Manuscript** uses the standard manuscript layout above, with the same paper and contact options. Choose **Tinos** for a serif face or **Courier Prime** for a monospaced face. Longhand bundles both fonts and embeds them in the PDF.

### Print editions
<!-- keywords: book layout, typography, trim, gutter, pagination, drop cap, widows, orphans, folios, contents, Typst -->

Open **Export…** and choose **Manuscript** at the top, then **PDF › Book**.
Choose the book in a series. Check the scene filter and any limits before
opening **New print edition…** or a saved edition. Name it, for example
*Paperback*. The preview follows your changes.

**Save edition** keeps the layout and extra pages in `longhand.toml` for
this book. **Make a copy** lets you start a large print edition from
the paperback. Give it its own name and save it. **Export…** writes the
current PDF, including unsaved changes. Save the edition first if you
want to keep editing it later. Each edition leaves the prose, other
editions and submission presets alone. Builds without PDF preserve
saved editions.

- **Paper** sets the finished page size and margins in inches. Mirror the
  margins for a bound book. The gutter adds space for the binding.
- **Type** sets the body font, size in points and space between lines
  in em. Longhand reports unavailable families and uses Libertinus Serif
  in their place. Choose right-hand openings, the gap above a title,
  a dropped initial beside the opening paragraph, first-line indents
  and whether to keep the first or last two lines of a paragraph together.
  Chapter titles and scene ornaments follow the book’s templates.
- **Pages** sets the running heads on even and odd pages. Type a short
  heading or use `{title}` or `{byline}` alone. Clear a field to omit
  that head. Choose centered, outside or hidden page numbers (folios).
  Count from the first page, the start of the body including parts, or
  the first chapter. Blank pages still count.
- **Matter** adds pages before and after the manuscript. Use the arrows
  to reorder them. Contents follows the printed headings and numbers,
  using binder titles for hidden headings. Extra text is plain text
  and stays out of word counts and writing goals.
- **Styles** overrides the family and size of named draft styles for
  this edition. **Reset** starts with the print defaults. Formatting
  applied directly to a passage takes precedence. Text backgrounds appear only
  when you include them in Export.

Use **Chapters** to jump to an opening and **Facing** to see a spread.
The preview labels physical pages, blanks, heads and folios. **Print size**
uses 96 logical pixels per inch. Actual size on screen depends on your
display settings. Scroll to inspect a large page. If **Older preview**
appears, wait for rendering or correct the reported problem. Only the
finished preview of the current text and settings can be exported.

### Markdown
<!-- keywords: plain text -->

**Markdown** puts the selection in one plain-text file with the title,
author and language at the top, each chapter as a `#` heading (or under
its part, as `##`) and scene breaks as `* * *` by default.
[Pandoc](https://pandoc.org) can turn it into almost any other format,
for example `pandoc Harbour.md -o Harbour.html`.

Longhand keeps the two sides of a paired spread together in a
`::: spread` block. Where bold and italics meet inside a word, you may see
a character reference such as `&#97;` in the file. It reads as “a”.

Keep the `media/` folder beside the `.md` file when you move or share it.
Longhand copies only the images in your selection and reuses identical
files. If a different file already has the same name, choose another
destination folder. If an image is missing, restore it and export again.

## Export settings
<!-- keywords: page size, legal name, title page -->

The project's own export settings are on the Export page of [Manuscript settings](settings.md#manuscript-settings), and in `longhand.toml` under `[export]`. They travel with the book. All are optional:

```toml
[export]
byline = "M. K. Hale"           # the name on the cover; default: the author
scene_break = "* * *"           # between scenes, except in a standard manuscript (#)
include = "revised"             # the lowest status exported; default: all scenes
cover = "research/cover.jpg"    # the EPUB's cover picture
```

See [longhand.toml](configuration.md#the-projects-export) for the details, and [config.toml](configuration.md#export) for your own settings: your name and contact details, the paper and the font.

## Project archives
<!-- keywords: zip, share project, send project -->

A project archive is the whole project folder in one file, ending in `.longhand.zip`: a backup, or a way to take the novel to another computer or send it to someone who uses Longhand.

**Export project archive…** ({workspace::ExportArchive}) offers **Include history**.

- Unchecked (the default), the archive holds the project's files as they are now. The recovered project starts fresh history. It keeps snapshot names, but the earlier drafts are unavailable.
- Checked, it also holds every version Longhand has committed, so the copy has the whole history.

When there are links, turn on **Include linked research files** to package
the originals as local files in the copy. Check the list before sharing.
With this option off, reconnect each link on the other computer. Local
files are included either way.

Then it asks where to save the archive, like an export, named after the novel (`Harbour.longhand.zip`). The `exports/` folder is never included. If a folder in the project is a git repository of its own (reference material you cloned into `research/`, say), its files are included but its `.git` folder isn't.

An archive includes recorded exports and their text even without history.
It includes ordinary files even if Git ignores them or Longhand
holds them back for size. Check for private files before sharing it.
Keep backups on a different drive. [Snapshots and backups](files.md#snapshots-and-backups)
shows the last successful archive, where you saved it and any skipped files.

### Opening an archive
<!-- keywords: unzip, restore backup -->

**Open project archive…** ({longhand::OpenArchive}), on the welcome screen and in the [command palette](keyboard.md#the-command-palette), asks for a `.longhand.zip` file. So does starting Longhand with one, `longhand Harbour.longhand.zip`, or double-clicking one once [Longhand is set up for it](#opening-archives-with-a-double-click). On systems whose file dialog can choose files and folders at once, **Open project…** opens archives too.

Longhand asks where to unpack it. It suggests `Harbour.longhand` beside the archive, or `Harbour (2).longhand` if that name is taken. Longhand leaves existing files alone and opens the unpacked project. If the archive had no history, the project starts one with the first commit "Unpacked from Harbour.longhand.zip".

The unpacked project is the same book as the one exported: it keeps its id, so Longhand remembers your place in it (the open scene, the cursor) as it does in the original.

### Opening archives with a double-click
<!-- keywords: file association, double click, desktop icon, folder icon, KDE, Dolphin, GNOME, Finder, Explorer -->

To install the desktop icons, run this once in a terminal after putting Longhand where you want to keep it.

```
longhand install-desktop
```

**On Linux**, launch Longhand from the applications menu or double-click a
project archive (`.longhand.zip`) or a project's `longhand.toml`. Run the
command again if you move the program. It lists the launcher, file associations
and icons it writes under `~/.local/share` (or `$XDG_DATA_HOME`). Remove those
files to undo the installation.

Open or create a project in Longhand to give its folder a quill icon. You
can still browse the folder as usual. Refresh the file manager if needed.

- **KDE Dolphin** reads a hidden `.directory` file. Longhand leaves an existing
  one alone, including any view settings or icon you chose.
- **GNOME Files** and compatible file managers can show the icon when GIO
  supports custom icon metadata. Your own icon takes precedence.
- **Windows** builds include the application icon. The command enables
  Explorer folder icons. Longhand adds hidden `desktop.ini` and
  `.longhand-folder.ico` files and sets the folder's read-only attribute
  for Explorer. You can still edit the files inside.
- **macOS** copies Longhand to `~/Applications/Longhand.app`. Launch that
  copy for the Dock icon. Run the command again after rebuilding the app.
  Finder stores the folder icon in a hidden file.

Longhand leaves its folder icons out of automatic history and project
archives. On another computer, run the command there and open the project.

## Importing
<!-- keywords: bring in, migrate -->

Longhand imports a Scrivener project as a new project, and a manuscript into a new or open project. It first shows what it will make, and writes nothing until you choose **Import**. The import is one entry in the project's history ("Imported 42 scenes from Harbour.scriv").

### Importing a Scrivener project
<!-- keywords: scrivx, migrate, switch apps -->

On the welcome screen, choose **Import… › Scrivener project (.scriv)**. The [command palette](keyboard.md#the-command-palette) also offers **Import Scrivener project…** ({longhand::ImportScrivener}). Choose the `.scriv` folder (Scrivener 3 or 2); it is never changed.

A preview shows the new project's title (the `.scriv` folder's name), its parts and chapters, the counts of scenes, words, notes and research files, and warnings about what couldn't come along as it was. **Import…** then asks where to create the project. It suggests a folder beside the `.scriv`, named after it; a folder that already has files in it is refused. Longhand creates the project there and opens it.

How Scrivener's binder becomes chapters and scenes:

- The Draft folder is the manuscript. Each folder in it, or text with texts under it, is a chapter; its texts are scenes, and deeper levels join the chapter in order. A text on its own is a chapter of one scene.
- A folder holding only folders is a part, and the folders in it are its chapters. If parts are in folders of their own (books, say), only the parts are kept, with a warning.
- Each document's synopsis, status, label and notes stay with its scene. A document left out of Scrivener's compile is marked so in the scene's details.
- The Research folder's texts become notes, and its pictures and PDFs are copied to `research/`. The Trash is skipped.
- Text with no scene to go with becomes a note too: the synopsis and notes of a folder, a picture or a PDF, and anything written in the Draft and Research folders themselves.
- Italics and bold come along. Footnotes, comments and inline annotations are dropped for now, with a warning.

### Importing a manuscript
<!-- keywords: word document, text file, split chapters -->

Rich Text import keeps paragraphs, bold and italics. Check the preview for missing content such as pictures and footnotes.

In a narrow pane, choose **Preview** to check the result, then **Edit rules**
to make changes. You can import or cancel from either view.

Choose a Word (`.docx`), OpenDocument (`.odt`), Rich Text (`.rtf`), Markdown (`.md`) or text (`.txt`) file with **File › Import › Document…** ({workspace::ImportManuscript}). Where you start matters.

- On the **welcome screen**, choose **Import…** and the file format. This starts a new novel with just the chapters in the preview. Its title comes from the file name. **Create project…** asks for a new or empty folder and suggests one beside the original file. Cancel the folder picker to return to the preview.
- **Inside a project**, select a binder row or focus the pane with the destination. Longhand asks where to import if the current item can't receive a document. To start a separate project, use **File › Close Project** first.

You can also drop files onto the binder. In the manuscript, drop on a
folder to add at its end, on a document to add after it, or between rows
at the insertion line. The preview shows the destination and whether it
is excluded from the draft. Existing prose stays intact.

The manuscript root and folders with a Part hint start with **Split into
chapters**. Elsewhere, **One document per file** keeps headings and breaks
together. Edit **Title** or choose **Split into scenes**. For several
files, use **Move up**, **Move down** and **Remove** to adjust the order
and remove unreadable files. Check the list before **Import**. Longhand
saves the import in one history entry.

In Notes or Research, choose how to [add each file](files.md#adding-research).

In the manuscript preview, choose how to split the files on the left. The **result** on the right shows totals, warnings and the word count and opening words of each document. The preview updates as you change the rules.

Check the warnings before importing a Word or Writer draft. Longhand flags
comments, tracked changes, pictures and other embedded objects, hidden text
and tables it finds in the manuscript. Insertions become ordinary text.
Deleted text and comments stay in the original file. Table cells become
paragraphs. If you need to review changes first, cancel and open the
original in Word or Writer. Longhand leaves that file untouched.

**Chapters start at** one of:

- **A level-1 heading** or **a level-2 heading**: Heading 1 or Heading 2 in Word or Writer, `#` or `##` in Markdown.
- **A line matching a pattern**, such as `Chapter #`, where `#` stands for a number written in digits, Roman numerals or words: "Chapter 12", "Chapter XII" and "Chapter Twelve" all match. A title after it comes along: "Chapter 12: The Return".

**Scenes start at** any of:

- **A scene-break line**: `***`, `* * *`, `#`, or a short centered line of symbols.
- **A heading one level down** (a level-2 heading in chapters that start at level 1), whose text becomes the scene's title.
- **A page break**.

A scene without a heading is called after its chapter ("Arrival – 2"). The lines that start chapters and scenes aren't kept in the prose.

**Parts** come from the headings above the chapters': with chapters at level-2 headings, each level-1 heading starts a part. Text between a part's heading and its first chapter becomes a chapter named after the part. A single level-1 heading above all the chapters is taken for the book's title and left out, with a warning, unless it is numbered ("Part One"). A novel whose only level is the chapter has nowhere to put parts, so they are left out, with a warning.

DOCX and ODT bring across supported character and paragraph formatting, including fonts, sizes, colors and indents. Check the import preview for warnings about unsupported styles. Both formats bring across paragraphs, headings, italics, bold, quotes, centered paragraphs, line breaks and footnotes. Endnotes become footnotes. Page layout, images, comments and revision history stay in the original document. Keep that file if you need them. Longhand skips its own generated cover and closing “END” when their paragraph styles are intact. Check the preview for text before the first chapter, which becomes a chapter of its own with a warning.

Press `Enter` in the preview or {import_view::Import} from any field to confirm the split. **Cancel** ({import_view::Cancel}) closes the view without importing. `Tab` moves between the fields and buttons. Use {import_view::FocusRules} to focus the first title or, when splitting into chapters, the pattern. Press `Escape` to leave that field. `Up`, `Down`, `Page Up` and `Page Down` scroll the preview, or the rules when they fill the pane (`j`, `k`, `Ctrl+D` and `Ctrl+U` in Helix and Vim).

## Images, spreads and print guides

How manuscript images export depends on the format:

- **Standard Manuscript Format (DOCX, ODT, Manuscript PDF):** Defaults to centered bracketed placeholders such as `[Two-page spread: Harbour map]`. Turn on **Embed images** in Export to include the image files instead.
- **Draft DOCX/ODT, draft manuscript PDF, EPUB 3, Book PDF and Reading mode:** Embed images by default. EPUB 3 keeps panoramic spreads unsplit on their own page so readers can zoom cleanly.
- **Markdown:** Copies referenced `media/` files into a sibling `media/` folder beside the exported `.md` file.

In a print edition (**Book PDF** › **New print edition…** or open a saved edition):

- **Paper › Bleed:** Extra ink area on the outer, top and bottom edges (`0.125 in` for full-bleed print; `0` for standard trim).
- **Paper › Spread spine:** Controls how panoramic spreads cross the binding — **Continuous** (exact 50/50 split), **Gutter-safe** (keeps art inside the margins on both pages), or **Binding overlap** (repeats a narrow center strip to offset glue creep).
- **Matter:** Add **+ Plate** and **+ Two-page spread** items to **Front matter** or **Back matter**. Use **Choose file…** to pick an existing image or copy one into `media/`.
- **Facing preview:** Joins verso and recto pages flush at the spine. Toggle **Print guides** to overlay dashed trim lines (when **Bleed** is above `0`) and a spine-safe band.
- **Preflight notes:** Expand the collapsible notes strip above the preview to check low print DPI warnings (under 300 DPI for raster images), missing `media/` files, paired-spread text overflow, blank rectos before spreads, or spreads rendered as single pages while facing pages are off.
