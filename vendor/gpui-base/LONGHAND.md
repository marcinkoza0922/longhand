# gpui-base (vendored)

- Upstream: [gpui-kit](https://github.com/longbridge/gpui-kit), crate
  `crates/base`, published as `gpui-base` **0.13.0** (git
  `24bbe05a8345e463355792e6d070f2269aec2e7a`, from `.cargo_vcs_info.json`).
- Copied unmodified from crates.io; the workspace uses it through
  `[patch.crates-io]` in the root `Cargo.toml`.
- License: Apache-2.0 (`LICENSE-APACHE`).

## Why

Milestone 2's modal keymaps (Helix and Vim) need a block caret in normal
mode, so the writer can see which mode they are in and which character a
command acts on. The text input only draws a bar. Milestone 4 needs the
vendored copy too (inline tokens in editor mode; see `docs/design.md` §5).

## Changes

Each is marked with a `// longhand:` comment.

1. **Block caret.** `CursorShape { Bar, Block }`, exported from
   `input`, and `InputBaseState::set_cursor_shape` / `cursor_shape`. A block
   caret is as wide as the character after the cursor (half a line height
   at the end of a line) and drawn at 45% opacity so the character stays
   readable. Only the active caret becomes a block, and never during IME
   composition. Files: `src/input/base/cursor.rs`, `src/input/mod.rs`,
   `src/input/base/state.rs`, `src/input/base/element.rs`.

## Upstream

Not yet proposed upstream. A cursor-shape option would help any modal
editor built on GPUI Kit; worth an issue once the API has settled here.
