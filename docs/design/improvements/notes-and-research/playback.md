# Phase 5 · Audio and video

Listen to a harbour interview beside the draft. When the speaker names
a boat, mark the moment without leaving the sentence. Replay the name
slowly, then find that passage again after moving the interview from
Notes to Research.

**Implementation status.** The editor supports observations, ranges and
imported transcripts. Playback requires the optional Linux helper.
See [runtime limits](playback-runtime.md#implementation-status) and
[release checks](#release-checks). Use the existing file pane in both
roots. Keep plain pages, file import, recording backup rules,
manuscript exports, project search and agent tools unchanged. No recording,
streaming or automatic transcription.

## 1. Listen beside the draft

Center the audio player as a group in the pane. Show embedded album art
above the controls and a rolling waveform during playback. Reserve its
space on pause so the controls stay put. Offer **Hide visualizer** and
**Show visualizer** under **More…**. Remember the choice per project on
this device and default to hidden with reduced motion.

Selecting a recording in the binder loads it paused. Enter focuses it and
Ctrl+Enter opens it beside the draft. Keep the title and file actions.
Center the five-second skip icons around Play, Pause or Replay. Center
elapsed time, duration and **More…** below them. Fit the picture in the
remaining space, centered with its aspect ratio and orientation preserved.
Click the picture to focus the player and toggle playback, including
replay at the end. Center a translucent play icon over the paused picture.
Beside the time, show **−**, **Volume** with the current percentage
and **+**. Step by five percentage points or click **Volume** for an
exact value. Replace these controls with **No playable audio track**
and omit **Volume** from **More…** when no audio stream is available.
Under **More…**, switch between **Original video size** (cap enlargement
at the decoded frame size) and **Fit video to pane** (default per view).
Audio needs no picture. Restored panes and Back show saved text and
**Load recording** without reading media. A replacement needs fresh consent.

- Drag the seek bar to preview the destination time. Pause during drag,
  seek once on release and restore the previous play state. Escape cancels.
  Clicking the elapsed time opens **Go to time…**. Accept seconds,
  minutes:seconds or hours:minutes:seconds with up to three fractional
  digits on seconds. Reject negatives, subordinate fields above 59,
  overflow and positions past the end. Show milliseconds when editing.
- With the player surface focused, Space toggles play and pause, Left
  and Right skip five seconds, Home and End go to the bounds, G opens
  **Go to time…** and M opens **More…**. Clamp skips. At the end pause
  and offer **Replay** from zero. Focused controls keep their own keys.
  Tab reaches all actions. Show names and bindings on icon buttons.
- **More…** offers **Volume** (0–100%, initially 75%), **Speed**
  (0.5×, 0.75×, 1×, 1.25×, 1.5×, 2×, initially 1×) and **Subtitles**
  when present. Preserve pitch. Start subtitles off. List embedded
  UTF-8 plain text tracks by language and track number. Render cues as
  literal wrapping text against a contrasting background. Ignore other
  tracks and attachments. Never discover sidecars automatically.
- Keep playing through F6, typing, narrow windows and focus mode while
  the document remains in either [pane](../../ui/side-by-side.md).
  Starting a second player pauses the first. Replacing the document,
  closing its pane or closing the project stops it even if navigation
  history retains the document. Returning restores a paused position.

Register **Play or pause recording**, **Skip recording back 5 s**,
**Skip recording forward 5 s** and, in increment 2, **Add observation…**,
**Start range**, **End range…**, **Replay range** and **Loop range**
in the palette and key binding editor. Leave cross-pane shortcuts
unbound in all presets. Never intercept printable keys in prose.
Target the leading recording, otherwise the only open recording.
Opening the palette retains the originating pane and target session.
Cancel dispatch if that session closes or changes.
Name the target in the palette. Disable unavailable actions with a
reason. Never redirect a command from a missing file to its neighbour.
Transport commands preserve focus, selection, scroll and editing mode.

Follow the [playback runtime](playback-runtime.md) for supported formats,
isolation, resource limits, verification and device state. Start paused
at the saved position only after the file digest matches. Allow immediate
play from zero while checking. Keep saved text available on failure.

## 2. Mark a moment or range

**Add observation…** (A on the player) captures the media time at command
dispatch, before opening the form or pausing. Use the latest confirmed
clock sample advanced by monotonic elapsed time at the current rate
while playing. Refresh samples at least every 50 ms. During a pending
seek or stale clock, disable capture until confirmed. Pause for the form,
show the editable time and **Observation***, then **Save** or **Cancel**.
Return focus to the originating pane, restoring previous playback only
if the same session still owns it. Leave the form open on save errors.

**Start range** (I) captures a start and keeps playing. Show the time
and **Cancel range**. **End range…** (O) captures the exclusive end
before opening the same form. Require a later end and at least 500 ms
for looping. Allow correction of either time. Keep these actions under
**More…** too.

Show **Observations…** when populated. Filter by text or formatted time,
order by start then ID and show the complete selected text. Enter seeks
and pauses. **Replay range** plays once and pauses at the end.
**Loop range** repeats the selection using timed segment seeks until
toggled off, a seek outside it, another selection or close. Pause retains
the loop. For loops require both boundaries within 40 ms of requested
audio time and gaps under 50 ms at the output. Allow one video frame
of picture error. Stop looping and explain if the source cannot meet
these limits. Offer **Edit observation…** and **Remove observation…**.
Confirm removal with its time and explain recovery through History.

### Item records

Reuse format 14 and the existing consent and checkpoint path on first
persistent use. Store a separate optional table in the reference's
[item record](storage.md#persistent-identity-and-attachments).

```toml
[[media.observations]]
id = "bb43fe85-ad30-42d6-b8cc-3227935bcf1f"
digest = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
start_ms = 73450
end_ms = 76900
text = "The pilot calls the boat Linnet."
```

Use unique canonical v4 UUIDs, lowercase full BLAKE3 hex and nonnegative
signed 64-bit integer milliseconds. Omit the end for a point. Require
nonblank text up to 16 KiB. Validate bounds against the matching duration
when available. Keep malformed or newer media data intact and block
edits with the record path. Compare prior data and use the checked atomic
record edit, preserving unrelated keys. Keep unsaved text on conflict.
Older clients can ignore the table. Verify preservation on moves and
archive conversion before relying on format 14.

Before each observation edit or removal and each transcript replacement
or removal, flush affected edits and checkpoint the previous version
through the existing History path, even before idle save. Recheck prior
contents after the checkpoint. Abort on failure and keep the form.
Expose **Open as a copy…** for project revisions in History using the
existing revision copy operation. Select the earlier revision and read
and copy the saved text without restoring the whole draft.
Include that route in removal confirmations.

Keep observations available by item ID without a decoder or source.
Group mismatches under **Other versions** with times and text, disabling
jumps. After **Locate…**, re-enable matching targets only. Never infer a
match from duration or filename. History tracks the record. Back up
recordings under the existing archive rules.
Allow copying, text-only edits and confirmed removal offline. Lock times
and digest until verified. Use existing linked repair for external files.
Implement local **Locate…** for absent local sources in both roots per
[storage recovery](storage.md#changes-and-recovery). Preview all uses,
accept only an unclaimed regular reference under either root, preserve
the UUID and reject collisions. Reopen and verify before enabling jumps.

## 3. Bring a transcript

Under **More… → Import transcript…**, choose a UTF-8 SRT or WebVTT file
up to 2 MiB and 10,000 cues. Preview the count and first cues. Reject
invalid timings, unsupported styling and out-of-bounds cues with a line
number. Require a verified recording and recheck its session and digest
on confirmation. Accept a BOM, LF or CRLF, blank-line-separated cues,
optional identifiers and multiline plain text. Require SRT
`HH:MM:SS,mmm` and WebVTT `HH:MM:SS.mmm` or `MM:SS.mmm`, a WEBVTT
header for VTT, and a positive interval. Reject markup, cue settings,
extra blocks, NUL and blank or over 16 KiB cue text. Allow overlaps.
Sort by start, breaking ties by input order. Show at most three active
cues in six lines, indicating overflow. Keep all text in **Transcript…**.
Keep the source path private. Confirm replacement or removal and retain
observations. Explain that the text enters History and archives.

**Transcript…** searches this text locally and jumps like observations.
Offer it as a subtitle choice. Preserve offline reading and the same
edition checks. Do not send recordings or text to a service.

### Transcript files

Use one UTF-8 JSON file per edition at
`transcripts/<item-uuid>/<digest>.json` in the project root, with the
same canonical identifiers as observations. Store a version 1 object
with `version`, `digest`, a nonblank display `title` up to 1 KiB and
ordered `cues` containing integer `start_ms`, exclusive `end_ms` and
literal `text`. Cap serialized size at 16 MiB. Validate the same limits
on read, reject duplicate keys and mismatched identities, preserve
unsupported files and block overwrites. Check bounds when duration is
available. Enumerate only the selected item's editions. Load one on
demand off the UI thread. Never parse cues during ordinary item indexing.

On first confirmed import use the next free project format after 14
with consent and checkpoint so older builds cannot orphan transcripts.
Assign the reference ID first. A failed import can leave an upgraded
project and unused ID. Use checked paths, atomic writes and prior-content
checks for changes. Keep the original on conflict or failure.
Track files in Git, both archive modes and independent copies even if
media is omitted. Moves, link conversion and repair keep the UUID.
On confirmed deletion count transcripts and observations in the warning.
Retain both with retained missing records. When removing an identity,
journal removal of its transcripts alongside the record and recover
them together. Restore both in whole-project restores. Treat concurrent
edits to one transcript or deletion against edits as conflicts. Preserve
orphan files for repair and never match by name.

## Release checks

1. Run the spike fixtures, including Vorbis and missing plugins. Check
   audio-only and silent video, actual speaker output, pitch, subtitle
   timing after seeks, device loss, malformed files and remote references.
   Measure memory, UI responsiveness and texture count with two long
   recordings, repeated open/close, stalled reads and a killed worker.
   In CI build editor-only and packaged configurations. Test denied
   isolation, inaccessible home and network, hostile plugin variables,
   protocol mismatch and zero decoder starts on passive navigation.
   Stall hashing across rapid switches and check worker counts, close
   latency, stale replies and preservation of prior resume state.
2. Exercise both roots, all presets, pointer and keyboard, a 320 px pane,
   hidden companion and a plain note. Verify exact draft selection after
   transport and cancelled forms. Delay form creation and check that the
   captured timestamp stays fixed. Measure loop boundaries and gaps with
   compressed audio and long-GOP video across rates.
3. Move across roots, convert a link, unplug and reconnect, replace with
   equal-length content, restore History and round-trip both archive
   choices. Test concurrent saves, malformed records, cancelled upgrades
   and failed transcript replacement. Verify no grant or resume data leaks.
   Recover two edits and a removal before idle save, then inject a failed
   checkpoint. Test offline editing, repair collisions, overlapping cues,
   malformed imports, merge conflicts and interrupted folder deletion.
   With 50 transcripts of 10,000 cues each assert zero payload reads
   during item indexing and opening an unrelated page.
4. Update the Files manual with each increment's controls, supported
   formats, Linux setup, recovery, backup and privacy guidance.
