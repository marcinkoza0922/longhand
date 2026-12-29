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
when printed labels differ. Bookmarks, regions, highlights and linked
excerpts need separate storage and edition decisions before implementation.
OCR and full-project indexing remain separate investigations.
