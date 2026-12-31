# Longhand changes to 0.3.0

The uniform list offers optional visible row placement and drawing ranges
in `src/elements/uniform_list.rs`. The binder tree uses these to clip a
branch and move siblings while the scroll extent tracks the final entries.

The binder exit uses `Window::paint_marker`, `previous_paint` and
`paint_previous` to translate a short-lived range of static drawing
commands without retaining the controls. The clip follows the moving edge.
Unsupported primitives fall back to an immediate exit.
Pane exits opt into `Window::previous_static_paint` to keep text and
chrome around images and surfaces whose resources can expire on close.

External file drags restore pointer input on entry, motion and release.
Otherwise a preceding keystroke suppresses hit testing for the drop even
when the destination already shows a highlight.

The corkboard and outline use paint-only scaling to keep pointer targets
and layout stable. GPUI adds `paint_scale` around a window point and a
reversible `hover_scale` around the element center. The scene scales
drawing primitives and clips before batching, and paths before tiling.
Native surfaces keep their own geometry.

Longhand needs to suggest the starting folder for Open project. The upstream
picker only accepts a starting folder for saving files.

- GPUI exposes an optional directory on `PathPromptOptions`.
- The Linux backend passes it to the desktop portal as `current_folder`.

[Upstream request](https://github.com/zed-industries/gpui/issues/1031)

- On Linux, `CursorStyle::Hidden` lets Longhand paint the highlighter
  pointer in the chosen pen color. X11 reuses the invisible cursor
  and Wayland clears the pointer surface until the style changes.
