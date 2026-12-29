# Playing recordings on Linux

Can a writer seek within a linked interview, see the picture inside a
pane and keep typing while the sound continues? The key technical questions
are whether the decoder needs the original pathname, who owns the clock,
and how to stop producing pictures when the editor is busy.

## Experiment

On Nobara 44 x86-64 with GStreamer 1.28.9, generate an eight-second
640 × 360 test pattern at 25 frames per second with silent stereo audio.
Use FFmpeg 8.1.3 for fixtures only.

```sh
ffmpeg -f lavfi -i testsrc2=size=640x360:rate=25 -f lavfi -i anullsrc -t 8 -c:v libx264 -c:a aac test.mp4
ffmpeg -i test.mp4 -c:v libvpx-vp9 -deadline realtime -c:a libopus test.webm
for ext in wav mp3 flac m4a ogg; do ffmpeg -i test.mp4 -vn "test.$ext"; done
```

A temporary Rust probe called the installed GStreamer and GstApp libraries
directly. Pass the open regular file as stdin. The following reproduces
the MP4 pipeline with a headless audio sink.

```sh
gst-launch-1.0 filesrc location=/proc/self/fd/0 ! qtdemux name=d \
  d.video_0 ! queue ! h264parse ! avdec_h264 max-threads=2 ! videoconvert ! videoscale ! \
  video/x-raw,format=BGRA,width=320,height=180 ! appsink name=frames max-buffers=1 drop=true sync=true wait-on-eos=false \
  d.audio_0 ! queue ! aacparse ! avdec_aac ! audioconvert ! scaletempo ! fakesink sync=true < test.mp4
```

To repeat the interactive part, drive the graph through the library.
Wait up to three seconds for each state transition. Preroll in PAUSED,
query duration, then issue a TIME seek with FLUSH and ACCURATE, SET
start and no stop. Read the paused position after settling. Play for
500 ms without polling frames, pull one sample with a 100 ms timeout,
pause and read position again. Repeat backwards at increased speed.
Finally transition to NULL and release the sink and pipeline.

| Input | Demux and decode | Duration (ms) | Seek 3456 ms, then 1× (ms) | Seek 1200 ms, then 1.5× (ms) |
|---|---|---:|---:|---:|
| MP4 | qtdemux, h264parse, avdec_h264, aacparse, avdec_aac | 8000 | 3456 → 3956 | 1200 → 1950 |
| WebM | matroskademux, vp9dec, opusdec | 8018 | 3456 → 3956 | 1200 → 1950 |
| WAV | wavparse | 8010 | 3455 → 3956 | 1200 → 1950 |
| MP3 | mpegaudioparse, mpg123audiodec | 8045 | 3456 → 3956 | 1200 → 1950 |
| FLAC | flacparse, flacdec | 8010 | 3456 → 3956 | 1200 → 1950 |
| M4A | qtdemux, aacparse, avdec_aac | 8011 | 3456 → 3956 | 1200 → 1950 |
| Ogg | oggdemux, vorbisdec | 8010 | 3456 → 3956 | 1200 → 1950 |

Both video paths delivered 230,400 bytes per pulled frame, exactly
320 × 180 × 4. The clock kept advancing when the consumer fell behind.
Teardown took under 5 ms in these runs. A separate MP4 run with
`fdsrc` peaked at 110,716 KiB RSS according to GNU time. These tiny
fixtures give no upper bound for long recordings or large frames.

## Failures that change the design

- Substituting `fdsrc fd=0` worked for MP4 but Vorbis reported a
  successful seek and played from zero. Waiting another 100 ms after
  each seek still gave 0 → 500 and 0 → 750. Use `filesrc` with the fixed
  procfs descriptor path. Verify the actual clock after each seek.
  Piping bytes from another process would lose regular-file seeking.
- Removing both queues from MP4 left preroll asynchronous after three
  seconds. Give each stream a bounded queue and time out stalled loads.
  Feeding WAV to the MP4 pipeline failed during preroll. Reject mismatches.
- A single SRT cue piped through `fdsrc ! subparse ! fdsink fd=1`
  produced the expected text. This leaves synchronization, untrusted
  markup and track selection to test. Keep subtitle files explicit.

## Decision and limits

Use an optional Linux worker with GStreamer Rust bindings and explicit
graphs. This gives the app raw frames and a shared playback clock without
a native video window. Build the worker separately so machines missing
development packages can still build the editor. This machine had the
runtime plugins but no pkg-config entry for gstreamer-app-1.0.

The synchronized fake sink exercised decoding and timing only. Verify
audible output, pitch, latency, device loss, subtitles, actual GPUI texture
turnover, worker cancellation and memory under load before shipping.
An open descriptor survives a pathname change but permits in-place
modification. See the [playback runtime](../design/improvements/notes-and-research/playback-runtime.md)
for source checks and fallback behavior.

## Isolation follow-up

Reran the seven fixtures with a temporary Rust probe in separate
Bubblewrap processes on the same distribution and GStreamer version.
The outer development sandbox blocked network namespace setup. Running
Bubblewrap directly worked. The probe used the following launch shape,
with the compiled probe in the current directory and a regular file on stdin.

```sh
bwrap --unshare-all --die-with-parent --ro-bind /usr /usr \
  --symlink usr/lib64 /lib64 --symlink usr/lib /lib --proc /proc --dev /dev \
  --tmpfs /tmp --clearenv --setenv PATH /usr/bin --setenv HOME /tmp \
  --setenv GST_PLUGIN_SYSTEM_PATH_1_0 /usr/lib64/gstreamer-1.0 \
  --ro-bind "$PWD/probe" /probe /probe mp4 < test.mp4
```

The probe checked that the host home and password file were absent and
a TCP connection to a documentation address failed. For every input the
paused position and position after 500 ms were 3456 → 3956 ms at 1× and
1200 → 1950 ms at 1.5×, truncated to milliseconds. Both video runs
reported a missing Fontconfig configuration during plugin discovery.
No host fonts were needed for the tested pipelines.

This verifies descriptor-based seeking in this namespace layout with a
fake audio sink. The probe inherited stdin at launch, exposed all of
read-only `/usr` and used the default scanner. Test the narrower runtime,
post-handshake descriptor transfer and parent audio output separately.

## Editor integration test

Build the standalone helper and run the editor test from the repository
root. Set the fixture directory to the location of the seven files above.
The test needs Bubblewrap and a working PulseAudio or PipeWire service.

```sh
cargo build --locked --manifest-path playback/Cargo.toml
LONGHAND_TEST_PLAYER="$PWD/playback/target/debug/longhand-player" \
LONGHAND_PLAYBACK_FIXTURES=/path/to/fixtures \
  cargo nextest run --profile agent -p longhand isolated_recordings
```

All seven fixtures played with the restricted plugin set, descriptor
handoff after the handshake and parent-side audio output. The test checks
the digest, video frames, playback at 1× and 1.5×, stopping at the end
of a range, repeating a range and seeking outside it. The audio tracks
contain silence. Listening tests and device latency measurements remain open.

## Transcript storage cost

A temporary Rust example timed one debug build call to
`longhand_core::items::records::Index::read` over 50 valid local recording
records. Each synthetic TOML transcript contained 10,000 one-second cues
with 145 ASCII characters each, totaling 1,977,900 bytes per transcript.
With the payloads in a sibling directory the index read took 0.53 ms.
Appending them to the records raised it to 5.33 s. Both reads returned
50 records without diagnostics. This single run measures item indexing
only. Keep large cue lists outside the index and test that unrelated
operations never open the payloads.
