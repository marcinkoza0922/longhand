# Longhand changes to 0.3.0

Longhand needs to suggest the starting folder for Open project. The upstream
picker only accepts a starting folder for saving files.

- GPUI exposes an optional directory on `PathPromptOptions`.
- The Linux backend passes it to the desktop portal as `current_folder`.

[Upstream request](https://github.com/zed-industries/gpui/issues/1031)

- On Linux, `CursorStyle::Hidden` lets Longhand paint the highlighter
  pointer in the chosen pen color. X11 reuses the invisible cursor
  and Wayland clears the pointer surface until the style changes.
