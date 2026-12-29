# Phase 2 · Bookmarks and saved excerpts

Keep a quotation beside the draft and return to the source while writing.
Choose **Add web page…** in the Notes or Research binder menu or command
palette. Use the selected folder or the current page’s parent. Require
a title (the normal page name) and a [validated address](page-links.md).
Tab through optional author, publication, access date and a multiline
excerpt. Save locally. Leave folder paste, title fetching and archiving
out of this increment.

Show a globe beside the page title. Keep labelled source fields, saved excerpt and editable
**Notes** together on a rounded card centred in the pane. Fit its height
to the source and wrapped notes as the writer edits. Scroll within the
card once it reaches the pane edges. Make **Open in browser** the primary
action beside the title. Offer **Copy address**
and **Edit source…**. Rename through the binder. Keep observations editable
and undoable independently of the source. Never fetch on load.

Store one UTF-8 line in a Markdown page, followed by the observations.

```md
<!-- longhand-bookmark {"address":"https://example.org","excerpt":"First line\nSecond line"} -->
```

Use JSON strings for address and optional author, publication, accessed and
excerpt. Escape angle brackets. Preserve the original line across prose
saves. Parse once on load. Keep malformed or unknown fields visible as raw
text and omit the marked body from project search and replacement until
repaired. Valid pages expose only title and observations to project search.
Keep ordinary file identity, moves, attachments, history and archives.
Reject templates and page combinations that would discard source identity.

Merge observations separately from the complete source line. Conflicting
source edits require a choice. Restore bookmarks in place only over a valid
bookmark with compatible page identity. Offer inspection of the older copy
when the current source line needs repair.

Before each source update save observations, checkpoint and verify the file
in History, then check disk freshness and write. Keep the form on failure.
Test consecutive edits without idle saves, retrieval of both predecessors,
failure without History, damaged headers, and replacement on open and closed
pages. Cover both roots and the [address limits](README.md#2-web-references).
