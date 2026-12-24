# Reader mode (milestone 42)

> **Planned evolution:** [Review mode and context menu cleanup](review-mode.md)
> renames Reader mode to **Review mode**, integrates it with the workspace
> sidebars and menu bar, adds visible scene delimiters, a marks toggle and
> editorial context-menu actions, drops status filtering, bookmarks, Refresh,
> toolbar hiding and external EPUB export, and replaces the appearance controls.

Read *Harbour* from the arrival of the ship to the opening of the letter.
When a line gives away too much, mark it, carry on reading and return to
the exact words in the editor later.

## Read the book

Offer **Reader mode** in [Continuous draft](../ui/views/manuscript.md#reading), View
and the command palette. Keep Continuous draft available for editing transitions. In
Reader mode the page fills the window. Hide the binder, toolbar, inspector,
internal scene labels, empty scenes and editorial marks. Reveal the
controls with the keyboard or pointer. Escape returns to the previous
workspace with its panes and layout intact.

- Start with the active book in a [series](multiple-manuscripts.md).
  Ask which book if there is no clear choice. Opening from a chapter
  starts there and lets the writer continue to the next chapter.
- Show the book and the included statuses in the controls. Start with
  all placed, written scenes. Offer the export status choices. If the
  current passage is excluded, say why and offer to include it.
- Offer page turns and continuous scrolling, contents, chapter jumps,
  footnotes with a way back and a list of bookmarks and highlights.
  Support all three keymaps. Keep font, size, margins and background
  independent of editor layouts, draft styles and export settings.
- Resume per book on this device. Keep the same passage visible after
  resizing, changing type or switching between pages and scrolling.

## Keep a route back to the draft

Use the [compiled book](../import-export/export.md#the-book) that feeds
EPUB, including resolved headings, scene breaks, emphasis and notes.
Extend the [submission](submissions.md) paragraph map to locate selected
words through formatting and footnote references. Keep the source scene
ID, quote and surrounding text. A page number changes when the type does.

Save both panes before compiling and explain any conflict. If the
underlying text changes while reading, offer to refresh at the same
passage. Before attaching anything, recheck the selection against the
current draft. Ask the writer to place an ambiguous or missing quote.
Generated headings link to the section and have no editable prose range.

**Bookmark**, **Highlight**, **Comment** and **Edit passage** work from
the page. Store bookmarks and reader highlights as writer-owned
[annotations](../file-formats/annotations.md), separate from draft
formatting. They travel in the project and stay out of manuscript
exports, even when draft highlights are included. Comments use the
existing threads. If a selection crosses scenes, show the boundary and
offer separate anchors before saving. **Back** after editing resumes reading.

**Open EPUB externally** writes the same selection through the EPUB
exporter and opens the result with the system reader. Explain that
external marks stay there. Reading arbitrary EPUBs is outside this plan.

## Check

Compare Reader with an EPUB of the same book and statuses, including a
hidden chapter heading, blank scene break, omitted scene and footnote.
Select repeated words across italics, bookmark them, change the type,
reopen and jump back. Edit the source in the other pane and check the
old selection cannot silently attach elsewhere. Check the second book
keeps its own place and exporting leaves all reader marks private.
