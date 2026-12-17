# Submissions (milestone 36, done)

Prepare “the first three chapters, up to 10,000 words” for an agent
and a different copy for a beta reader. Both start in the existing
[Export dialog](../import-export/export.md). Exporting the whole
manuscript remains the default.

## Choose and preview

1. Select the [book](multiple-manuscripts.md) and a preset. **Submission**
   starts in Standard Manuscript Format. **Beta reader** starts with
   book styling and no contact block. Remember format, styling and
   inclusion choices separately. Store personal details in the writer’s
   settings. Keep the destination and last choices local.
2. Choose chapters in reading order and optionally set a word cap. Apply
   the existing status filter before counting. Stop at the last complete
   paragraph that fits, keeping its formatting and footnotes. Show the
   exact last lines and what counted. Flag a partial chapter. A limit
   too small for the first paragraph needs changing before export.
   Keep totals, counting convention, filters and exclusions together
   above the preview. Options and preview have independent scrollbars.
   On narrower screens, formats share a row above Options.
3. Show the chapters and scenes included, counts, title, byline, contact
   block and cover. Call out exclusions, including comments, suggestions,
   cuts and revision marks. Preview the opening and ending. Use actual
   pages for PDF and label approximations for formats whose pagination
   depends on the reader. Show [template](chapter-and-scene-templates.md)
   choices that the format overrides.
4. Save and check both panes again. If the selection, source text or
   settings changed since preview, refresh it and ask again. Write the
   previewed content atomically. This operation produces a file locally.

## Remember what went out

Offer **Keep a record of this export**. Pin the source revision as a
[snapshot](snapshots-and-backups.md). Record the book, ordered scene IDs,
included ranges, export settings, output fingerprint and the mapping
from the exported paragraphs to the original text. Retain enough of the
rendered text to [compare a return](returned-drafts.md) even if templates
or exporters change. Exclude private contact details from project history
and internal IDs from the reader’s file.

Show the record only after a successful write. If recording then fails,
tell the writer the file exists and offer to retry recording. Distinguish
an exported file from a copy the writer confirms they sent.

**Check** both presets on a sequel with a filtered first scene, a cap
inside an italicized paragraph and a footnote at the boundary. Compare
the preview, file and saved record. Test changing the other pane while
the preview is open, cancelling and retrying a failed write.

## Implementation decisions

- **Manuscript** opens with no limits. Save **Submission** and **Beta
  reader** independently in the project's device-local UI state. The
  preset includes the chapter numbers and limit. The choice to keep a
  record and the optional snapshot name are fresh for every export.
  Contact text stays in the writer's configuration.
- Numbers refer to binder order within the book, including chapters that
  have no written scenes. A list of numbers and inclusive ranges selects a
  set. Resolve the opening POV, division titles, breaks and notes after
  filtering. Word counts in the dialog and on the cover use visible
  scene text including scene-internal headings, excluding footnotes,
  formatting, generated headings and markers. The project progress count
  can differ. A raw block is indivisible. A quote or centered group can
  end between paragraphs. Resolve referenced notes after cutting.
- Preview and output use the same sample. Render PDF pages as SVG on
  demand from the Typst document that produced the saved bytes. Recheck
  both panes, the saved source, the selected settings and the cover
  after the chooser. A change returns to Export for another confirmation.
- Each `submissions/<uuid>.json` is a self-contained snapshot entry.
  It holds the source revision, public settings, selected chapters and
  scenes in order, headings, markers, rendered text, footnote references
  and note paragraphs. Ranges are half-open UTF-8 byte offsets in the
  original scene prose at that revision. BLAKE3 identifies the output
  and any cover. The writer's confirmation adds `sent_at`. The destination
  and contact block stay out of the entry.
- List these alongside `snapshots.jsonl` in History. Independent copies
  omit both catalogues. Archives retain the records and their text even
  when the source revision is unavailable. A failed post-write commit
  can be retried against the original revision without touching the file.
