//! From a theme's base tokens to every GPUI Kit theme color.
//!
//! First the base tokens are completed ([`Resolved`]): what a theme leaves
//! out is derived from its background, foreground and ANSI colors, and text
//! colors are made legible (`docs/design/ui/themes.md`). Then every GPUI
//! Kit color key ([`GPUI_KEYS`]) gets a value, and the theme's
//! `[overrides]` go over them.

use std::collections::BTreeMap;

use crate::{Color, Mode, Theme};

mod keys;
#[cfg(test)]
mod tests;

pub use keys::GPUI_KEYS;

/// Minimum contrast of the text with the background (WCAG AA). A few
/// terminal palettes have paler text than this; it is darkened (or
/// lightened) as little as needed.
pub const MIN_TEXT_CONTRAST: f32 = 4.5;
/// Minimum contrast with the background for colored text and icons
/// (WCAG's for large text and UI components).
pub const MIN_COLOR_CONTRAST: f32 = 3.;
/// Minimum contrast with the background for secondary text.
pub const MIN_MUTED_CONTRAST: f32 = 4.;
/// Minimum contrast between the foreground and the selection under it.
pub const MIN_SELECTION_CONTRAST: f32 = 2.5;

/// How far the panels and the desk must be from the page in OKLCH lightness
/// for it to read as a page; a theme's own color that is closer isn't used.
pub const MIN_CHROME_DISTANCE: f32 = 0.04;
/// How much darker than the page derived panels are, in OKLCH lightness.
pub const CHROME_SHIFT: f32 = 0.05;

/// How far borders and muted text are from the page toward the foreground,
/// when the theme doesn't say.
pub const BORDER_MIX: f32 = 0.12;
pub const INPUT_BORDER_MIX: f32 = 0.18;
/// The background of a menu or a button under the pointer, from the surface
/// nearest the text toward the foreground: more in dark themes, where GPUI
/// Kit draws it at half strength.
const HOVER_MIX: f32 = 0.1;
const DARK_HOVER_MIX: f32 = 0.2;
/// A list row under the pointer.
const LIST_HOVER_MIX: f32 = 0.06;
pub const MUTED_MIX: f32 = 0.55;
pub const SELECTION_MIX: f32 = 0.30;

/// Fallback ANSI colors when a theme names none: a neutral palette, made
/// legible on the theme's background.
const DEFAULT_ANSI: [Color; 6] = [
    Color::rgb(0xd0, 0x3e, 0x3e), // red
    Color::rgb(0x3e, 0x9a, 0x4b), // green
    Color::rgb(0xc8, 0x9b, 0x1b), // yellow
    Color::rgb(0x3b, 0x74, 0xd6), // blue
    Color::rgb(0xa1, 0x4f, 0xc9), // magenta
    Color::rgb(0x23, 0x9b, 0xa8), // cyan
];

/// What things are drawn on: the page, and the chrome that stands apart
/// from it (`docs/design/ui/page-and-panels.md#colors`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Surfaces {
    pub page: Color,
    pub panel: Color,
    pub desk: Color,
    pub status_bar: Color,
}

impl Surfaces {
    pub fn new(theme: &Theme) -> Self {
        let c = &theme.colors;
        let background = c.background.with_alpha(1.);
        let page = c.page.map_or(background, |p| p.over(background));
        // A theme's own color, if it stands apart from the page.
        let apart = |color: Option<Color>, page: Color| {
            color.map(|c| c.over(page)).filter(|c| (c.lightness() - page.lightness()).abs() >= MIN_CHROME_DISTANCE)
        };
        let (page, panel) = match apart(c.panel, page) {
            Some(panel) => (page, panel),
            None if page.lightness() >= CHROME_SHIFT => (page, page.shift_lightness(-CHROME_SHIFT)),
            // Too dark to go darker: the page is lifted off the theme's
            // background instead, unless the theme chose the page itself.
            None if c.page.is_none() => (page.shift_lightness(CHROME_SHIFT), page),
            None => (page, page.shift_lightness(CHROME_SHIFT)),
        };
        let or_panel = |color| apart(color, page).unwrap_or(panel);
        Self { page, panel, desk: or_panel(c.desk), status_bar: or_panel(c.status_bar) }
    }
}

/// A theme's base tokens, all set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resolved {
    pub mode: Mode,
    /// The sheet, and views that fill their pane: GPUI Kit's background.
    pub page: Color,
    /// Around the sheet.
    pub desk: Color,
    pub page_border: Color,
    pub foreground: Color,
    pub muted: Color,
    pub border: Color,
    pub panel: Color,
    pub accent: Color,
    pub selection: Color,
    pub cursor: Color,
    pub status_bar: Color,
    pub info: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    /// Red, green, yellow, blue, magenta, cyan.
    pub ansi: [Color; 6],
    pub bright: [Color; 6],
}

impl Resolved {
    pub fn new(theme: &Theme) -> Self {
        let c = &theme.colors;
        let Surfaces { page, panel, desk, status_bar } = Surfaces::new(theme);
        // The page last, so it wins should a theme's surfaces disagree.
        let readable = |color: Color, min: f32| {
            [status_bar, panel, desk, page].into_iter().fold(color, |color, surface| color.ensure_contrast(surface, min))
        };
        let fg = readable(c.foreground.over(page), MIN_TEXT_CONTRAST);
        let legible = |color: Color| readable(color, MIN_COLOR_CONTRAST);
        let given = [c.red, c.green, c.yellow, c.blue, c.magenta, c.cyan];
        let mut ansi = DEFAULT_ANSI;
        for (slot, given) in ansi.iter_mut().zip(given) {
            *slot = legible(given.unwrap_or(*slot));
        }
        let given_bright =
            [c.bright_red, c.bright_green, c.bright_yellow, c.bright_blue, c.bright_magenta, c.bright_cyan];
        let mut bright = ansi;
        for (slot, given) in bright.iter_mut().zip(given_bright) {
            if let Some(given) = given {
                *slot = legible(given);
            }
        }
        let [red, green, yellow, blue, _, _] = ansi;
        let accent = legible(c.accent.unwrap_or(blue));
        let selection =
            c.selection.map(|s| s.over(page)).filter(|s| fg.contrast(*s) >= MIN_SELECTION_CONTRAST).unwrap_or_else(
                || {
                    // Toward the accent, less if the text wouldn't read on it.
                    let mixes = [SELECTION_MIX, 0.25, 0.2, 0.15, 0.1];
                    mixes
                        .map(|t| page.mix(accent, t))
                        .into_iter()
                        .find(|s| fg.contrast(*s) >= MIN_SELECTION_CONTRAST)
                        .unwrap_or(page.mix(accent, 0.1))
                },
            );
        Self {
            mode: theme.mode(),
            page,
            desk,
            page_border: c.page_border.unwrap_or_else(|| page.mix(fg, BORDER_MIX)),
            foreground: fg,
            muted: readable(c.muted.unwrap_or_else(|| page.mix(fg, MUTED_MIX)), MIN_MUTED_CONTRAST),
            border: c.border.unwrap_or_else(|| page.mix(fg, BORDER_MIX)),
            panel,
            accent,
            selection,
            cursor: c.cursor.unwrap_or(fg).ensure_contrast(page, MIN_COLOR_CONTRAST),
            status_bar,
            info: legible(c.info.unwrap_or(blue)),
            success: legible(c.success.unwrap_or(green)),
            warning: legible(c.warning.unwrap_or(yellow)),
            danger: legible(c.danger.unwrap_or(red)),
            ansi,
            bright,
        }
    }

    /// `t` of the way from the page to the foreground.
    fn tint(&self, t: f32) -> Color {
        self.page.mix(self.foreground, t)
    }

    /// Text on a button of this color: the page or the foreground,
    /// whichever reads better.
    fn on(&self, color: Color) -> Color {
        color.best_text(&[self.page, self.foreground])
    }
}

/// GPUI Kit color keys with their values: derived, then the theme's
/// overrides. Keys are in [`GPUI_KEYS`] order. The buttons' variants
/// (`button.primary.*`, `button.danger.*`, …) are left to GPUI Kit, which
/// derives them from `primary`, `danger` and so on, unless overridden.
pub fn gpui_colors(theme: &Theme) -> Vec<(&'static str, Color)> {
    let r = Resolved::new(theme);
    let semantic = crate::semantic::palette(theme);
    let derived = derived(&r, &semantic);
    GPUI_KEYS
        .iter()
        .filter_map(|key| Some((*key, theme.overrides.get(*key).or(derived.get(key))?.to_owned())))
        .collect()
}

/// Whether [`gpui_colors`] leaves this key to GPUI Kit.
pub fn left_to_gpui_kit(key: &str) -> bool {
    ["button.primary.", "button.secondary.", "button.info.", "button.success.", "button.warning.", "button.danger."]
        .iter()
        .any(|p| key.starts_with(p))
}

/// [`gpui_colors`] as hex strings, keyed by GPUI Kit's JSON names.
pub fn gpui_color_map(theme: &Theme) -> BTreeMap<&'static str, String> {
    gpui_colors(theme).into_iter().map(|(k, v)| (k, v.to_hex())).collect()
}

fn derived(r: &Resolved, semantic: &[Color; 8]) -> BTreeMap<&'static str, Color> {
    let dark = r.mode.is_dark();
    let (bg, fg) = (r.page, r.foreground);
    let hover = |c: Color| c.mix(bg, 0.12);
    let active = |c: Color| c.mix(if dark { Color::BLACK } else { fg }, 0.15);
    let [red, green, yellow, blue, magenta, cyan] = r.ansi;
    let [bred, bgreen, byellow, bblue, bmagenta, bcyan] = r.bright;
    let popover = if dark { r.tint(0.05) } else { bg };
    let list_active = r.accent.with_alpha(0.18);
    let mut values: BTreeMap<&'static str, Color> = BTreeMap::new();
    let mut set = |key: &'static str, color: Color| {
        debug_assert!(GPUI_KEYS.contains(&key), "{key}");
        values.insert(key, color);
    };

    set("background", bg);
    set("foreground", fg);
    set("border", r.border);
    // Fields are on the page and on the panels; from the page alone, their
    // borders would be lost on a panel nearer the text.
    let nearer = if fg.contrast(r.panel) < fg.contrast(bg) { r.panel } else { bg };
    set("input.border", nearer.mix(fg, INPUT_BORDER_MIX));
    // So are the things that light up under the pointer: from the page alone,
    // a hovered menu or binder row would be the panel's own color.
    let hovered = |t: f32| nearer.mix(fg, t);
    set("window.border", r.border);
    set("muted.background", r.tint(0.06));
    set("muted.foreground", r.muted);
    set("accent.background", hovered(if dark { DARK_HOVER_MIX } else { HOVER_MIX }));
    set("accent.foreground", fg);
    set("accordion.background", bg);
    set("group_box.background", r.tint(0.03));
    set("group_box.foreground", fg);
    set("group_box.title.foreground", r.muted);
    set("description_list.label.background", r.tint(0.04));
    set("description_list.label.foreground", r.muted);
    set("overlay", if dark { Color::BLACK.with_alpha(0.45) } else { Color::BLACK.with_alpha(0.08) });

    set("primary.background", r.accent);
    set("primary.foreground", r.on(r.accent));
    set("primary.hover.background", hover(r.accent));
    set("primary.active.background", active(r.accent));
    set("secondary.background", r.tint(0.08));
    set("secondary.foreground", fg);
    set("secondary.hover.background", r.tint(0.12));
    set("secondary.active.background", r.tint(0.16));
    set("button.background", if dark { r.tint(0.08) } else { bg });
    set("button.foreground", fg);
    set("button.hover.background", r.tint(0.10));
    set("button.active.background", r.tint(0.14));
    for (name, color) in [("info", r.info), ("success", r.success), ("warning", r.warning), ("danger", r.danger)] {
        let on = r.on(color);
        set(key(name, "background"), color);
        set(key(name, "foreground"), on);
        set(key(name, "hover.background"), hover(color));
        set(key(name, "active.background"), active(color));
    }

    set("selection.background", r.selection);
    set("caret", r.cursor);
    set("ring", r.accent);
    set("link", r.accent);
    set("link.hover", r.accent.mix(fg, 0.25));
    set("link.active", r.accent.mix(fg, 0.4));
    set("drag.border", r.accent.with_alpha(0.65));
    set("drop_target.background", r.accent.with_alpha(0.2));

    set("list.background", bg);
    set("list.even.background", bg);
    set("list.head.background", r.panel);
    set("list.hover.background", hovered(LIST_HOVER_MIX));
    set("list.active.background", list_active);
    set("list.active.border", r.accent);
    set("list.highlight.foreground", r.accent);
    set("table.background", bg);
    set("table.even.background", r.tint(0.02));
    set("table.head.background", r.panel);
    set("table.head.foreground", r.muted);
    set("table.foot.background", r.panel);
    set("table.foot.foreground", r.muted);
    set("table.hover.background", r.tint(0.06));
    set("table.active.background", list_active);
    set("table.active.border", r.accent);
    set("table.row.border", r.border.with_alpha(0.7));

    set("popover.background", popover);
    set("popover.foreground", fg);
    set("sidebar.background", r.panel);
    set("sidebar.foreground", fg);
    set("sidebar.border", r.border);
    set("sidebar.accent.background", r.panel.mix(fg, 0.08));
    set("sidebar.accent.foreground", fg);
    set("sidebar.primary.background", r.accent);
    set("sidebar.primary.foreground", r.on(r.accent));
    set("title_bar.background", r.panel);
    set("title_bar.border", r.border);
    set("status_bar.background", r.status_bar);
    set("status_bar.border", r.border);
    set("tab_bar.background", r.panel);
    set("tab_bar.segmented.background", r.tint(0.06));
    set("tab.background", Color::TRANSPARENT);
    set("tab.foreground", r.muted);
    set("tab.active.background", bg);
    set("tab.active.foreground", fg);

    set("scrollbar.background", bg.with_alpha(0.));
    set("scrollbar.thumb.background", r.tint(0.35).with_alpha(0.85));
    set("scrollbar.thumb.hover.background", r.tint(0.5));
    set("skeleton.background", r.tint(0.08));
    set("switch.background", r.tint(0.2));
    set("switch.thumb.background", bg);
    set("slider.background", r.accent);
    set("slider.thumb.background", bg);
    set("progress.bar.background", r.accent);

    for (key, c) in ["chart.1", "chart.2", "chart.3", "chart.4", "chart.5"].into_iter().zip(semantic) {
        set(key, *c);
    }
    set("chart.bullish", r.success);
    set("chart.bearish", r.danger);
    set("chart.grid", r.border.with_alpha(0.6));

    for (name, color, light) in [
        ("red", red, bred),
        ("green", green, bgreen),
        ("yellow", yellow, byellow),
        ("blue", blue, bblue),
        ("magenta", magenta, bmagenta),
        ("cyan", cyan, bcyan),
    ] {
        set(key("base", name), color);
        set(key(&format!("base.{name}"), "light"), light);
    }

    for k in GPUI_KEYS {
        debug_assert!(values.contains_key(k) || left_to_gpui_kit(k), "no value derived for {k}");
    }
    values
}

/// `"info"`, `"background"` → `"info.background"`, from [`GPUI_KEYS`].
#[expect(clippy::panic, reason = "keys are constants of this crate; a missing one is a programming bug")]
fn key(prefix: &str, suffix: &str) -> &'static str {
    GPUI_KEYS
        .iter()
        .find(|k| k.len() == prefix.len() + 1 + suffix.len() && k.starts_with(prefix) && k.ends_with(suffix))
        .unwrap_or_else(|| panic!("no GPUI Kit key {prefix}.{suffix}"))
}
