# PDFium for the reference reader

Unmodified non-V8 archives from
[bblanchon/pdfium-binaries, chromium/8230](https://github.com/bblanchon/pdfium-binaries/releases/tag/chromium/8230).
Each contains its own LICENSE and third-party licenses. SHA256SUMS pins
the published release digests. The build script checks the target archive
and includes its library and notices. Print them with
`longhand --pdfium-licenses`.

Keep the binding and binaries compatible. When updating, check upstream
security fixes, use one build for all six targets, compare the hashes to
the release manifest and check the library paths and licenses. Update
the Rust binding feature if the public API changed. Run the reader tests
on each platform and check a packaged build with text, outlines and scans.
The embedded library is updated by shipping a new Longhand executable.
