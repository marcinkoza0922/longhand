# Notes and Research roadmap

**Planning only. Every feature needs a reviewed implementation spec before
work starts on it.** This roadmap sets direction and order. A phase can
contain several independently specified releases. The PDF viewer alone
deserves a full feature design. Finishing one phase never authorizes
starting the next from this outline.

Implementation specs cover Phase 1, the first two increments of Phase 2, Phase 3, the reader in Phase 4, recordings in Phase 5 and offline bookmarks in Phase 6, plus related items in Phase 7.

- [Related items](related.md) covers scene and Codex connections to items and saved details.

- [YouTube moments](youtube.md) covers collecting times and opening them in the browser.
- [Wikipedia revisions](wikipedia.md) covers keeping a permanent link with a passage.

- [Audio and video](playback.md) covers local playback, timed observations and imported transcripts.
- [Playback runtime](playback-runtime.md) covers source validation, resume, isolation and Linux packaging.

- [Document readers](documents.md) covers reading PDFs and EPUBs, navigation, search and resume in the file pane.

- [Visual references](images.md) covers the image viewer, observations, saved views, crops and folder thumbnails.

- [Page links](page-links.md) covers opening, copying and editing web addresses.
- [Bookmarks](bookmarks.md) covers local quotations, observations and source history.

- [Phase 1 implementation](phase-1.md) covers the writer's workflow, application changes, delivery order and acceptance checks.
- [Phase 1 storage and recovery](storage.md) specifies file discovery, identity, attachments, moves and compatibility.
- [Phase 1 file handling](files.md) covers Copy, Link, Move, binder indicators, Git coverage and portable archives.

Start each subsequent spec with a writer's task, what stays unchanged and
where controls appear. Resolve file formats, compatibility, failure and
recovery, keyboard use, performance, manual changes and tests before
implementation. Run a technical investigation first where feasibility
could change the experience.

## One set of capabilities

A voice memo might belong beside an outline in Notes. A recorded interview
might belong beside reference photos in Research. Either can go in either
section. Keep the two binder roots and let the writer decide where an item
belongs. Moving it should preserve the work attached to it.

Protect the experience of writing a single plain note. Put controls in the
active viewer, occasional actions under **More**, and secondary information
in the existing inspector when useful. Keep empty groups hidden and their
first actions available by keyboard. Avoid a new permanent panel, toolbar,
status indicator or required metadata form. Check every phase against a
project that uses none of its features.

## Reach and dependencies

“Local” describes where the writer encounters a feature. A local viewer
can still take substantial engineering. The integration column identifies
work that needs review outside that viewer.

| Phase | Visible change | Integration to specify |
|---|---|---|
| 1. Shared pages and files | Both binder sections, local and linked files, page attachments | Import, relocation, refresh, panes, search, history, archives, backups, Codex moves |
| 2. Web references | Text and bookmark pages | OS browser, clipboard, optional network policy |
| 3. Visual references | Image and folder views | Reusable annotation storage and navigation |
| 4. Documents | PDF and EPUB readers | Rendering dependencies, indexing and resource limits |
| 5. Audio and video | Player in one pane | Background work, keymaps, linked playback and missing sources |
| 6. Online sources | Specialized bookmark pages | Network preferences, caches and attribution |
| 7. Related items | Scene and Codex inspector, navigation | Persistent relationships, both panes, deletion and restore |
| 8. Further integration | Potential changes across writing and review | Prose anchors, Issues, MCP and permissions |

The order below is a suggested sequence. After Phase 1, web references and
image viewing can proceed independently. Agree on how to identify and open
an annotation before building several incompatible viewers. Online sources
depend on bookmarks. YouTube links can work before native playback.

## 1. Shared pages and files

Build on [Notes](../../sections/notes.md) and
[Research and history](../research-and-history.md). Give both roots nested
folders, editable pages, imported files, current image previews and a
useful fallback for everything else. Let a page collect files without
duplicating them. Preserve identity across moves. A recording can already
be copied, moved into the project or linked in place. Distinguish links
in the binder. Track editable pages and file records in Git. Package
local files and optionally linked originals in a portable project archive.
Playback comes later.

## 2. Web references

Recognize ordinary HTTP and HTTPS addresses and Markdown links in pages.
Offer keyboard and pointer actions to open in the default browser, copy
and edit. Keep normal text selection and editing predictable.

Add a URL as a standalone bookmark with a writer-chosen title and space
for observations. Consider paste on a folder alongside **Add web page…**.
Keep author, publication and access date optional. Let writers distinguish
a saved excerpt from their own text and return to its source even after
editing the page. Save excerpts locally. Decide separately about fetching
titles with permission. No embedded browser or automatic web archive.

Apply these rules in both Notes and Research.

- Bound the work of resolving repeated Markdown references. Share each
  definition across uses. If a reference cannot be resolved within the
  limit, leave it as text. Never offer to open a URL inside its label as
  a bare address. Test the last occurrence beyond the parser's expansion
  limit with a label that looks like a different URL.
- Exclude damaged bookmark metadata blocks from replacement and replacement
  counts until repaired. Keep the raw text editable by hand. Check that
  **Replace all** preserves quotations and source details on open and
  closed pages.
- Before saving each change to source details, checkpoint the previous
  version in History. If the checkpoint fails, keep the original intact
  and let the writer retry. Test consecutive edits before the first idle
  save and recovery of each previous version.
- Limit both the supplied address and the serialized browser URL to 8,192
  UTF-8 bytes each. Keep the supplied spelling for editing and copying.
  Apply the same validation when recognizing, saving, reopening and opening
  links. Test the exact limit and a shorter Unicode address that exceeds
  it after percent encoding.

## 3. Visual references

First let a writer inspect a street name on a large map. Design full-detail
zoom, pan, fit, rotation, fullscreen and remembered position. Address the
current preview size limit, orientation, decoding cost and cancellation.

Then specify pins, rectangles and arrows with searchable observations.
Selecting a marker reveals the text and selecting a list entry brings
the detail into view. Hide marks without altering the original. Decide
how to handle a replaced or cropped source. Give observations stable
targets for later navigation.

Consider named views of a detail, saving a separate crop with its origin,
and a folder thumbnail view as separate increments. Use existing panes for
comparison. Leave freehand drawing and a canvas out of the initial design.

## 4. Documents

Give PDF reading its own spec and rendering investigation. Cover page
navigation, fit and zoom, outline, resume, text selection, search, large
scans, inaccessible or damaged files, packaging and keyboard navigation.
A useful first release lets the writer read beside the draft and find a
page again.

The reader supports named views, page annotations, region highlights
and local OCR. See [Documents](documents.md) for edition matching and
text limits. Page-linked excerpts and project search remain separate work.

## 5. Audio and video

The [Linux investigation](../../../spikes/media-playback.md) informs the
[playback implementation](playback.md). Review supported formats,
fallbacks, packaging, seeking, subtitles, resource use and releasing the
player on close. Keep play, seek, skip, volume, speed and resume local
to the item. Let playback continue while writing in the other pane.

Capture the playhead immediately when adding an observation. Jump back to
a timestamp or replay and loop a marked range. Bindable commands work
from the draft and prefer the active player. Import plain text cues
from SRT or WebVTT files.

Use [Phase 1 file handling](files.md) for local and linked recordings.
Keep observations available if the recording disappears and reconnect
them by item ID when the writer locates it.

## 6. Online sources

The first release covers [YouTube moments](youtube.md) and [Wikipedia revisions](wikipedia.md) in both roots. Both use local bookmark data and explicit browser actions. Native previews, downloads and pairing remain open.

Design the two providers separately. Keep the saved URL usable when a
provider changes, the network is off or a lookup fails. Specify consent,
what leaves the device, cache expiry and what survives offline.

- **YouTube** — recognize shared and timestamped links, collect moments
  for one video with confirmation, and open a selected time in the browser.
  Allow manual time entry. Explore imported transcripts and pairing with
  a local copy. Assume no access to the browser's playback position.
- **Wikipedia** — preserve section links and the consulted revision.
  Explore a native summary, contents and selected sections with an action
  to open the article externally. Specify attribution, licenses and
  provenance for saved passages, images and explicit offline copies.

## 7. Related items

The [Phase 7 implementation](related.md) covers whole pages and files, saved image and PDF details, and recording observations.

This is the main expansion into manuscript and Codex work. Specify two
levels together. A scene or entry can refer to a whole item or to one
detail such as a map region, PDF highlight or interview timestamp.
Consider chapter and book scope separately.

A writer viewing an observation beside a scene should be able to relate
the two in one action. Also offer a picker from either end. Show existing
connections in a collapsible **Related** group with reverse navigation.
Open the exact detail in the other pane while preserving the draft caret.
Keep the first command discoverable when the group is absent.

Specify one authoritative relationship record, reverse lookup, duplicate
handling, split and merge behavior, removed targets, history and repair.
Keep links private to the project. Check that exports, mention counts,
prose marks and binder appearance stay unchanged.

## 8. Further integration

Reassess these independently after writers have used document connections.

- Passage-level links require re-anchoring through edits, splits, merges
  and restore. Review Continuous draft, layouts and competing gutter marks.
- Research questions may fit existing Notes or Issues. Test that workflow
  before adding another queue.
- Agent assistance needs explicit scope, treatment of imported material
  as untrusted content, source citations and review of proposed changes.
  Preserve the writer's authority over fictional facts.

None of these is a prerequisite for filing material, studying it or
returning to a source from a scene.
