# Longhand roadmap

**Now — prepare the first public desktop release.** Polish and bug fixes
are in progress. A thorough optimization pass and a comprehensive code
review remain. The [post-release ideas](backlog.md) have no delivery dates.

## Before sharing the app

The [testing plan](testing/README.md) breaks these checks into repeatable
experiments and lists which ones need a packaged build.

- **Polish the everyday path.** Try a clean install, start a novel, import
  a draft, write and undo across scenes, close and reopen, then export.
  Repeat with *Harbour* and a large series. Fix obvious breakage and
  confusing dead ends. Verify that an interrupted save, an external edit
  and a failed upgrade each leave the writer a way back to their work.
- **Measure performance.** Record release builds, hardware and project
  sizes so we can repeat the tests. Compare cold start, project open,
  typing latency during autosave and indexing, scrolling, search, peak
  memory and export time. Profile the slow paths, fix them and rerun the
  same workloads. Include repeated page turns in a research PDF.
- **Review the whole codebase.** Track coverage by crate and subsystem,
  including packaging and vendored changes. Start with saves, migrations,
  recovery, archives, Git, imported files and agent write boundaries.
  Review UI state, background work, resource use and error handling too.
  Record findings by severity and add regression tests for fixes.
- **Check the release candidate.** Run the full test suite and both lint
  checks. Test the actual packages on clean systems, including upgrades,
  desktop integration, offline use, PDF reading and export. Verify that
  missing optional tools leave editing usable. Resolve data loss, crashes
  and broken core workflows before publishing. List known limitations,
  installation steps and recovery instructions alongside the downloads.

## Executable and package size

Compare the executable, compressed download and installed footprint
separately. Moving assets out of `include_bytes!` can shrink the executable
while leaving the same bytes in the download. Measure the largest sections
and dependencies first. Compare builds with and without Typst to estimate
the cost of PDF export. Keep export in the release baseline.

The [PDF reader](improvements/notes-and-research/documents.md#pdf-implementation-and-acceptance)
already loads a shared library dynamically. Each worker writes the embedded
library to a private directory before loading it. The Linux x64 library
in `vendor/pdfium/pdfium-linux-x64.tgz` is about 7.9 MiB.
The four Source Serif faces together take less than 1 MiB.

Try shipping the same verified PDFium library alongside the app and
loading it from a trusted package path in the worker. Compare page-turn
latency and temporary writes as well as size. Preserve process isolation,
license notices and archive verification. Test missing and mismatched libraries
and moving a portable installation. Never search a novel folder or the
working directory for native code. Keep the embedded design unless the
experiment shows a worthwhile benefit.

## Desktop targets

These are release goals. Publish each combination once its packaged build
passes on that architecture. A suggested first test is the Linux x64
archive, which can establish the file layout for the other Linux packages.

| System | Architectures | Distribution |
|---|---|---|
| Linux | x64, ARM64 | `.tar.gz` bundle, `.deb`, `.rpm` and AppImage. Evaluate Flatpak separately. |
| Windows | x64, ARM64 | Installer and portable `.zip`. Test both from a standard user account. |
| macOS | ARM64 | Test a signed, notarized app on Apple silicon. Decide on Intel separately. |

- **Linux.** Check both Wayland and X11. Document which packages provide
  the [playback helper](improvements/notes-and-research/playback-runtime.md)
  and which GStreamer components the host supplies. Before adding Flatpak,
  test linked research outside the project, system Git, OCR and launching
  external agents under its sandbox.
- **Windows and macOS.** Arrange signing and native testing, including
  keyboard shortcuts, file associations and paths. Document playback
  availability per platform. Secure access to a Mac or a tester before
  promising support. Defer Intel Macs unless writers need them and someone
  can test updates on that hardware.

## Tablets after the desktop release

**Android.** Investigate the regular interface on a large screen with a
[hardware keyboard and mouse](https://developer.android.com/develop/ui/views/touch-and-input/input-compatibility-on-large-screens).
A touch redesign is out of scope. The current GPUI platform dependencies
include iOS but lack an Android backend. First prove that a window can
render editable prose with shortcuts, selection and scrolling. Then open
a real project, edit it, suspend, resume and verify the saved files.

**iPadOS.** Revisit when a Mac and iPad are available for development and
testing. Try the same writing session with a keyboard and pointer. Check
project folder access, history and recovery across app suspension before
deciding which desktop features can travel with it.
