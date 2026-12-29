# Adding documents to the project

**Proposal.** Use the binder destination to choose the default action.
For example, drop `Interview.docx` into a chapter to add prose, into Notes
to edit the interview as a page, or into Research to keep the Word file.

Longhand already [imports all five formats](../import-export/import.md).
Today the manuscript command appends chapters. Notes and Research handle
external drops, but a drop over the manuscript can reach the window's
general **Add research…** handler. Give manuscript rows and insertion
points their own handling, including when a file fails to load.

| Source | Manuscript | Notes | Research |
|---|---|---|---|
| Markdown (`.md`) | Import as prose | Editable Markdown page | Editable Markdown page |
| Plain text (`.txt`) | Import as prose | Editable plain text page | Editable plain text page |
| Rich Text (`.rtf`), Word (`.docx`), OpenDocument (`.odt`) | Import as prose | Offer conversion to an editable Markdown page by default | Keep the original format by default |

Import and conversion leave the source untouched. Longhand edits native
manuscript documents and pages. It never writes edits back to RTF, DOCX
or ODT. A round trip could discard comments, tracked changes, layout,
images or other material the readers cannot represent.

## 1. Simplify File and import at the chosen position

Keep the manuscript binder's **+** and creation menus limited to **New
Document…** and **New Folder…**. Bring in external documents by dropping
them or choosing **File › Import › Document…**. Leave import out of the
manuscript binder's context menus.

### File menu

Use **New Document…** and **New Folder…** across Manuscript, Notes and
Research. In Notes and Research they create a Markdown page or folder
respectively. Keep **New Manuscript…** separate.

Use the focus immediately before the menu opened. In the binder use the
selected row, in a pane use its active item. A section or folder targets
itself. A file in Notes or Research targets its parent. For manuscript
imports use the placement table below. Show the destination before writing.
If the focus gives no suitable destination, offer a choice of valid
destinations. Never silently switch sections.

| File › Import | Scope and action |
|---|---|
| **Document…** | Rename **Manuscript…** and the palette command **Import manuscript…**. Accept the five formats above in all three sections. Use the same defaults and preview as a drop. |
| **Files…** | Bring other files such as PDFs, images and recordings into Notes or Research using the existing file chooser and storage options. |
| **Web Bookmark…** | Save a web address and notes in Notes or Research using the existing bookmark editor. |
| **Scrivener Project…** | Keep the separate importer that creates a new project. |
| **Theme…** | Keep the existing theme importer. |

On the welcome screen **Document…** still starts a new project from the
import preview. Keep **Scrivener Project…** available there too.

Remove these entries from the global menu bar. Preserve existing key
bindings and keep the former names searchable in the command palette.

| Remove | Where the action belongs |
|---|---|
| **New Note…**, **New Page…**, **New Research Page…** | **New Document…** in Notes or Research |
| **New Notes or Research Folder…** | **New Folder…** in Notes or Research |
| **Add Research…**, **Add Files…** | **Import › Files…** |
| **Add Web Page…** | **Import › Web Bookmark…** |
| **Browse Folder Images…** | Keep the folder context action and its shortcut. |
| **Import › Compare Returned Draft…** | Offer **Compare Returned Draft…** beside a recorded Word export in **Snapshots and Backups…** and keep the palette command. |

[Returned draft comparison](returned-drafts.md) needs the recorded export
the reader received. It compares the sent text, the returned DOCX and the
current draft. The writer can send selected comments and edits to Issues
for review without changing the prose. **Import › Document…** always
adds new material, even when the source happens to be a returned draft.

Keep **Compare Returned Draft…** visible but disabled in **Snapshots and
Backups…** and the command palette until the project has a recorded DOCX
export with available history. Before the first recorded Word export,
show “When exporting a DOCX, choose **Keep a record of this export**.”
If a recorded export has lost its history, show **History unavailable**
for that export. Other export formats and ordinary snapshots do not qualify.

### Manuscript placement

Before release, highlight the destination or draw an insertion line.
Show the action, for example **Add document to Chapter 7**, **Insert 3
documents here**, **Add to Notes** or **Add to Research**. Drags within
the binder keep their existing behaviour.

Follow the [manuscript tree](../sections/manuscript-levels.md). A folder
can contain both folders and documents. Hints only suggest defaults.

| Drop target | Where the new items go | Initial choice |
|---|---|---|
| Manuscript root | At the end of the manuscript | Existing chapter and scene split preview |
| Folder with a Part hint | At the end of that folder | Split into chapters |
| Chapter or any other folder | At the end of that folder | One document per file |
| Gap between rows | At the position and depth shown by the insertion line | One document per file |
| Document row | Immediately after it, under the same parent | One document per file |

Dropping on a document never replaces its text, appends to it or turns
it into a folder. Show the destination in the preview, including inherited
exclusion from the draft. If the destination disappears before confirmation,
ask for a new position.

For a single document, show the file name, word count, editable title
initially taken from the file name without its extension, and any import
warnings. Keep the text together by default at a document position, even
when it contains headings or scene breaks. Offer **Split into scenes** and
the full chapter split preview when needed. Changing the split preserves
the destination and warnings.

For several files show one ordered list. Let the writer reorder files by
keyboard or pointer and inspect the resulting tree before **Import**.
Identify unreadable or unsupported files by name so the writer can remove
them or cancel. Never redirect rejected files to Research. Write only the
confirmed plan, in one history entry. The resulting documents use the
ordinary manuscript editor, revision tools, counts and export rules.

## 2. Create editable pages in Notes and Research

Extend [Add files](notes-and-research/files.md) in both sections. Dropping
on a page or file targets its parent folder. Dropping on a folder targets
that folder. Show the chosen action for each format in a mixed selection.

- **Markdown and plain text** already work as [pages](../sections/notes.md).
  Copy preserves the extension and keeps plain text punctuation literal.
  Honour the existing Copy or Link preference. Linked text remains a
  reference. Explain that editing in Longhand requires a project copy.
- **RTF, DOCX and ODT** offer **Convert to editable page** alongside
  **Copy** and **Link**. Select conversion in Notes and the usual Copy or
  Link choice in Research. Keep the existing separately confirmed **Move**
  action for unchanged files only.

Conversion creates one Markdown page per file in the chosen folder.
Suggest the source name with a `.md` extension and number collisions.
Keep headings within the page. Preserve paragraphs, emphasis, lists and
other structure where the reader and Markdown support them. Preview the
result and warn about omitted content or simplified formatting before
writing. Reuse the manuscript readers without applying book splitting or
removing a heading as a presumed book title.

Select **Attach original file** by default for conversion from disk.
Keep an unchanged project copy as a binder file and attach it to the page
using the existing [attachment records](notes-and-research/storage.md#persistent-identity-and-attachments).
Show where the copy will live and apply the usual reference backup rules.
Clearing the option creates only the page. Edits to the page and changes
to the original are independent.

## 3. Preview and reuse existing files

Selecting an RTF, DOCX or ODT reference opens a read-only preview using
the same readers. Explain that formatting can differ from the original.
Keep file details and actions available if the preview fails.

- **Open file** opens the copy or linked original in the system application.
- **Create editable page…** offers the same conversion and can attach the
  existing reference without duplicating it.
- **Import into manuscript…** lets the writer choose a destination and
  review the import. The reference stays in place.

## Checks

- Verify the manuscript creation controls have exactly two choices. Check
  the File menu for duplicates and test both new-item commands and import
  with focus in each section, including when a different pane is visible.
- Check that comparison stays disabled in a new project and after recording
  a PDF. Record a DOCX and verify that comparison becomes available.
- Compare a returned DOCX from its recorded export and verify that importing
  the same file through **Document…** offers to add new material instead.
- Drop each format at the root, inside nested folders, between documents
  and on an existing document. Verify placement, order and unchanged prose.
- Repeat through the keyboard commands. Cancel after changing split rules
  and verify the project and source files are unchanged.
- Try a mixed batch with a damaged file, duplicate names and a Word file
  with comments. Check warnings and confirm the order matches the preview.
- Compare Copy, Link and conversion in both sections. Verify that attached
  originals retain their bytes after page edits and reopen with the page.
