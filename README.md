<p align="center">
  <img src="crates/longhand/assets/longhand-desktop.svg" width="72" height="72" alt="Longhand icon" />
</p>

<h1 align="center">Longhand</h1>

<p align="center">
  <strong>Write your novel with your story world close at hand.</strong><br />
  A native desktop writing app for novelists—with plain-text files you own, automatic history, story continuity tools, and optional AI assistance that never touches your prose directly.
</p>

---

Longhand is a desktop application for drafting, organizing, and revising novels (and multi-book series), built in Rust on [GPUI Kit](https://github.com/longbridge/gpui-kit).

Keep a character's notes beside your scene, trace a subplot across chapters, check what your reader knows before giving away a secret, and revisit an earlier draft without hunting through folders of copies. Everything lives in an ordinary folder on your computer, saved in open formats you can read and edit anywhere.

> **Project status:** Longhand is [preparing for its first public release](docs/design/roadmap.md). Linux is the primary platform right now, and prebuilt downloads aren't published yet—you can [build it from source](#getting-started) and try the built-in sample novel, *Harbour*, in a few minutes.

---

## Why Longhand?

- **Your files are the book.** Every scene is a clean HTML file; Codex entries and notes are Markdown; structure and metadata are TOML. Nothing important is locked inside a proprietary database.
- **Automatic history, zero ceremony.** Every project is a local Git repository. Longhand autosaves as you type, commits your work automatically, and lets you name snapshots, compare drafts, and restore earlier passages—no Git knowledge required.
- **Your story world beside the draft.** Open a character entry, corkboard, outline, or style sheet side by side with your scene.
- **Agents assist, you decide.** AI support is completely optional. Connect an agent over Longhand's built-in MCP server to help maintain the Codex, check continuity, or suggest edits—its tools keep your manuscript read-only, and every change waits for your approval.
- **Keyboard-first, your way.** Write with **Standard**, **Helix**, or **Vim** key bindings, customize any shortcut, or use the menus and formatting toolbar.

---

## What you can do

### Draft on a clean page

- **Distraction-free writing:** Write directly on a formatted page with optional Markdown shortcuts (`*italic*`, `**bold**`, block quotes, scene breaks, headings, footnotes), reusable draft styles, typographic autocorrect, and inline images.
- **Room to focus:** Toggle **Hide all marks** for a clean page, step into **Focus mode** or **Typewriter scrolling**, customize your prose typography, and pick from **Longhand Light**, **Longhand Dark**, or bundled and imported themes.
- **Flexible reading and editing:** Edit one scene at a time, scroll and edit consecutive scenes together in **Continuous draft**, switch to **Reading mode**, or open any two documents side by side.
- **Offline language tools:** Built-in spelling and grammar checking powered by [Harper](https://writewithharper.com/), plus your own local editorial rules and prose statistics.

### Plan a novel—or a whole series

- **Flexible binder:** Organize parts, chapters, scenes, **Notes**, and **Research** with drag and drop, scene templates, and custom planning fields.
- **Big-picture views:** Step back to the **Corkboard** or **Outline**, filter scenes by status, POV, or thread, and split or merge scenes as the draft evolves.
- **Series support:** Keep multiple books in one project so they share a Codex and story timeline while maintaining their own chapters, word counts, and export settings.
- **Goals and momentum:** Track daily writing and revision goals, writing sessions, and progress over time in **Progress**.

### Keep your story world straight

- **The Codex:** Your novel's story bible—characters, places, items, factions, events, and any custom types or fields you define. Names mentioned in your prose automatically link back to their entries.
- **Timeline:** Compare chronological story order against reading order, including custom calendars for secondary worlds.
- **Knowledge Matrix:** Track what each character—and the reader—knows or suspects, scene by scene.
- **Threads:** Follow subplots across chapters, or view them to scale along story time.
- **Findings:** Log plot holes, contradictions, and loose ends anchored directly to passages in your draft.

### Revise with confidence

- **Scene cuts:** Save trimmed passages and alternate versions right beside the scene so you can compare them or bring them back later.
- **Revision passes and annotations:** Leave comments, suggestions, and revision marks, and work through everything in **Scene review** and **Project review**.
- **Returned drafts:** Use **Compare Returned Draft…** to bring in a beta reader's or editor's marked-up Word (DOCX) file, compare it against the copy you sent and your current text, and pull their comments and edits straight into review.
- **Snapshots and sync:** Name important drafts in **History** or **Export**, compare any two versions, or connect a Git remote to sync between computers with built-in fetch and merge.

### Import and export

- **Bring existing work in:** Import Scrivener projects, or Word (DOCX), OpenDocument (ODT), Markdown, and plain text files with a chapter/scene split preview before creating the project.
- **Send your book out:** Export to **Word (DOCX)** and **OpenDocument (ODT)** (Standard Manuscript Format or draft styling), **EPUB 3**, **Markdown**, and **PDF** (with interactive print book layout, spreads, and live preview via [Typst](https://typst.app/)).
- **Submissions and backups:** Export samples by chapter range or word limit, keep a record of what you sent alongside a project snapshot, or bundle an entire project into a single `.longhand.zip` archive.

---

## Optional AI agent support

You don't need an AI agent to use Longhand—everything in the app can be created and maintained by hand.

If you do want an assistant to read your manuscript, keep the Codex up to date, verify timeline continuity, spot contradictions, or run editorial checks, choose **Open agent** from the status bar (or **Story › Editorial**). Longhand can prepare project settings and skills for **Claude Code**, **Codex**, **Antigravity**, **Hermes**, **Pi**, **OpenCode**, or a custom tool using its built-in MCP server (`longhand mcp`).

- **Your prose stays yours.** Longhand's MCP tools keep manuscript prose read-only; agents leave comments and suggestions for you to apply or reject.
- **You review every change.** Edits to entries or story details you wrote or reviewed arrive as **proposals** in **Project review**.
- **Full accountability.** Agent work is committed to project history under the agent's name, so you can inspect diffs or undo an agent task in one step.

See the [Agents chapter](crates/longhand/manual/agents.md) of the manual for details.

---

## Getting started

### Prerequisites

- A recent stable [Rust](https://www.rust-lang.org/tools/install) toolchain.
- **On Linux:** the desktop and graphics libraries required by GPUI—Wayland and/or X11, `xkbcommon`, `fontconfig`, `freetype`, and Vulkan drivers.
- The desktop build embeds PDFium for reading PDFs on Linux (glibc), Windows and macOS on x86-64 and ARM64. Run `longhand --pdfium-licenses` for the bundled notices. PDF export works independently.
- Optional local OCR for scanned PDF pages uses Tesseract with English language data. Make `tesseract` available on PATH.

### Build and run

```sh
git clone https://github.com/marcinkoza0922/longhand.git
cd longhand
cargo run --release -p longhand
```

> **Tip:** PDF export compiles Typst, which adds to the initial build time. If you want a faster build without PDF export, run:
> ```sh
> cargo run --release -p longhand --no-default-features
> ```

You can also open a `.longhand` project folder, its `longhand.toml` file, or a `.longhand.zip` archive directly from the command line.

```sh
cargo run --release -p longhand -- path/to/MyNovel.longhand
```

### Build and run with playback

On Linux, build the editor and matching recording player together. Use
`run` to launch the editor or `build` to leave both binaries in
`target/release`. Omit `--release` for `target/debug`. Both commands accept
`--no-default-features` to omit PDF export.

```sh
cargo xtask run --release
cargo xtask run --release -- path/to/MyNovel.longhand
cargo xtask build --release
```

Install the GStreamer 1.22 or newer core and base development packages
and the PulseAudio client development package (`pulseaudio-libs-devel`
on Fedora). If system pkg-config cannot find GStreamer, the player build
can use an installed Freedesktop Flatpak SDK. Explicit pkg-config paths
take precedence. The runtime libraries and plugins still need to be
installed on the host. On other platforms these commands build the editor alone.

See [Linux playback setup](crates/longhand/manual/files.md#linux-playback-setup)
for the runtime packages. Run `target/release/longhand-player --check`
to check the installed GStreamer elements. See the [playback checks](docs/spikes/media-playback.md#editor-integration-test)
for isolated transport and output timing tests.

For a Fedora-compatible RPM, package the helper built on the target
distribution. The package installs alongside an editor in `/usr/bin`.

```sh
mkdir -p target/rpm/SOURCES
cp target/release/longhand-player LICENSE target/rpm/SOURCES/
rpmbuild -bb --define "_topdir $PWD/target/rpm" playback/longhand-player.spec
```

For desktop and project folder icons, build a release binary and run

```sh
./target/release/longhand install-desktop
```

On Linux this adds the Longhand launcher and registers `.longhand.zip` and
`longhand.toml` for double-clicking. Open a project in Longhand to give its
folder a quill icon in KDE Dolphin or GNOME Files. The [desktop setup
guide](crates/longhand/manual/export.md#opening-archives-with-a-double-click)
also covers Windows and macOS.

### Try the sample novel

Not ready to start a blank book? On the welcome screen (or under the **Help** menu), choose **Open the sample novel** to open *Harbour*—five scenes with characters, locations, a custom calendar, timeline, plot threads, facts, findings, comments, and writing sessions. Edit and experiment freely; you can start fresh anytime with **Reset sample novel…** from the command palette.

---

## User manual

Longhand includes a full, searchable user manual right inside the app—open it from the **Help** menu or press `F1` to jump to help for whatever panel you're in. Shortcuts shown in the in-app manual automatically match your chosen keymap.

You can also read the manual chapters directly here on GitHub:

- [Getting started](crates/longhand/manual/getting-started.md) — starting a project, the workspace, saving, and the sample novel
- [Writing](crates/longhand/manual/writing.md) — scenes, formatting, Markdown shortcuts, images, and finding text
- [Structure and the binder](crates/longhand/manual/structure.md) — chapters, templates, planning fields, and series
- [The Codex](crates/longhand/manual/codex.md) — entries, types, auto-linking, and renaming across a project
- [Events, facts, threads and views](crates/longhand/manual/story.md) — calendars, Timeline, Knowledge Matrix, Threads, and Findings
- [Planning and reading](crates/longhand/manual/planning.md) — Corkboard, Outline, Continuous draft, and Reading mode
- [Revision](crates/longhand/manual/revision.md) — Scene cuts and revision passes
- [Import and export](crates/longhand/manual/export.md) — DOCX, ODT, EPUB, PDF book layout, submissions, and returned drafts
- [Agents](crates/longhand/manual/agents.md) — connecting AI tools, editorial guidelines, and proposals
- [Keyboard](crates/longhand/manual/keyboard.md) — Standard, Helix, and Vim presets, pickers, and custom bindings
- [Files and version control](crates/longhand/manual/files.md) — project folder layout, History, snapshots, and remotes

---

## What a project looks like on disk

Longhand saves each novel in an ordinary folder of readable files. Move or copy the whole folder to keep everything together.

```text
MyNovel.longhand/
├── longhand.toml          # Project title, author, and settings
├── manuscript/
│   ├── structure.toml     # Reading order of folders and scenes
│   └── scenes/*.html      # One plain HTML file per scene
├── codex/
│   ├── types/*.toml       # Entry types and fields
│   ├── characters/*.md    # Codex entries (Markdown + frontmatter)
│   ├── calendars/*.toml   # Custom calendars
│   ├── events/*.md        # Story events
│   └── facts/*.toml       # Who knows what, and when
├── threads/*.toml         # Plot threads
├── findings/*.toml        # Story findings
├── annotations/*.jsonl    # Comments, suggestions, cuts, and marks
├── notes/                 # Free-form notes (Markdown or plain text)
├── research/              # Reference files and images
└── .git/                  # Automatic version history
```

---

## Developing and contributing

If you'd like to explore the codebase or contribute, start with [AGENTS.md](AGENTS.md) and the [behavioral specification](docs/spec/README.md).

### Useful commands

```sh
cargo nextest run --profile agent   # Run the test suite (requires cargo-nextest)
cargo xtask lint                    # Check file sizes, docs, and links
cargo lint-rs                       # Run clippy across all crates and targets
cargo xtask help                    # List development tools (screenshots, fuzzing, etc.)
```

### Repository layout

| Path | Contents |
|---|---|
| `crates/longhand` | The desktop application and in-app user manual (`crates/longhand/manual/`). |
| `crates/longhand-core` | Project model, file formats, import/export, search, and Git history. No GUI dependencies. |
| `crates/longhand-mcp` | `longhand mcp`, the MCP server for AI agents. No GUI dependencies. |
| `crates/longhand-pdf` | Typst-based PDF book and manuscript layout. |
| `crates/longhand-theme` | Theme format, semantic palette, and bundled theme conversion. |
| `crates/longhand-fuzz` | Fuzz targets for parsers, writers, and text commands. |
| `crates/xtask` | Workspace developer tools (`lint`, `shot`, `fuzz`, `themes`, etc.). |
| `docs/spec/` | Intended behavior, test cases and unresolved questions ([start here](docs/spec/README.md)). |
| `docs/design/` | Product rationale, plans and milestone history ([index](docs/design/README.md)). |
| `docs/spikes/` | Technical investigations ([index](docs/spikes/README.md)). |

---

## License

Longhand is licensed under the [Apache License 2.0](LICENSE).
