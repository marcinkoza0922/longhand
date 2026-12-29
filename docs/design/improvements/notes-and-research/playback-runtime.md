# Phase 5 · Playback runtime

Part of [Audio and video](playback.md). Start a paused session on binder
selection, explicit open or **Load recording**. Verify the source before
applying saved state.

## Implementation status

On Linux, `cargo xtask build` and `cargo xtask run` build the matching
helper beside the editor. Keep the ordinary editor build independent of
the helper. See [build and run with playback](../../../../README.md#build-and-run-with-playback).
The LH3 protocol carries PCM running times, audio clock feedback and an
optional cover before the ready message. For audio-only recordings, read
embedded JPEG or PNG tags inside the helper (including ID3 for MP3). Cap
encoded art at 8 MiB and each axis at 4096 pixels. Send one BGRA thumbnail
up to 512 × 512. Ignore unreadable art. Compute waveform peaks from decoded
stereo samples over 62.5 ms windows.
A trusted instance of the helper in `--output` mode accepts only validated
PCM from the editor. It uses the PulseAudio simple API, including on
PipeWire. The decoder stays isolated. The editor subtracts measured
latency from the end time of accepted samples and returns that clock
with the seek generation and loop number. The decoder aligns picture
and embedded text sinks to that clock and reports media time at the
requested speed. Silent tracks and gaps use pipeline time.

A disposable instance of the editor resolves the device grant, hands
back an open descriptor and rechecks identity. Save dialogs wait
asynchronously for a fresh check. Playback takes priority over a paused
pane’s digest. A preempted digest restarts from zero. The editor keeps
slots occupied through reaping, even if a drive stalls after cancellation.

See [Linux playback measurements](../../../spikes/media-playback.md#editor-integration-test)
for clean installation and virtual audio checks. Physical speaker and
display timing, including wireless outputs, still needs a listening test.

## Source identity and resume

Follow [file handling](files.md). Resolve through the device grant or
project root on a worker. Extend the current path resolver to open and
validate a regular file without following substituted links. Pass that
open handle to the decoder. Keep the binder label independent of the
source name. Check file identity, size and modification time before and
after reading, every second during playback and before saving a mark.
On change, disappearance or revoked access, stop and offer **Reopen**
or **Locate…**. Never silently switch to replacement bytes.

Stream a BLAKE3 digest in bounded chunks off the UI thread. Play from
zero on request while checking a large file. Show **Checking recording…**.
Only resume automatically if still paused and untouched when the digest
matches. Otherwise offer **Resume at …** for a match. Hold new marks in
the open form until verified. Keep an unsaved observation available to
copy if validation fails. Metadata checks cannot detect every in-place
edit. Rehash on each open and discard stale results by session generation.

Run validation and hashing in disposable workers. Use positional reads
on the approved file so hashing cannot move the decoder's cursor. Allow
one validation worker per pane, one digest job per application and one pending request per pane, replacing
superseded work. Yield between 256 KiB reads to playback, prioritizing
the active recording. Keep validation independent of the digest queue.
Stop playback on a missed two-second validation deadline. After ten seconds
without digest progress cancel the job, show **Retry** and keep saved jumps and new saves disabled.
Cancel on replacement, grant change or close. Apply the helper shutdown
deadline below. Count unreaped workers against their slots even after
a kill request. Report a busy drive and never block the UI or application
exit waiting for kernel I/O.

In device UI state store the last confirmed millisecond, volume and
speed by project, item UUID and digest. Use the validated section path
until an ID exists. Save every five seconds, on pause and on close.
Ignore invalid entries. Resume completed recordings at zero. Never
persist playing state, drafts of ranges or loops. Playback alone writes
nothing to the project.

Buffer changes in memory until verified. After interaction, keep the
current position and controls when verification finishes. Offer the old
resume point separately before the next save. Closing before verification
discards pending state and leaves previous entries intact. Migrate matching
path state when assigning the first UUID.

## Decoder and packaging

Follow the [Linux investigation](../../../spikes/media-playback.md).
Package a separate optional Linux helper built with GStreamer Rust
bindings in a standalone Cargo workspace outside the default build.
Ship it beside the editor in a matching optional playback package.
Require a versioned handshake before sending media. Reject unknown protocol
versions with instructions to update the package. Declare Bubblewrap,
PulseAudio client libraries, GStreamer core, app, base, good, bad,
OpenH264 and libav plugin requirements in
Linux packaging and check individual elements at runtime. Exercise the
shipped package on a clean installation. Keep the editor build independent
of native player headers.

Launch the installed helper with Bubblewrap in fresh user, mount, PID,
IPC and network namespaces. Drop capabilities, clear inherited environment
and descriptors, expose only trusted read-only runtime files, private
procfs, minimal devices and temporary storage. Pin system plugin and
scanner paths and use a private registry. Never mount the project, home,
session bus or host audio sockets. Pass the approved descriptor only
after the handshake over a Unix socket and install it as stdin before
constructing the graph. If isolation fails, keep file actions and text.
Never retry outside isolation.

Support seekable PCM WAV, MP3, FLAC, Ogg Vorbis, AAC in M4A, H.264
in MP4 with optional AAC, MP3 or Opus and VP9 in WebM with optional
Opus or Vorbis. Check
container and stream types before connecting explicit decoder elements.
Use the first supported picture and audio tracks. Report unavailable
sound before playing video silently. Send timestamped raw PCM through
a bounded channel to a trusted system audio output in the parent.
Negotiate fixed stereo 48 kHz float samples, validate frame counts,
cap buffering at 200 ms and flush old generations on seek or pause.
Feed consumed position and device latency back to the pipeline clock.
Before committing to this transport, demonstrate audible synchronized
playback, pause, rate changes and device loss under isolation. Never
interpret media as a playlist, follow external references, open URLs,
run scripts or pass project text to a pipeline parser.

Use one helper per loaded pane, with the approved descriptor on stdin,
a separate control channel and bounded replies. Use the fixed procfs
path from the investigation. Require a finite positive duration and a
working time seek. Use the pipeline clock for sound, picture, cues and
marks. Verify settled seeks within 100 ms, allowing one frame for lower
frame rates. Report the actual time on failure and disable looping.
Coalesce requests and discard responses to superseded seeks.

Limit each encoded stream queue to 8 MiB or two seconds, whichever
comes first. Reject pictures above 3840 × 2160 pixels in area or 4096
on either axis. Deliver at most 1280 × 720 BGRA at 30 fps, one waiting
frame per pane. Drop late pictures, never delay audio for repaint.
Skip transfers while hidden. Replace and release old textures. Cap cue
payloads at 16 KiB and validate lengths and strides before allocation.
Start with a 2 GiB Linux address space limit per helper and measure it
against real decoder threads before release.

Allow ten seconds for preroll and five for a seek. On cancellation signal
shutdown, transition to NULL, close handles and reap off the UI thread.
Kill and reap after one second without exit. Stop on broken parent channel.
Treat all helper replies as untrusted, including errors and timestamps.
Missing helper, procfs, decoder, audio device or unsupported platform,
corrupt data and timeouts leave a specific explanation, **Retry** where
useful, file details, **Show in folder** when available and saved text.
