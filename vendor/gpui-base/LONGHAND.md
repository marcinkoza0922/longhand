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
command acts on. The text input only draws a bar. Milestone 4 moved the
prose editor to the code-editor mode (`EditorState`) for its overview
ruler and spacers, which needed inline tokens there and a few small hooks
(see `docs/design.md` §5 and `docs/spikes/prose-editor.md`).

## Changes

Each is marked with a `// longhand:` comment.

1. **Block caret.** `CursorShape { Bar, Block }`, exported from
   `input`, and `InputBaseState::set_cursor_shape` / `cursor_shape`. A block
   caret is as wide as the character after the cursor (half a line height
   at the end of a line) and drawn at 45% opacity so the character stays
   readable. Only the active caret becomes a block, and never during IME
   composition. Files: `src/input/base/cursor.rs`, `src/input/mod.rs`,
   `src/input/base/state.rs`, `src/input/base/element.rs`.
2. **Inline tokens in the code editor.** Upstream refuses tokens when
   `M::CODE_EDITOR` (`check_token_mode`, `install_tokens`) and implements the
   token API (`set_tokens`, `tokens`, `content`, `replace_with_token`, …) only
   for the single-line input and the textarea. Both checks are gone and the
   API is implemented for `EditorMode` too. The token layout path was
   already mode-agnostic (it handles soft wrap and spacers); with folding
   off, nothing else needed changing. File: `src/input/base/inline_tokens.rs`.
3. **A token renderer on the state.** `InputBaseState::set_token_renderer`
   sets the element every token renders as, and wins over the one a styled
   control installs on each render. The styled `Editor` (gpui-component)
   has no `.token()` like `Textarea`, and installs the default chip
   renderer every frame, so this is how a code editor gets its own token
   look without vendoring gpui-component too. File:
   `src/input/base/token_presentation.rs`.
4. **Turning the active-line band off.** `EditorState::active_line(false)`
   (a field on `LayoutMode::CodeEditor`). In a prose editor a line is a
   whole paragraph, so the band would light up the paragraph. Files:
   `src/input/base/mode.rs`, `src/input/base/state.rs`,
   `src/input/base/element.rs`.
5. **Overview ruler hit testing.** The ruler remembers its painted marks,
   each across the whole track with the first byte offset of the
   decorations it shows: `InputBaseState::overview_ruler_marks` and
   `overview_ruler_mark_at(position, slop)`. Longhand catches a click on a
   tick (in a capture-phase mouse-down listener, before the scrollbar) and
   moves the cursor there. Files: `src/input/base/element.rs`
   (`OverviewRulerRows::hits`, `layout_overview_ruler`),
   `src/input/base/state.rs`.
6. **Undo steps a host can follow.** Each undo step has an id:
   `InputBaseState::last_undo_step` gives the newest one's, and
   `InputHistoryEvent { step, undo }` is emitted when a step is undone or
   redone (after the change it replayed). `push_undo_marker` adds a step
   that changes no text, which undo and redo reach in order and replay as
   nothing (no `Change` is emitted for it). Longhand ties annotation
   statuses to them: undoing an applied suggestion opens it again, and
   rejects and resolves are undo steps. Files:
   `src/input/base/undo_manager.rs`, `src/input/base/state.rs`.
7. **What was typed.** `InputTypedEvent { text }` is emitted by a code
   editor after a change made by typing (keys, an IME commit), never by a
   paste, undo or redo, or a programmatic edit: from the mode's
   `on_text_typed` hook, which upstream uses only for completion triggers.
   Longhand's typographic autocorrect acts on it. Files:
   `src/input/editor/mod.rs`, `src/input/base/state.rs`.
8. **Revealing the cursor with its surrounding lines.**
   `InputBaseState::reveal_cursor` scrolls the active cursor into view
   keeping `cursor_surrounding_lines` clear, as a vertical move does; a
   programmatic move (`set_selected_range`, `set_selections`,
   `set_cursor_position`) reveals only minimally. Longhand's typewriter
   scrolling asks for more surrounding lines than fit (clamped to half the
   viewport) and reveals after every selection change. A wrapper around
   `scroll_to_with_padding`; nothing in the row ↔ y mapping changed. File:
   `src/input/base/state.rs`.

## Upstream

Not yet proposed upstream. A cursor-shape option would help any modal
editor built on GPUI Kit; worth an issue once the API has settled here.
The same goes for tokens in the code editor (with a `token()` builder on the
styled `Editor`, which would make change 3 unnecessary), an active-line
switch, clickable overview-ruler marks and undo-step ids, a typed-text
event and a public cursor reveal.
