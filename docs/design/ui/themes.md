# Themes

- Themes are TOML files. Longhand has its own default light and dark themes.
- **Bundled themes.** The color themes that **kitty**, **Ghostty** and
  **Helix** all ship are bundled (48 of them), converted to Longhand
  themes, and can be picked by name from a fuzzy theme picker with live
  preview. Being in all three is the measure of a well-known theme;
  together the three have some 1,900, most of them obscure.
  - Helix themes map Helix scopes (`ui.background`, `ui.selection`,
    `ui.statusline`, `markup.italic`, `diagnostic.error`, …) to Longhand UI
    tokens.
  - kitty and Ghostty themes are terminal palettes: background, foreground,
    cursor, selection and the 16 ANSI colors. Longhand derives its UI tokens
    from them (panels and borders by mixing background and foreground; accents
    and the semantic palette from the ANSI colors).
  - The conversion runs at **build time** from pinned snapshots of the
    upstream theme sets. The generated themes are embedded in the binary, so
    nothing is fetched at runtime.
  - Each theme keeps its upstream name, author and license, shown with the
    collection it was taken from in an "About themes" page. Themes whose license doesn't allow
    redistribution are left out.
  - Each is taken from Helix, whose version carries the most UI detail, or
    from kitty, then Ghostty, where Helix's can't be bundled.
- **User themes**: Helix, kitty (`.conf`) and Ghostty theme files can also be
  imported by the user with the same conversion.
- **Prose typography** (font, size, line height, measure) is configured
  separately from the color theme.
- **The semantic palette** (thread colors, entity types, knowledge states) is
  a separate, colorblind-safe palette that every theme adjusts for contrast.
  Information is never conveyed by color alone.

## Page appearance

`[prose] page` is `"theme"` by default. The other choices are `"white"`,
`"sepia"` and `"dark"`. Each fixed page brings its own ink, selection,
caret, marks and document palette. The desk and controls keep the app
theme. Page changes restyle open prose, including Continuous draft,
without editing the manuscript. Reading mode keeps its separate preferences.

The [picker](../improvements/custom-colors/README.md) saves eight permanent
slots, `palette-0` to `palette-7`, in the order Ink, Wine, Violet, Forest,
Gold, Mint, Sky, Rose. Keep each identity across pages. The writing page
selects the shades. When following the theme, use its optional explicit
`[document]` palette first. Otherwise look up the actual page color in
the hand-picked sets covering fixed pages and all bundled themes.
Only generate shades by adjusting contrast when neither source provides
a palette. Check authored text against paper and fills against ordinary
ink at 4.5:1 and check the separation of swatches in each row. On
a built-in fill, adjust automatic ink for contrast as needed. Private
highlights use the lighter shades from each pair as translucent tints
(background shades on light pages and text shades on dark pages).

Themes can specify both arrays in slot order. For example, on white paper

```toml
[document]
text = ["#244989", "#933354", "#7846A8", "#386B23", "#885900", "#006C58", "#00668B", "#B22454"]
background = ["#B6C6F4", "#E79196", "#D9B9FA", "#B5DB98", "#FFDF75", "#86D9B2", "#93CEFF", "#FFA6BD"]
```

## In the app (milestone 7)

- **`crates/longhand-theme`** (no GUI dependencies) holds the theme
  format, the Helix, kitty and Ghostty converters, the color math and the
  semantic palette. The app uses it, and so does the app's `build.rs`,
  which converts the bundled snapshots and embeds the result.
- **Format.** A Longhand theme sets a small set of base tokens; the rest of
  GPUI Kit's theme colors are derived from them, and any GPUI Kit color key
  can also be set directly to override what is derived:

  ```toml
  name = "Gruvbox Dark"
  mode = "dark"                  # light | dark
  author = "…"
  license = "MIT"
  source = "helix:gruvbox"       # collection:name; absent for hand-written themes

  [colors]                       # base tokens
  background = "#282828"
  foreground = "#ebdbb2"
  # muted, border, panel, accent, selection, cursor, status_bar,
  # page, desk, page_border (milestone 13, page-and-panels.md),
  # info, success, warning, danger,
  # red, green, yellow, blue, magenta, cyan (and bright_*)

  [overrides]                    # GPUI Kit theme keys, as in its JSON themes
  # "tab_bar.background" = "#1d2021"

  [semantic]                     # optional; derived when absent
  # thread-1 … thread-8, manuscript, codex
  ```

- **Defaults.** Longhand Light and Longhand Dark are hand-written. With no
  theme set, Longhand follows the system's light or dark appearance.
  `config.toml`:

  ```toml
  [theme]
  name = "Gruvbox Dark"   # one theme, always; or:
  light = "Longhand Light"
  dark = "Longhand Dark"  # follow the system with these two
  ```

- **The snapshot** of the bundled themes lives in
  `crates/longhand-theme/upstream/`, a directory for each collection that
  any are taken from (so far only `helix/`): theme files, the ones they
  inherit from, and license files. `upstream/SOURCES.toml` names each
  repository, the commit taken and the themes bundled from it. `cargo
  xtask themes update` picks the themes again and rewrites all of it.
- **Licenses.** Each theme's license is taken from its file's header
  (kitty), its collection's per-theme credits, or its collection's license.
  A theme that no collection's version of can be bundled is left out, and
  listed with the reasons in `upstream/EXCLUDED.md`.
- **The same theme** in two collections is matched on the file name,
  lowercased, without punctuation or a trailing "theme". Those that go by
  different names (Helix's `gruvbox` is Ghostty's "Gruvbox Dark") are
  listed in `RENAMED` in `crates/longhand-theme/src/bundle/shared.rs`; the
  update fails if a collection no longer has one.
- **Terminal palettes** (kitty, Ghostty): panels are a little darker than
  the background ([Page and panels](page-and-panels.md#colors)), borders
  mix it about 12% toward the foreground and muted text about 55%; the accent is the ANSI blue, or the cursor color if it's distinct;
  the selection is the palette's own or the background mixed 30% toward
  the accent; info, success, warning and danger are the ANSI blue, green,
  yellow and red.
- **The semantic palette** starts from Okabe–Ito (colorblind-safe), eight
  slots `thread-1` … `thread-8`. Each theme shifts their lightness (in
  OKLCH) until each has at least 3:1 contrast with the page. Thread
  colors and knowledge states use it; knowledge states
  keep their icons. Two more slots, `manuscript` and `codex`, color those
  sections in the binder: the palette's blue and reddish purple, shifted to
  4.5:1 with the panel, as they are text ([Sections](../sections/README.md#the-binder)).
- **Theme picker** ("Choose theme…": `Ctrl+K Ctrl+T`; `leader T`): Follow system clears the saved name and restores appearance-based selection. The list includes every
  theme, bundled and user, with its mode and author, and "Your themes" on the
  writer's own, filtered as you type. The collection isn't shown: these
  are common themes, not Helix's. Moving through the list previews the theme live; Enter
  keeps it and writes `[theme] name` to `config.toml`; Escape restores
  the one before.
- **User themes.** "Import theme…" asks for a file (Helix `.toml`, kitty
  `.conf`, Ghostty), detects the format, converts it, writes it to
  `~/.config/longhand/themes/<slug>.toml` and applies it. Longhand theme
  files put there by hand load too; a user theme with a bundled theme's
  name wins. A file that can't be read is reported and skipped.
- **About themes** is a page of the manual, generated by `build.rs`:
  every bundled theme with its collection, author, license and upstream,
  and the ones in all three collections that are left out, with the reason.
- **Prose typography** in `config.toml`, separate from the theme:

  ```toml
  [prose]
  font = "Source Serif 4"    # bundled default
  size = 17                  # px
  line_height = 1.6
  # measure = 70             # optional fixed length in characters
  paragraph_spacing = 0.5    # rows, between paragraphs (../editor/README.md)
  ```

- Settled while building it:
  - **Where Ghostty's themes come from.** Ghostty keeps none of its own:
    its `build.zig.zon` pins a release tarball of
    [iTerm2-Color-Schemes](https://github.com/mbadolato/iTerm2-Color-Schemes)
    (`iterm2_themes`), whose `ghostty/` directory is what Ghostty ships.
    The update reads the release tag Ghostty pins (checked: the
    tarball's files are the same as `ghostty/` at that tag), and
    `SOURCES.toml` records the Ghostty commit it was read from.
  - **Licenses, per collection** (`crates/longhand-theme/src/license.rs`):
    - *Helix* (repository MPL-2.0): a theme's own `# License:` comment,
      else a file in `runtime/themes/licenses/` named after it, else
      MPL-2.0. A few themes ported from GPL sources say so only
      upstream; those are recorded by hand after reading their sources
      (Modus, Kaolin, Naysayer, Emacs: GPL-3.0).
    - *kitty* (kitty-themes, GPL-3.0): a theme's `## license:` header,
      else the repository's GPL-3.0. 190 files have no header.
    - *Ghostty*: iTerm2-Color-Schemes is MIT as a collection, but its
      `licenses.yml` records research into each theme's own license;
      what it marks `unknown` or `nonfree` isn't taken from there. A theme
      it marks nonfree (Monokai Pro) isn't taken from the others either.
  - **Copyleft themes aren't bundled.** Compiled into the binary, a
    GPL, LGPL, AGPL or CC-BY-SA theme would put Longhand (Apache-2.0)
    under its terms, so those are left out like unlicensed ones.
    MPL-2.0 is file-level and its source ships in the repository, so
    Helix's themes are in.
    Anyone can still import a copyleft theme for themselves.
  - **Only what all three have** (December 2026). At first every theme
    that could be was bundled, 888 of them: too many to choose from, and
    most unknown to anyone. Of the 53 in all three, 48 are bundled, all
    from Helix; no collection has a version of the four Modus themes or
    Zenburn that is known not to be GPL. "In two of the three" would have been 326 by name.
  - **Names from the other collections** still find a bundled theme:
    `[theme] name = "Gruvbox Dark"` is Helix's "Gruvbox". A configured
    theme that is no longer bundled is reported like any unknown name.
  - **Legibility is enforced, not trusted.** Derivation keeps text at
    4.5:1, muted text at 4:1 and the accent at 3:1 against the page, the
    desk, the panels and the status bar, and selected text at 2.5:1 against the selection
    (trying smaller mixes toward the accent when a theme's own selection
    is too strong). What lights up under the pointer (menus, buttons, list
    rows) is mixed from the page or the panel, whichever is nearer the text,
    so it shows on both. A test checks every bundled theme.
  - **What derivation leaves to GPUI Kit.** Button variants
    (`button.primary.*` etc.) unless overridden; GPUI Kit derives them
    from the base colors. `chart.1`–`chart.5` are the semantic palette's
    first five slots.
  - **The semantic palette.** Okabe–Ito's black is `thread-8`; dark
    themes lighten it to a gray. Knowledge states: Suspects `thread-7`
    (yellow), Knows `thread-3` (green), Believes falsely `thread-2`
    (vermilion), Forgot `thread-4` (pink); Unaware is muted text.
    `theme::semantic_color("thread-N")` gives a thread color.
  - **Picker.** Select and mark the current theme in place. Keep the list
    in the same order across changes. Typing previews the
    top match, as moving does. Closing the picker any way but Enter
    restores the theme from before.
  - **Names.** `[theme]` names match exactly, else ignoring case and
    punctuation (`gruvbox_dark_hard` finds "Gruvbox Dark Hard"). An
    unknown name is reported in the status bar and Longhand's own theme
    for the appearance is used.
  - **The themes directory** (`$XDG_CONFIG_HOME/longhand/themes/`)
    holds Longhand theme files only; a Helix, kitty or Ghostty file put
    there is reported as needing "Import theme…". Import writes the
    converted theme with a comment naming the file it came from; a
    Helix theme's `inherits` is looked up beside the file, then among
    the bundled Helix themes; one that isn't found is reported. "Reload keymaps"
    reads the themes directory again too.
  - **Measure.** Characters are measured as the average advance of a
    sample of English prose (letters, spaces, punctuation) in the prose
    font at the prose size, as GPUI's text system shapes it. The column
    holds `measure` of those plus the editor's padding. Omitting the key
    selects [automatic width](page-and-panels.md#the-page). Entity sheets use
    the same width; record sheets are 820 px, for a fact's rows. `[prose] font` wins over the
    `LONGHAND_PROSE_FONT` variable, which wins over the bundled default.
    `system-serif` tries installed serif families in order, falling back
    to the bundled face. Size is clamped to 8–72 px, line height to 1–3, measure to
    20–200.
  - **Bundled font** (milestone 22). The four static faces of
    [Adobe Source Serif 4](https://github.com/adobe-fonts/source-serif/tree/release/TTF)
    are loaded at startup. The SIL Open Font License 1.1 is named in
    About and kept beside the files in `crates/longhand/fonts/`.
  - `cargo xtask shot --theme NAME` (repeatable) screenshots in a theme,
    through a private `XDG_CONFIG_HOME`.
