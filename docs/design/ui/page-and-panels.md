# Page and panels (milestone 13, done)

Two changes to the window's layout: the writing area becomes a **page**
that stands apart from the window around it, and the binder and inspector
get a visible way to **collapse and reopen** them. Designed 2026-12-14,
from the [Backlog](../backlog.md).

## The page

Before, the prose sat in a centred column on the theme's background, and
the binder and inspector were on `panel`, which for a derived theme was the
background mixed only 4% toward the foreground: in most themes, dark ones
especially, the page didn't read as a page.

### A centred sheet on a desk

- **The sheet** is a column in the page color, as wide as the editor's
  text column: the gutter on the left, the measure, and a matching margin
  on the right (where the overview ruler's ticks sit), so the text stays
  centred on it. It runs the full height of the pane: a continuous column,
  not paper pages. It has a 1 px border on its sides in `page_border`; no
  shadow.
- **The desk** is the rest of the editor pane, around the sheet, in the
  desk color. Scrolling the wheel over the desk scrolls the sheet, and a
  click on the desk focuses the editor without moving the cursor.
- **Narrow panes.** When the pane is narrower than the sheet plus 24 px
  of desk on each side, the sheet fills the pane and its border is
  dropped.
- **What gets a sheet** includes scenes and record sheets (event, fact,
  thread), plus Codex entries when in focus mode on their notes. Scenes have
  the prose width ([Themes](themes.md), *Measure*), record sheets their own
  820 px.
- **What doesn't**: Codex entries (structured dossier pages, up to 960 px
  wide), the story views, Progress, Settings and the manual are views and
  pages rather than documents. They fill the pane in the page color, with no
  desk. So do the entity type and calendar editors and Import document's
  split view. They are content too; only the chrome is on the desk color.
- **Chrome stays on the desk side.** The formatting and editorial toolbars
  span the pane above the sheet in the panel color.
- **Automatic line length.** The sheet aims for half the window width,
  bounded to 70–140 characters, whether the window is resized by hand,
  maximized or fullscreen. A number in the current
  [layout](../improvements/layouts.md) or `[prose] measure` fixes the line
  length instead. The layout takes precedence.
- **Focus mode** keeps the sheet on the desk. With the panels hidden it
  aims for 75% of the window width, bounded to 120–170 characters, even
  when the window stays out of fullscreen. A number in `[focus] measure`
  replaces that target. The page always accommodates at least the layout's
  chosen line length (70 if unset) when there's room.
- Both automatic widths are calculated at 100% [zoom](#zoom) and then
  scaled with the text. The pane limits the result, including in a split.
  [Continuous draft](views/manuscript.md#reading) uses the same width as the editor,
  including the paragraphs on either side of a scene being edited.
- Each editor pane, when there are splits, has its own sheet.

### Colors

Three theme tokens, all optional in a theme's `[colors]`:

| Token | Used for | Derived, when the theme doesn't set it |
|---|---|---|
| `page` | The sheet, and views that fill the pane | The theme's `background` |
| `desk` | Around the sheet | `panel`, moved away from `page` if too close (below) |
| `page_border` | The sheet's sides | `page` mixed 12% toward the foreground, as `border` |

The default writing page follows the theme. [Page appearance](themes.md#page-appearance)
can override the writing surface without affecting the surrounding controls.
These rules derive the theme’s own colors.

- `panel` (binder, inspector, bottom panel, title, tab and status bars)
  and `desk` must differ from `page` by at least **0.04 in OKLCH
  lightness**. A theme whose own `panel` already does (a Helix theme's
  `ui.statusline`, say, in either direction) keeps it: the author's
  choice wins.
- Otherwise the chrome is the page moved **0.05 darker**, in light and
  dark themes alike: paper on a desk.
- A page too dark to go darker (lightness under 0.05, such as pure black)
  is **lifted** 0.05 instead, and the chrome takes the theme's background.
  The page then no longer equals `background`; the rest of the derivation
  works from `page`.
- `desk` is `panel` unless set: the page is the one surface that stands
  apart, and everything around it is chrome.
- **Legibility is checked on both surfaces.** Text keeps 4.5:1 and muted
  text 4:1 against `page` and against `desk` and `panel`, as derivation
  already does against the background; the bundled-themes test covers
  the new tokens.
- Longhand Light and Longhand Dark set all three by hand.
- kitty and Ghostty palettes have only a background, so their chrome is
  always derived. Helix has no page color either: `ui.background` is the
  page. The `[overrides]` keys of GPUI Kit's own colors still win over
  everything derived.
- The numbers (0.04, 0.05, 24 px) were checked with `cargo xtask shot
  --theme` across light, dark and high-contrast themes, and kept.

**Settled while building it.**

- **The same rule for every token.** A `desk` or `status_bar` a theme sets
  is kept only if it is 0.04 from the page, like `panel`; otherwise it is
  the panel's color. A theme that sets a `page` too dark to go darker keeps
  it, and the chrome is lifted instead.
- **Field borders** (`input.border`) are mixed 18% toward the foreground
  from the page or the panel, whichever is nearer the text: fields are on
  both, and on a panel lighter than a dark page, borders mixed from the
  page disappeared.
- **Drawing.** `page::backdrop` paints the desk and the sheet behind a
  document (`crates/longhand/src/page.rs`); the document's column, of the
  same width, is laid out over it. The menu bar is chrome too, in the
  panel color. The mark gutter moved 8 px toward the text, clear of the
  sheet's edge.

## Zoom

The size of the prose on screen, apart from its size in the settings
(added 2026-12-15):

- **What it scales**: the prose of scenes (in every view and in focus mode),
  with its line height and sheet width so lines break where they did until the
  pane is full, and Codex entries as a whole (header, details, cards and notes,
  in both View and Edit mode). Not the binder, the inspector, standalone forms
  or the manual.
- **What it leaves alone**: `[prose] size`, the project's files and exports.
  It is UI state, `zoom` in the project's `ui.toml`, left out at 100%.
- Keep the scene heading in view at the start. On reflow, keep the
  active line visible or follow the middle of the viewport when the
  writer has scrolled away from the caret.
- **Levels**: 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250 and
  300%, as in browsers.
- **Ways in**: `workspace::ZoomIn` (`Ctrl+=`, `Ctrl++`), `ZoomOut`
  (`Ctrl+-`) and `ResetZoom` (`Ctrl+0`), in View › Zoom and the palette;
  Ctrl and the wheel over the page. In the thread graph the same keys are
  the graph's own zoom.
- **The status bar** shows the level when it isn't 100%; a click resets it.

## Collapsible sidebars

The binder and inspector could be hidden from the keyboard (`Ctrl+Alt+B`,
`Ctrl+Alt+I`) and from the View menu, but there was no visible way to do it,
and no way back but those.

- **A collapse button** on the edge of each header nearest the editor.
  It sits at the right of the binder's title row and at the left of the
  inspector's tabs or heading. Icons are Lucide's `panel-left-close` and
  `panel-right-close`, added to the app's assets. The tooltip names the command and its key ("Hide binder
  Ctrl+Alt+B"), as every button's does ([Help](help.md)).
- **A rail** is left on that edge when a panel is collapsed: a strip about
  28 px wide in the panel color, with a border on its inner side and a
  reopen button (`panel-left-open`, `panel-right-open`) at the top, in line
  with the header row. Clicking anywhere on the rail reopens the panel;
  the rail isn't a tab stop (the keys already do that). A collapsed panel
  is always a rail: there is no state with neither panel nor rail, except
  in focus mode.
- **Dragging to collapse.** Dragging a panel's edge so that it would be
  narrower than half its minimum width (binder 80 px, inspector 110 px)
  shows the rail while dragging, and collapses the panel on release.
  Dragging back above the threshold before releasing cancels it. This
  is a change to the vendored resizable group (`vendor/gpui-base`,
  `ResizablePanel::collapsible`), which clamped the drag at the minimum.
- **Reopening restores the width** the panel had before it was collapsed.
- **Widths are kept.** The UI state (`ui.toml`) records `binder_width`, `inspector_width`
  and `bottom_height` when a drag ends, and they are restored, clamped to
  each panel's range and to the window, on the next run. In a window too
  narrow for them, the binder and inspector give up width in proportion, so
  the editor keeps 320 px; the widths chosen come back with the room. They
  no longer grow and shrink with the window. Whether a panel is
  collapsed is kept as it already is (`hide_binder`, `hide_inspector`).
- **Focus binder and Focus inspector** (`Ctrl+1`, `Ctrl+3`) on a collapsed
  panel open it, as they already do.
- **Focus mode** hides the rails with the panels. Toggling a panel inside
  focus mode shows it whole, as today; leaving focus mode restores panels
  and rails as they were.
- **The bottom panel** gets a hide button (`panel-bottom-close`) at the
  right of its tab bar, collapses by dragging the same way (below
  60 px), and has a visible **Panel** toggle button (`panel-bottom-open` /
  `panel-bottom-close`) in the status bar to show or hide it at any time.
- **The keyboard** doesn't stay in a panel that is hidden: it goes back to
  the document.
- The View menu's Binder, Inspector and Bottom panel entries are unchanged.

### Where there is nothing to inspect

On a note, a type, a calendar, Settings, the manual, Progress and Import,
and with nothing open, the inspector is its rail (milestone 19). It returns
with the next document.

- This is the app's doing, not the writer's choice, so `hide_inspector`
  doesn't change, as in focus mode. One the writer hid stays hidden.
- A writer who opens it there anyway (the rail, `Ctrl+Alt+I`, `Ctrl+3`) keeps
  it open until they leave that page. A page reloaded from disk isn't left.
- The story views keep it, since it follows their selection, which comes and
  goes.
- `Workspace::has_details` says which documents have something to inspect.

## The manual

*Appearance* describes the page and desk (and the three tokens, for
theme authors), and its *Panels* section the collapse buttons, the rails
and dragging to collapse; *Getting started* mentions them where it
introduces the layout.
