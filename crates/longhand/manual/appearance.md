# Appearance
<!-- keywords: look and feel, customize, style -->

You can change Longhand's colors, the typeface and layout of your prose,
and how much of the window is on screen while you write.

## Writing and Reviewing layouts
<!-- keywords: switch layout, draft, revision, workspace, panels, quiet page, marks, line length, spacing -->

Press {workspace::SwitchLayout} or click **Writing** or **Reviewing** in
the status bar to switch layouts. **View › Layout** lets you choose either
one by name. The check shows which one you're using.

- **Writing** starts with the binder open, the inspector and bottom panel
  closed, and [Clean page](writing.md#clean-page) on.
- **Reviewing** starts with the binder, inspector and marks visible. If
  you already had the novel open in an earlier version of Longhand,
  Reviewing keeps the arrangement you left it in.

Try switching to Reviewing, opening **Spelling and grammar** with
{workspace::ShowDiagnostics}, then switching back. The list stays out of
your way while you draft and returns when you review. You can still
open the list or show marks in Writing. Each layout remembers its own
panel sizes, visible panels, bottom tab and **View › Marks** choices.
Hidden comments keep following your edits.

To give one layout shorter lines or more space between them, choose
**View › Layout › Line Length and Spacing…**. Enter the values you want and
choose **Apply**. A blank field follows **Settings › Appearance** and shows
that value as a hint. **Use settings** clears all three fields.

Both panes switch together. You keep your selection, undo history and zoom.
Longhand remembers both layouts and which one you last
used for each novel on this device. Layout changes stay out of exports.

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

Each panel also has a button that hides it: at the right of the novel's
title in the binder, of the inspector's heading, and of the bottom panel's
tabs. Where the binder or the inspector was, a narrow strip stays at the
edge of the window; click anywhere on it to bring the panel back. For the
bottom panel, click **Panel** in the status bar (or use its key) to show or
hide it at any time.

Drag the edge between two panels to resize them. If you drag a panel's edge
until the panel is much narrower than it can be, it closes when you let go;
drag back before letting go to keep it. When you open it again, it has the
size it had before.

Each [layout](#writing-and-reviewing-layouts) remembers which panels were
shown and their sizes.

## The page
<!-- keywords: sheet, paper, desk, margins, background -->

What you write is on a page: a sheet in the middle of the editor area, in
the theme's background color, with the darker desk around it. (In some
themes the desk is lighter than the page.) Scenes, Codex entries,
events, facts and threads are all on a page. The timeline and the other story
views fill the whole area.

By default the page widens when you maximize the window, go fullscreen
or enter [focus mode](#focus-mode). Read uses the same page width as the
editor. You can also [set a fixed line length](#prose-typography).
When there's no room for the desk, the page fills the editor area.

Clicking on the desk puts the keyboard back in the text, with the cursor
where it was. The mouse wheel scrolls the page from there too.

<!-- m7: check against implementation -->
## Themes
<!-- keywords: colors, colour scheme, color scheme, dark mode, light mode, skin -->

Longhand comes with its own light and dark themes, **Longhand Light** and
**Longhand Dark**. Until you choose a theme, it follows your system:
light when the system is light, dark when it's dark.

To choose a theme, run **Choose theme…** ({picker::Themes}). The list has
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

<!-- m7: check against implementation -->
### Thread colors and other signals
<!-- keywords: palette, accessibility, color blind -->

Thread colors, revision passes and knowledge states use a separate set of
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
  The default is Source Serif 4. Book PDFs keep their own typeface.
- **Settings › Appearance › Line length** starts on **Auto**. About 70
  characters fit on a line in a regular window. In fullscreen or a
  maximized window, the page widens to fit up to 140 characters.
  Enter a number to keep the same line length wherever it fits. Clear
  the field or remove `measure` from `[prose]` to go back to Auto.
- `paragraph_spacing` sets the height of the blank line between paragraphs
  as a fraction of a line. The cursor can still stand on it.

You can override line length, line height and paragraph spacing in either
[layout](#writing-and-reviewing-layouts).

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
same command brings back what was shown before. You can still show a panel
with its key while in focus mode. Longhand always starts outside focus
mode.

Focus mode hides the scene heading and turns on [Clean page](writing.md#clean-page).
Turn off **Settings › Editor › Clean page in focus mode** to keep marks
visible. You can still toggle Clean page while writing. Leaving focus mode
restores the current layout's Clean page choice. If you switch layouts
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
