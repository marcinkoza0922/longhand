# Appearance
<!-- keywords: look and feel, customize, style -->

You can change Longhand's colors, the typeface and layout of your prose,
and how much of the window is on screen while you write.

## Panels
<!-- keywords: sidebar, layout, hide panels, show panels -->

The binder on the left, the inspector on the right and the bottom panel can
each be shown or hidden:

| Panel | Show or hide | Move the keyboard to it |
|---|---|---|
| Binder | {workspace::ToggleBinder} | {workspace::FocusBinder} |
| Inspector | {workspace::ToggleInspector} | {workspace::FocusInspector} |
| Bottom panel | {workspace::ToggleBottomPanel} | {workspace::FocusBottomPanel} |

{workspace::FocusEditor} returns to the editor. Drag the edge between two
panels to resize them. Longhand remembers which panels were shown for each
project.

<!-- m7: check against implementation -->
## Themes
<!-- keywords: colors, colour scheme, color scheme, dark mode, light mode, skin -->

Longhand comes with its own light and dark themes, **Longhand Light** and
**Longhand Dark**. Until you choose a theme, it follows your system:
light when the system is light, dark when it's dark.

To choose a theme, run **Choose theme…** ({picker::Themes}). The list has
every theme, with whether it's light or dark, the collection it comes from
and its author; type to filter it. As you move through the list, the window
changes to show each theme. Press `Enter` to keep the one you're on, or
`Escape` to go back to the theme you had. Your choice is saved in
`config.toml`.

Besides Longhand's own, the list has the well-known color themes: the ones
that **Helix**, **kitty** and **Ghostty** all come with, such as Gruvbox,
Dracula, Catppuccin, Nord, Solarized and Tokyo Night. They are built in, so
nothing is downloaded. Every theme keeps its name, author and license; see
[About themes](about-themes.md) for the full list. Any other theme from
those programs can be [imported](#importing-a-theme).

<!-- m7: check against implementation -->
### Following the system with your own pair
<!-- keywords: dark mode, light mode, automatic theme, system theme -->

To follow the system's light or dark appearance with themes of your own
choosing, set `light` and `dark` instead of `name` in `config.toml`:

```toml
[theme]
light = "Solarized Light"
dark = "Gruvbox"
```

With `name` set, that one theme is always used. See
[Configuration](configuration.md#configtoml).

<!-- m7: check against implementation -->
### Importing a theme
<!-- keywords: custom theme, helix theme -->

If you have a theme file from Helix (`.toml`), kitty (`.conf`) or Ghostty,
run **Import theme…** ({workspace::ImportTheme}) and pick the file.
Longhand works out which kind it is, converts it, saves it in
`~/.config/longhand/themes/`, and switches to it. If a Helix theme builds on
another (`inherits`) that Longhand doesn't have, put that theme's file in the
same folder first.

You can also put Longhand theme files in `~/.config/longhand/themes/`
yourself. A theme of yours with the same name as a built-in one replaces
it. A file that can't be read is reported and skipped.

<!-- m7: check against implementation -->
### Thread colors and other signals
<!-- keywords: palette, accessibility, color blind -->

Thread colors, revision passes and knowledge states use a separate set of
eight colors (`thread-1` … `thread-8`) chosen to be told apart by people
with color blindness. Every theme adjusts them so they stay readable on its
background. Longhand never relies on color alone: there is always an icon,
a word or a pattern too.

<!-- m7: check against implementation -->
## Prose typography
<!-- keywords: typeface, line height, line spacing, text width -->

How your prose looks in the editor is set apart from the theme, in the
`[prose]` section of `config.toml`:

```toml
[prose]
font = "Literata"          # a font family; default: your system's serif font
size = 17                  # in pixels
line_height = 1.6          # times the size
measure = 70               # line length, in characters
paragraph_spacing = 0.5    # space between paragraphs, in lines
```

- `measure` sets how wide the prose column is: about that many characters
  of the prose font fit on a line. The column stays centered as the window
  grows.
- `paragraph_spacing` is the height of the blank line between paragraphs in
  live preview and rendered views, as a fraction of a line. In the source
  view a blank line is always a full line. The blank line is still there:
  the cursor can stand on it.

See [The three views](writing.md#the-three-views).

<!-- m7: check against implementation -->
## Focus mode
<!-- keywords: distraction free, zen mode -->

Focus mode hides everything but your prose: the binder, the inspector, the
bottom panel, the status bar and the editor's header. The prose stays
centered, and the window goes fullscreen.

Toggle it with **Toggle focus mode** ({workspace::ToggleFocusMode}). The
same command brings back what was shown before. You can still show a panel
with its key while in focus mode. Longhand always starts outside focus
mode.

While in focus mode, text outside the paragraph you're writing in is
dimmed. Two settings in `config.toml` change this:

```toml
[focus]
fullscreen = true      # false keeps the window as it is
dim = "paragraph"      # "sentence" dims all but the cursor's sentence; "none" dims nothing
```

<!-- m7: check against implementation -->
## Typewriter scrolling
<!-- keywords: center cursor, centered line -->

With typewriter scrolling on, the line you're writing stays in the middle
of the editor and the text moves instead, as on a typewriter. There is room
after the last line, so the end of a scene can reach the middle too.

Toggle it with **Toggle typewriter scrolling**
({workspace::ToggleTypewriterScrolling}); the setting is saved as `typewriter` in the
`[editor]` section of `config.toml`. It works in and out of focus mode.
