# Spike: can GPUI Kit's editor be Longhand's prose editor?

Milestone 0, 2026-12-13. GPUI Kit 0.13.0 (`gpui-base`/`gpui-component` 0.13.0,
`gpui-pre` 0.3.16).

## Verdict

**Use GPUI Kit's `EditorState` for now; don't write our own editor yet.**

It handles the Source view and a basic Preview today, and it has the hooks
milestones 1–4 need: decorations, spellcheck, edit events and search. The one
real gap is **hiding text**, which a true live preview and the rendered view
both need. [Section 3](hiding-markers.md) lists three ways to close it. None of them needs a custom
editor up front.

## What was tested

`crates/longhand/src/editor.rs` sets `EditorState` up for prose:
- soft wrap, no line numbers;
- a proportional serif font at 17 px with 1.6 line height;
- a 720 px centered column;
- Markdown styling from `longhand_core::markdown::spans` through a
  `TextDecorationCollection`.

It was run against a sample project with an 8,100-word scene. The screenshots
were taken on KDE Wayland.

## Parts

- [Findings](findings.md): what works in GPUI Kit's editor for prose, the problems found, and what wasn't verified.
- [The gap: hiding markers](hiding-markers.md): the options for hiding Markdown markers, how milestone 1 settled it, and modal editing (milestone 2).
- [Milestone 4](milestone-4.md): the code-editor mode, gutter, overview ruler and spacing.
- [Milestone 7](milestone-7.md): paragraph spacing, with rows of different heights.

## Gotchas

- `#[gpui::test]` expands to a plain `#[test]`. With `use gpui_kit::*` in
  scope, that `test` resolves back to GPUI's macro and recursion explodes.
  Test modules must import explicitly.
- The macro refers to a crate named `gpui`, so the app has a dev-dependency
  `gpui = { package = "gpui-pre", … }`, pinned to the version gpui-kit uses.
- `gpui_kit::open_window` returns a `Task`; `.detach()` it.
