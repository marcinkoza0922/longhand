# Longhand changes to 0.3.0

Longhand needs to suggest the starting folder for Open project. The upstream
picker only accepts a starting folder for saving files.

- GPUI exposes an optional directory on `PathPromptOptions`.
- The Linux backend passes it to the desktop portal as `current_folder`.

[Upstream request](https://github.com/zed-industries/gpui/issues/1031)
