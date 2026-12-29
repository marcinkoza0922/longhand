# Notes and Research roadmap

Each feature needs a reviewed implementation spec. This roadmap sets
the order and records checks for web references.

- [Phase 1 implementation](phase-1.md) covers the writer's workflow, application changes, delivery order and acceptance checks.
- [Phase 1 storage and recovery](storage.md) specifies file discovery, identity, attachments, moves and compatibility.
- [Phase 1 file handling](files.md) covers Copy, Link, Move, binder indicators, Git coverage and portable archives.

Specify the writer's task, controls, scope, formats, compatibility,
recovery, keyboard use, performance, manual changes and tests. Investigate
feasibility first where it could change the experience.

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
| 2. Web references | Text and bookmark pages | OS browser, clipboard |
| 3. Visual references | Image and folder views | Reusable annotation storage and navigation |
| 4. Documents | PDF viewer | Rendering dependencies, indexing and resource limits |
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

In Notes and Research, writers can open, copy and edit HTTP and HTTPS
addresses and Markdown links with the keyboard or pointer.
Editing one reference use converts it to an inline link with its
label and title. The definition and other uses stay intact. Page Undo
and autosave apply.

Earlier shots showed the focused field and both buttons at 1200×800 and
460×680 at 1.5× scale. Simulated Linux input confirmed one local handoff
and saved a pointer edit. X11 preserved the original spelling on paste.
Simulated Wayland input lacked the press serial for clipboard ownership.

### Bookmark pages

Bookmarks use the [page format](../../file-formats/README.md#web-references-in-pages)
in both roots. The filename supplies the title. Each excerpt keeps its own
source snapshot. [History](../../version-control/README.md) restores the
complete page at its current path and keeps current attachments. Archives
include the page independently of history and linked media. Writers choose
titles without fetching them. No embedded browser or automatic web archive.

Use **More › Edit source…**, **Edit › Edit source…** or the command palette
to change the address or clear optional details. Save pending observations
before checkpointing the full page. Keep the proposed details available
for retry if History fails. Cancel and unchanged Save create no revisions.

Earlier shots showed all four source fields and both actions in three
themes at 1280×820 and 900×680 at 1.5× scale. An X11 run confirmed one
handoff, pasted the source over selected observations and saved an author
with the observations intact.

### Harbor checks

The network-free project test saves two identical passages at A and a
third at B. Replacing the observations, reopening, moving the parent
from Research to Notes and reopening again preserves all three IDs,
their sources and the manifest. The failed flush and second checkpoint
tests run in both roots. Archive extraction covers all four combinations
of history and linked media.

The editor tests count one scan across caret movement, menu construction,
hover and repaint. A burst of three edits starts one scan and queues
only the latest revision. The stale result leaves no active ranges.

Debug GPUI tests compared `db6621ac` with the revised editor on identical
buffers. Each value is the median of nine pairs of keystrokes in ms,
including settling background tasks and drawing a frame. The plain page
and formatted scene used 256 lines each. The two 1 MiB pages repeated
inline links or references with URL labels and an 8,000-character path.

| Buffer | Right, Left before | After | Type x, Backspace before | After |
| --- | ---: | ---: | ---: | ---: |
| Plain page | 6.9 | 6.3 | 8.5 | 7.4 |
| Scene | 19.9 | 17.6 | 35.4 | 32.1 |
| Inline links | 11.8 | 12.4 | 227.5 | 173.3 |
| Repeated references | 14.8 | 14.9 | 247.5 | 154.9 |

The first implementation took 820.4 ms for the inline typing pair.
Repeated destinations now share validation. The editor retains the two
most recent completed scans and reuses ranges only for identical bytes.
An exact reversal also reuses word counts and Markdown styling. The
editor keeps all targets available and supplies underlines near the
viewport. Scrolling to the end and back kept the scan count at one.
The repeated pair measures a warm cache. The retained
[`harbor_timings` test](../../../../crates/longhand/src/editor/tests/timings.rs)
also measures each key separately and nine successive insertions. Use
`LH_FIXTURE` with `plain`, `scene`, `links` or `adversarial`. Run each
fixture in a separate process on both trees. For the baseline use
`db6621ac` and omit only the web setup. The first frame uses direct
dispatch because simulated keystrokes drain the background queue.
The settled measurement includes that drain and another draw.

The editor now collects link offsets during ordinary Markdown styling
and resolves the addresses in the background. It uses the parser's
unreported source gaps to exclude duplicate definitions and scans
only the gaps between protected ranges for bare addresses. A smaller
margin around the visible rows limits decoration work on navigation.

Each cell below is the median of alternating runs in milliseconds,
baseline followed by revised. Each run took nine samples per key.
Plain and Scene used three runs, References five. Inline used 12 pairs
with alternating start order and CPU affinity 2,4.

| Fixture | Right | Left | x | Backspace | Unique first frame | Unique settled |
| --- | --- | --- | --- | --- | --- | --- |
| Plain | 3.33 / 3.27 | 3.34 / 3.22 | 3.81 / 3.36 | 3.80 / 3.39 | 3.76 / 3.53 | 5.30 / 5.39 |
| Scene | 9.37 / 9.16 | 9.39 / 9.16 | 14.63 / 14.55 | 14.58 / 14.53 | 14.54 / 14.53 | 19.09 / 19.09 |
| Inline | 5.81 / 4.49 | 5.75 / 4.47 | 90.38 / 18.25 | 92.17 / 19.26 | 90.70 / 70.67 | 92.89 / 85.07 |
| References | 6.88 / 6.73 | 6.89 / 6.76 | 99.11 / 19.73 | 97.48 / 20.21 | 99.28 / 82.13 | 102.26 / 99.98 |

With underlines visible, inline navigation initially cost an extra
0.16 ms per key. GPUI now reuses shaped lines for soft-wrapped prose
without a syntax highlighter. Changes to decorations or the display map
invalidate the cache. Right ranged from 5.20–6.05 ms at baseline and
4.03–5.42 ms after the change. Left ranged from 5.17–5.97 and 4.02–5.41 ms.

**Headless screenshots.** In Longhand Light, Longhand Dark and Github
Dark High Contrast the excerpt detail showed the focused quotation,
its original address, author and four actions. At 1280×820 both panes
were visible. At 1040×680 with 1.5× scale the split fit with the binder
hidden. With the binder visible at 900×680 the panes became tabs.

**Native Linux.** In a private X server with a local URL handler,
Standard, Helix and Vim each opened the command palette by keyboard
and confirmed the current source. Each run added one handler entry.
Standard opened the review by pointer, tabbed from Browser address to
Copy web address and pasted the address into observations. Helix and
Vim opened the first excerpt by pointer and showed its earlier address
and author. Helix tabbed from the quotation to the address and Copy
excerpt. Vim clicked Copy excerpt. Both pasted the passage into the
page and saved it. The first Xwayland attempts produced no visible
response. Waiting for the X11 window to redraw before checking each
action resolved the earlier missing handoff and paste evidence.
In Standard, Tab moved from Browser address through Copy web address,
Cancel and Open in browser. Shift+Tab reversed that order. The palette
showed that Delete excerpt requires an excerpt open in the inspector.
When the local handler returned an error, a Firefox troubleshooting
window appeared. Reopening the review and copying the address still
worked. The keyboard walkthrough saved two copies of “High
tide at noon” at the harbor address and a third after changing the
source to the port address. The file held three IDs and both earlier
addresses. A separate fixture with incomplete History refused the
source change and kept the proposed address in the form. Project search
retained the previous section. The manual now includes selecting the
bookmark’s section before searching. Alt+S initially opened File on
release after changing the scope. The revised editor handled the chord
without opening File. Standard, Helix and Vim found all three passages and
opened Excerpt 2 by keyboard. Find on the page returned both earlier
addresses for “harbor#map”. Vim repeated that search after restarting.
The failing handler test exercised manual copy after a launcher error.
The desktop tried another launcher. The subsequent X11 runs used a
private display, an isolated executable path with Git and a recording
`xdg-open`, and an unavailable application D-Bus address. Standard,
Helix and Vim each created Island from the palette and confirmed
`https://island.test/` once. In a separate run with only Git on the
path, each preset edited the source, captured a passage, copied it
into observations and confirmed the browser review. Copying the
source afterward produced the supplied `https://port.test` in the
saved observations. The clipboard started empty in the private session.
The saved pages showed the earlier addresses and the new attribution.
XTest input was unreliable under the virtual compositor. Direct X11
key events reached the mapped Longhand window. Screenshots sometimes
lagged the interaction, so the saved bytes and handler log supplied
the evidence for the changes and handoffs.
In all three presets, Escape kept the Island excerpt and Tab followed
by Enter removed it. Each file retained its original source. The
confirmation now focuses Cancel first and includes the delete button
in keyboard navigation.

The keyboard-only X11 checks used a private KWin display, direct key
events, isolated project copies and a recording `xdg-open`. In Standard,
Helix and Vim, Focus Binder opened Page. Copy web address pasted
`https://Port.test/a` beside the inline link. Open in browser submitted
`https://port.test/a` once per preset. Edit web address saved
`[Port](https://new.test/)` and preserved the pasted spelling.
On Map, Edit source saved `https://b.test/`. Show excerpts, Enter,
four Tabs and two Enters sent the first passage’s original
`https://example.test/harbor#map` once in each preset. The saved
source and excerpt records confirmed the two addresses.

With only Git on the executable path and no application D-Bus,
each preset confirmed the review, reopened it, tabbed to Copy web
address and pasted `https://new.test/` into Page. The recorder stayed
unchanged. The compositor sometimes showed an earlier frame. Saved
files and the recording established the results independently of
the simulated tests.

### Rules for both roots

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

Specify bookmarks, highlights, page-linked excerpts and regions on scanned
pages separately. Reuse image interactions where possible. Account for
printed page labels, missing text and changed editions. Evaluate full-text
project search and OCR independently.

## 5. Audio and video

Start with a playback investigation on Linux. Specify supported formats,
fallbacks, packaging, seeking, subtitles, resource use and releasing the
player on close. Keep play, seek, skip, volume, speed and resume local
to the item. Let playback continue while writing in the other pane.

Capture the playhead immediately when adding an observation. Jump back to
a timestamp or replay and loop a marked range. Specify bindable commands
that work from the draft, including how to choose between two players.
Consider imported transcripts before automatic transcription.

Use [Phase 1 file handling](files.md) for local and linked recordings.
Keep observations available if the recording disappears and reconnect
them by item ID when the writer locates it.

## 6. Online sources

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
