# Risks

These need to be checked early, mostly as part of the milestone 0 spike.

1. **Prose editor.** Spike done in milestone 0; see
   [`docs/spikes/prose-editor/`](../spikes/prose-editor/README.md). GPUI Kit's
   Milestone 1 settled it: all three views use one GPUI Kit `TextareaState`,
   with hidden markers as inline tokens. Milestone 4 moved it to the
   code-editor mode (`EditorState`) for the overview ruler and spacers.
   `gpui-base` is vendored since milestone 2 (block caret, tokens in the code
   editor; `vendor/gpui-base/LONGHAND.md`). Milestone 7 added rows of
   different heights, for paragraph spacing ([Editor](editor/README.md#gutter-overview-ruler-and-spacing)).
2. **Git push.** Push runs the system `git` binary (see [Version control](version-control/README.md)). If `gix`'s own
   push support turns out to be mature enough, that could change later; it
   isn't needed for anything else.
3. **Lossy WebP encoding.** The `image` crate only writes lossless WebP.
   Lossy WebP needs libwebp, through the `webp` crate (a C dependency). If
   that's a problem, JPEG becomes the default.
4. **Re-anchoring annotations after edits made outside the app.** Fuzzy
   matching can't be perfect, so the orphaned-annotation UI has to be good,
   not an afterthought.
5. **Typst as a library.** It is a large dependency and its embedding API
   changes between versions. It could be put behind a cargo feature.
   *Milestone 8:* Typst 0.15 lives in its own crate, `longhand-pdf`, behind
   the app's `pdf` feature ([Export](import-export/export.md)). Its embedding API has broken at every
   minor release (0.13, 0.14, 0.15), so expect a small port every few
   months; the `World` is ours (about 150 lines), with no wrapper crate.
6. **Theme licenses.** The kitty, Ghostty and Helix theme sets are collections
   of themes by many authors, under several licenses. Redistribution needs to
   be checked per theme, and attribution kept, before they are bundled.
   *Milestone 7:* checked per theme from what each collection records
   (headers, Helix's license files, iTerm2-Color-Schemes' `licenses.yml`),
   plus by hand for a few Helix themes ported from GPL sources; what can't
   be established, and copyleft themes, are left out and listed
   ([Themes](ui/themes.md)). Since then only the themes all three
   collections have are bundled, which leaves 48 to answer for, not 888.
   Residual risk: the per-theme records are the collections'
   own, not legal review, and a theme's header can be wrong; a theme's
   name and author are kept in "About themes", and `cargo xtask themes
   update` redoes the check on every refresh.
7. **Harper coverage.** English only; rules tuned for fiction (dialogue,
   deliberate fragments) may need configuration, or a vendored fork.
