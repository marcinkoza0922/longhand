# Phase 6 · YouTube moments

Keep the foghorn and the harbour bell from one interview beside a scene.
Use **Add web page…** in either root as usual. On a recognized bookmark
put **Edit moments…** beside **Edit source…**. Keep plain pages, other
bookmarks, binder, exports, search and playback unchanged.

## Collect and revisit

Show the source timestamp when recognized. Tab to **Edit moments…**.
Enter one time per line followed by an optional label. Accept seconds,
M:SS, H:MM:SS or a timestamped share link to that video. Preserve order.
Ignore empty lines, reject duplicates by second and identify the first
bad line. Save (Ctrl+Enter) confirms the whole list, including removals.
Escape cancels. Never consolidate separate pages automatically.

Show saved times as quiet buttons with their labels in a bounded scrolling
area above observations. Activate with Enter or click to open an HTTPS
watch address containing only the video ID and seconds. Keep **Open in
browser** and **Copy address** for the original, including any playlist
and tracking values. Only explicit browser actions send an address to
the OS. No browser inspection, provider requests, credentials, cache,
expiry or network setting. All saved text works offline.

## Recognition and recovery

Apply [page link validation](page-links.md) first. Recognize youtu.be
paths and youtube.com watch, shorts, live and embed links including www,
mobile and music hosts. Require default ports and one unambiguous
11-character ASCII video ID (letters, digits, hyphen and underscore).
Accept one t or start query parameter or a t fragment in seconds or
ordered h/m/s units. Unknown forms retain ordinary browser actions.
Discard pasted link parameters after extracting the time.

Add optional `moments` to the [bookmark header](bookmarks.md), an
ordered array of objects with `seconds` (unsigned 32-bit integer) and
`label` (one line, at most 256 bytes). Limit to 100 entries. Omit empty
collections. Reject a change of video while moments remain. Clear them
explicitly first. Validate on write and read. Keep malformed records
visible as raw text. Older readers treat extended headers the same way.
No migration. Preserve through ordinary edits, moves, archives and
History. Use the existing checkpoint, stale edit and merge rules for
the complete header. Keep failed submissions editable.

Test both roots, shared links, conflicting times and IDs, misleading
hosts, overflow, list limits, generated destinations, round trips,
changing sources and History. Document entry, confirmation and offline
behavior in the Notes manual. For transcripts and pairing, a linked
recording already supports imported cues. Automatic pairing would need
edition and time offset checks. Leave it separate.
