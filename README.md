# Longhand

A desktop application for writing novels, built in Rust on
[GPUI Kit](https://github.com/longbridge/gpui-kit).

Longhand stores each scene as HTML in a folder of plain files. The Codex
(the story bible), timeline, notes and outline use Markdown, plain text and
TOML. You can read, edit, diff and version the files with any tool.
It is meant to work with AI agents: an agent can build and maintain the story
bible (characters, timelines, who knows what and when), and can suggest
changes to the prose, but never edits it directly.

Longhand opens single novels in format 4 and [series](docs/design/improvements/multiple-manuscripts.md)
in format 5. Books in a series share a Codex, story timeline and history.
Use **Project settings › Structure** to start a series. Saving
[draft formatting](docs/design/improvements/draft-formatting.md) upgrades
either kind of project to format 6. Saving [chapter and scene templates](docs/design/improvements/chapter-and-scene-templates.md)
or explicit assignments uses format 7. Saving [custom manuscript fields](docs/design/improvements/manuscript-fields.md)
uses format 8. Earlier versions cannot open a project once it uses a newer format.
Write directly on the formatted page with Standard, Helix or Vim
bindings. Scenes autosave and the project is committed to Git automatically.
Import and export manuscripts in DOCX and ODT. Design [print editions](docs/design/improvements/book-layout.md)
and preview the finished PDF in Export.
See [`docs/design/`](docs/design/README.md) for the design and roadmap.

### Keys (Standard keymap)

| Key | Action |
|---|---|
| `Ctrl+N` / `Ctrl+Alt+N` | New scene (after the selected one) / new chapter |
| `Ctrl+I` / `Ctrl+B` | Italic / bold |
| `Ctrl+Shift+Enter` / `Ctrl+Alt+Q` | Scene break / block quote |
| `F2` / `Shift+F2` | Rename / change the ID of the selected scene or chapter |
| `Alt+Up` / `Alt+Down` (binder) | Move the selected scene or chapter |
| `Delete` (binder) | Delete the selected scene or chapter (asks first) |
| `Ctrl+S` / `Ctrl+Alt+S` | Save now / checkpoint (commit with a message) |
| `Ctrl+1` / `Ctrl+2` | Focus binder / editor |
| `Ctrl+Alt+B` | Show or hide the binder |

## Building

Requires a recent stable Rust toolchain. On Linux you also need the usual GPUI
system libraries (Wayland/X11, xkbcommon, fontconfig, freetype, Vulkan).

```sh
cargo run -p longhand -- path/to/project    # open a project
cargo run -p longhand                       # welcome screen: new or open
cargo nextest run                           # tests (cargo-nextest)
```

## Layout

| Path | Contents |
|---|---|
| `crates/longhand-core` | Project model and file formats. No GUI dependencies. |
| `crates/longhand` | The desktop app. |
| `docs/design/` | Design documents, starting at its `README.md`. |
| `docs/spikes/` | Technical investigations. |

## License

[Apache-2.0](LICENSE)
