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

{workspace::FocusEditor} returns to the editor.

To hide the binder or inspector, click the button at the top of the panel
nearest the editor. It's on the right in the binder and on the left in the
inspector. To hide the bottom panel, click the button to the right of its
tabs. Where the binder or the inspector was, a narrow strip stays at the
edge of the window; click anywhere on it to bring the panel back. For the
bottom panel, click **Panel** in the status bar (or use its key) to show or
hide it at any time.

Drag the edge between two panels to resize them. If you drag a panel's edge
until the panel is much narrower than it can be, it closes when you let go;
drag back before letting go to keep it. When you open it again, it has the
size it had before.

Longhand remembers which panels were shown and their sizes for each project.

## The page
<!-- keywords: sheet, paper, desk, margins, background -->

The page sits in the middle of the editor, with a desk on either side.
By default its color follows the theme. Scenes, Codex entries,
events, facts and threads are all on a page. The timeline and the other story
views fill the whole area.

By default the page widens when you maximize the window, go fullscreen
or enter [focus mode](#focus-mode). Draft uses the same page width as the
editor. You can also [set a fixed line length](#prose-typography).
When there's no room for the desk, the page fills the editor area.

Clicking on the desk puts the keyboard back in the text, with the cursor
where it was. The mouse wheel scrolls the page from there too.

<!-- m7: check against implementation -->
## Page appearance

Choose **View › Page Appearance** or **Settings › Appearance › Page appearance**.
**Follow theme** uses the theme’s page color. **White**, **Sepia** and
**Dark** keep your writing page the same when you change themes. For
example, you can write on white paper with dark toolbars.

The choice applies to your prose across projects, including Draft and focus mode. The caret, selection, editorial marks and
[Longhand colors](writing.md#draft-formatting) follow the page.
Your project colors and custom shades stay fixed. Page appearance
leaves your files, exports and Reading mode preferences alone.

## Themes
<!-- keywords: colors, colour scheme, color scheme, dark mode, light mode, skin -->

Longhand comes with its own light and dark themes, **Longhand Light** and
**Longhand Dark**. Until you choose a theme, it follows your system:
light when the system is light, dark when it's dark.

To choose a theme, run **Choose theme…** ({picker::Themes}). The list opens
on your current choice. Choose **Follow system** to switch themes with your system’s light or dark appearance. The list has
every theme, with whether it's light or dark, its author, and whether it's
one of yours; type to filter it. As you move through the list, the window
changes to show each theme. Press `Enter` to keep the one you're on, or
`Escape` to go back to the theme you had. Your choice is saved in
`config.toml`.

Besides Longhand's own, the list has well-known color themes such as
Gruvbox, Dracula, Catppuccin, Nord, Solarized and Tokyo Night. They are
built in, so nothing is downloaded. See [About themes](about-themes.md) for
the full list, with their authors and licenses. You can also
[import a theme](#importing-a-theme).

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

### The page's colors in a theme file
<!-- keywords: page color, desk color, theme file, write a theme -->

A Longhand theme file can set the colors of the page and what is around it,
in its `[colors]`:

```toml
[colors]
page = "#fcfbf9"         # the page, and views that fill the editor area
desk = "#edeae4"         # around the page
page_border = "#e1ded8"  # the page's left and right edges
panel = "#edeae4"        # the binder, the inspector and the bars
```

All of them are optional. Without them, the page has the theme's
`background`, the panels are a little darker, and the desk is the panels'
color. A `panel` or `desk` too close to the page to tell apart isn't used.

With **Follow theme**, a theme can also supply its own **Longhand colors**.
Add a `[document]` table with `text` and `background` arrays, each with
eight hex colors in this order — Ink, Wine, Violet, Forest, Gold, Mint,
Sky and Rose. Without these arrays Longhand uses a palette for the page
color, generating shades for unfamiliar backgrounds.

<!-- m7: check against implementation -->
### Thread colors and other signals
<!-- keywords: palette, accessibility, color blind -->

Thread colors and knowledge states use a separate set of
eight colors (`thread-1` … `thread-8`) chosen to be told apart by people
with color blindness. Every theme adjusts them so they stay readable on its
background. Longhand never relies on color alone: there is always an icon,
a word or a pattern too.

The binder's Project and Codex rows have a color each, made from the same
set and adjusted to be readable on the theme's panels. A theme file can set
its own:

```toml
[semantic]
manuscript = "#1f6fb2"
codex = "#a0457f"
```

<!-- m7: check against implementation -->
## Prose typography
<!-- keywords: typeface, line height, line spacing, text width -->

How your prose looks in the editor is set apart from the theme, in the
`[prose]` section of `config.toml`:

```toml
[prose]
font = "Source Serif 4"    # bundled with Longhand
size = 17                  # in pixels
line_height = 1.6          # times the size
# measure = 70             # uncomment to fix the line length
paragraph_spacing = 0.5    # space between paragraphs, in lines
```

- **Settings › Appearance › Prose font** lists Source Serif 4 first, then
  **The system's serif** (`font = "system-serif"`) and your installed fonts.
  Longhand bundles Source Serif 4 (the default), Tinos and Courier Prime. Book PDFs keep their own typeface.
- **Settings › Appearance › Line length** starts on **Auto**. The page
  widens with the window, aiming for 70 to 140 characters per line.
  Enter a number to keep the same line length wherever it fits. Clear
  the field or remove `measure` from `[prose]` to go back to Auto.
- `paragraph_spacing` sets the height of the blank line between paragraphs
  as a fraction of a line. The cursor can still stand on it.

## Zoom
<!-- keywords: larger text, bigger text, smaller text, magnify, font size, text size, 100% -->

Zoom makes your prose larger or smaller on the screen, for tired eyes or a
distant chair, without changing anything else: not the size in Settings,
your files, or what you export.

| To | Press |
|---|---|
| Zoom in | {workspace::ZoomIn} |
| Zoom out | {workspace::ZoomOut} |
| Go back to 100% | {workspace::ResetZoom} |

They are in **View › Zoom** too, and `Ctrl` with the mouse wheel zooms over
the page. Zoom goes from 50% to 300%, and the page widens with its text, so
lines break where they did as long as there is room. The status bar shows
the zoom when it isn't 100%; click it to go back.

It applies to scenes and to the prose of Codex entries, in every view and in
focus mode. Each project remembers its own. To change the size for
good, in every project, set `size` in [Prose typography](#prose-typography).

<!-- m7: check against implementation -->
## Focus mode
<!-- keywords: distraction free, zen mode -->

Focus mode hides everything but your prose: the menu bar, the binder, the
inspector, the bottom panel, the status bar and the editor's header (press
`Alt` or `F10` if you need a menu). The page stays
in the middle, on its desk, and the window goes fullscreen. The page
uses about three quarters of the window, aiming for 120 to 170 characters
per line when there's room. A faint word count in the bottom-right corner
fades while you type and reappears when you pause; turn it off in
**Settings › Editor › Word count in focus mode**. The page's own
scrollbar stays hidden until you scroll or hover it.

For a fixed width, enter a number in **Settings › Editor › Line length in
focus mode**. Clear it to restore **Auto**. A longer line length you set
in Appearance or the current layout takes precedence.

Toggle it with **Toggle focus mode** ({workspace::ToggleFocusMode}). The
same command (or `Escape` when no dialog is open) brings back what was
shown before. You can also move the pointer to the top edge or right-click
the prose and choose **Leave focus mode**. You can still show a panel
with its key while in focus mode. Longhand always starts outside focus
mode.

Focus mode hides the scene heading and turns on [Hide all marks](writing.md#hide-all-marks).
Turn off **Settings › Editor › Hide all marks in focus mode** to keep marks
visible. You can still toggle Hide all marks while writing. Leaving focus mode
restores the current layout's Hide all marks choice. If you switch layouts
while in focus mode, the new layout's panels appear when you leave it.

By default, focus mode dims text outside the current paragraph.
In **Settings › Editor › Undimmed text**, choose **The sentence** for a
narrower focus or **All text** to turn off dimming. You can also edit
`config.toml`.

```toml
[focus]
fullscreen = true      # false keeps the window as it is
clean_page = true      # hide marks on entering focus mode
dim = "paragraph"      # "sentence" dims all but the cursor's sentence; "none" dims nothing
# measure = 120        # uncomment to fix the line length in focus mode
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
