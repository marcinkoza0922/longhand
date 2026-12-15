# Longhand

A desktop application for writing novels, built in Rust on
[GPUI Kit](https://github.com/longbridge/gpui-kit).

Longhand keeps a novel as a folder of plain files: scenes in Markdown with
YAML frontmatter, and the Codex (the story bible), timeline and outline in TOML and
Markdown. You can read, edit, diff and version the files with any tool.
It is meant to work with AI agents: an agent can build and maintain the story
bible (characters, timelines, who knows what and when), and can suggest
changes to the prose, but never edits it directly.

**Status:** early development. Milestones 0 and 1 are done: you can create and
open a project, write scenes in three editor views (source, live preview,
rendered), organize chapters and scenes in the binder, and follow live word
counts. Scenes autosave, and the project is committed to git automatically.
See [`docs/design/`](docs/design/README.md) for the design and roadmap.

### Keys (Standard keymap; Helix and Vim come in milestone 2)

| Key | Action |
|---|---|
| `Ctrl+N` / `Ctrl+Alt+N` | New scene (after the selected one) / new chapter |
| `Ctrl+E` | Switch editor view: Source → Live preview → Rendered |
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
