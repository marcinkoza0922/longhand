# Reading a PDF on Linux

The export crate lays out a book from source. A reference reader needs to
interpret an existing PDF, including fonts and scanned images. Test the
system Poppler tools independently of the export feature.

On this Linux workstation, feed a local document on standard input.
For the three-page pigz manual, `pdfinfo -` reported three pages and
`prlimit --as=536870912 --cpu=8 pdftoppm -scale-to 2048 -f 2 -l 2 -singlefile -png -`
returned a single 1583 × 2048 PNG. `pdftotext -f 2 -l 2 - -` returned
the second page's options. With the Embree manual (269 pages),
`pdftohtml -xml -stdout -i -f 1 -l 1 - unused` included nested outline
entries starting on page 7. The dummy output name is required with stdin.
The pigz manual had no outline. Extracted text can have odd spacing.

The initial prototype used these as optional helpers. This keeps decoder crashes outside the UI
and lets distribution packages supply updates. Process limits bound work
but provide no security sandbox. Use a private working directory, fixed
arguments and a snapshot so a replacement cannot mix editions. Avoid a
permanent text cache. Render one bounded raster and reuse the existing
tile viewer. Magnification past that resolution trades sharpness for size.
Page text in a separate selectable view avoids guessing glyph positions
from a different extraction engine.

## Decision for distribution

Use PDFium in a short-lived copy of Longhand for each request. A single
engine supplies rasterization, text and internal destinations across
Linux (glibc), Windows and macOS. This also leaves character coordinates
available for future highlights. No system PDF utilities or network lookup
are needed. The Typst export feature remains independent.

The binary inventory in `vendor/pdfium/LONGHAND.md` pins six upstream
archives. Verify SHA-256 at build time, then embed only the selected
library and notices. Use a fresh private directory for each request.
The worker loads the library from its own embedded bytes by absolute path.
The parent cleans up after exit, including on cancellation and timeouts.
This costs a library write per request. Temporary directories must allow
loading shared libraries. Check signing and library validation on packaged
macOS builds.

The parent bounds wall time and response size everywhere. Unix adds CPU
and file size limits. Linux adds an address space cap. A separate process
contains crashes but has the user's filesystem permissions. Keep the
engine current. Do not open links or run document actions. Leave file
details available on unsupported platforms or if loading fails.

## Verification

On Linux x86-64 the built Longhand worker rendered page two of the pigz
manual to 1583 × 2048 RGBA pixels, extracted its text and found the first
Embree outline destinations on page seven. Extracted words can still
contain extra spaces. The headless reader test uses a generated two-page
PDF and runs the worker through the test executable. All six upstream
archive hashes and native library architectures were checked. Runtime
checks on Windows, macOS and ARM64 still need native builds.
