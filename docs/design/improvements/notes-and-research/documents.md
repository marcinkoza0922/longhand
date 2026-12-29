# Phase 4 · PDF reader

Read an interview beside the draft, find a phrase and return tomorrow
to the same page. Open a PDF in either root using the existing file pane.
Keep plain pages, images, original files, archive rules, exports and project
search unchanged.

## Implementation and acceptance

1. Follow the [rendering investigation](../../../spikes/pdf-reader.md).
   Embed the target PDFium library and notices in Longhand. Resolve local and
   linked sources through file handling. Snapshot up to 256 MiB privately
   on a worker. Bound each request to 15 seconds and cap output. Apply
   eight CPU seconds on Unix and 512 MiB address space on Linux. Cancel on replacement or
   close. Keep file actions on failure, including Locate for missing links.
2. Fit one page, at most 2048 pixels along its long edge. Reuse image
   zoom, pan and fit. In a wrapping row offer previous, next, direct jump
   and document actions. Support Page Up/Down, Home/End, G, arrows,
   minus, equals and zero while focused. Number physical pages from one.
   Save the last successful page in device view state by item ID or path
   with a digest. Ignore invalid positions and changed editions.
3. Offer outline (O), find (/) and selectable page text (T) on demand.
   Use a picker for internal outline destinations and matching pages.
   Match literal text ignoring case and repeated whitespace. Expose
   extraction limits and missing text. Never launch PDF actions.
4. Check real rendering, page boundaries, keyboard and pointer use,
   version changes, malformed sources, text and outline handling.
   Update Files with controls, limits and recovery.

## Design review

The existing camera handles large scans but its image tools would attach
marks to the wrong page. Share only display controls. Keep search temporary
and separate from project indexing. An unavailable text layer or failed
page must leave navigation usable. A slow result must never take focus
from a writer who has returned to the draft. Use physical positions even
when printed labels differ. Linked excerpts and full-project indexing remain separate work.

## Page annotations and OCR

Share the image controls and the item record’s `image.details` array.
A PDF detail adds a one-based physical `page` to the file digest and
normalized coordinates. Image details omit it. Match both digest and
page before painting or hit testing. Keep old observations available
for review without guessing a destination in a new edition. A named
view saves a page and camera. A highlight fills the region between two
corners and can have an empty observation. This works on diagrams and
scans without a text layer. Keep source bytes unchanged.

Run optional Tesseract with English data on a fresh raster from the
open snapshot. Use a private temporary directory, one thread, 30 seconds
and at most 1 MiB of returned text per page. Cancel on navigation,
replacement or close. Keep up to 8 MiB per open reader for Page text
and Find. Search native and recognized text separately and return each
physical page once. Keep recognized text out of project history.
