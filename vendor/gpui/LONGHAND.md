# Longhand changes to 0.3.0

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
