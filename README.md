# Longhand

A desktop application for writing novels, built in Rust on
[GPUI Kit](https://github.com/longbridge/gpui-kit).

Longhand keeps a novel as a folder of plain files: scenes in Markdown with
YAML frontmatter, and the story bible, timeline and outline in TOML and
Markdown. You can read, edit, diff and version the files with any tool.
It is meant to work with AI agents: an agent can build and maintain the story
bible (characters, timelines, who knows what and when), and can suggest
changes to the prose, but never edits it directly.

**Status:** early development. Milestone 0 is done: you can create and open a
project, browse it in the binder, and write and autosave scenes. See
[`docs/design.md`](docs/design.md) for the design and roadmap.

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
| `docs/design.md` | Design document. |
| `docs/spikes/` | Technical investigations. |

## License

[Apache-2.0](LICENSE)
