//! From a theme's base tokens to every GPUI Kit theme color.
//!
//! First the base tokens are completed ([`Resolved`]): what a theme leaves
//! out is derived from its background, foreground and ANSI colors, and text
//! colors are made legible (`docs/design.md` §8, Themes). Then every GPUI
//! Kit color key ([`GPUI_KEYS`]) gets a value, and the theme's
//! `[overrides]` go over them.

use std::collections::BTreeMap;

use crate::{Color, Mode, Theme};

/// Every color key of GPUI Kit's theme JSON (`ThemeConfigColors` in
/// gpui-component 0.13, `src/theme/schema.rs`).
pub const GPUI_KEYS: &[&str] = &[
    "accent.background",
    "accent.foreground",
    "accordion.background",
    "background",
    "border",
    "button.background",
    "button.active.background",
    "button.foreground",
    "button.hover.background",
    "button.danger.background",
    "button.danger.active.background",
    "button.danger.foreground",
    "button.danger.hover.background",
    "button.info.background",
    "button.info.active.background",
    "button.info.foreground",
    "button.info.hover.background",
    "button.primary.background",
    "button.primary.active.background",
    "button.primary.foreground",
    "button.primary.hover.background",
    "button.secondary.background",
    "button.secondary.active.background",
    "button.secondary.foreground",
    "button.secondary.hover.background",
    "button.success.background",
    "button.success.active.background",
    "button.success.foreground",
    "button.success.hover.background",
    "button.warning.background",
    "button.warning.active.background",
    "button.warning.foreground",
    "button.warning.hover.background",
    "group_box.background",
    "group_box.foreground",
    "group_box.title.foreground",
    "caret",
    "chart.1",
    "chart.2",
    "chart.3",
    "chart.4",
    "chart.5",
    "chart.bullish",
    "chart.bearish",
    "chart.grid",
    "danger.background",
    "danger.active.background",
    "danger.foreground",
    "danger.hover.background",
    "description_list.label.background",
    "description_list.label.foreground",
    "drag.border",
    "drop_target.background",
    "foreground",
    "info.background",
    "info.active.background",
    "info.foreground",
    "info.hover.background",
    "input.border",
    "link",
    "link.active",
    "link.hover",
    "list.background",
    "list.active.background",
    "list.active.border",
    "list.even.background",
    "list.head.background",
    "list.hover.background",
    "list.highlight.foreground",
    "muted.background",
    "muted.foreground",
    "popover.background",
    "popover.foreground",
    "primary.background",
    "primary.active.background",
    "primary.foreground",
    "primary.hover.background",
    "progress.bar.background",
    "ring",
    "scrollbar.background",
    "scrollbar.thumb.background",
    "scrollbar.thumb.hover.background",
    "secondary.background",
    "secondary.active.background",
    "secondary.foreground",
    "secondary.hover.background",
    "selection.background",
    "sidebar.background",
    "sidebar.accent.background",
    "sidebar.accent.foreground",
    "sidebar.border",
    "sidebar.foreground",
    "sidebar.primary.background",
    "sidebar.primary.foreground",
    "skeleton.background",
    "slider.background",
    "slider.thumb.background",
    "success.background",
    "success.foreground",
    "success.hover.background",
    "success.active.background",
    "switch.background",
    "switch.thumb.background",
    "tab.background",
    "tab.active.background",
    "tab.active.foreground",
    "tab_bar.background",
    "tab_bar.segmented.background",
    "tab.foreground",
    "table.background",
    "table.active.background",
    "table.active.border",
    "table.even.background",
    "table.head.background",
    "table.head.foreground",
    "table.foot.background",
    "table.foot.foreground",
    "table.hover.background",
    "table.row.border",
    "title_bar.background",
    "title_bar.border",
    "status_bar.background",
    "status_bar.border",
    "warning.background",
    "warning.active.background",
    "warning.hover.background",
    "warning.foreground",
    "overlay",
    "window.border",
    "base.blue",
    "base.blue.light",
    "base.cyan",
    "base.cyan.light",
    "base.green",
    "base.green.light",
    "base.magenta",
    "base.magenta.light",
    "base.red",
    "base.red.light",
    "base.yellow",
    "base.yellow.light",
];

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

/// How far panels, borders and muted text are from the background toward the
/// foreground, when the theme doesn't say.
pub const PANEL_MIX: f32 = 0.04;
pub const BORDER_MIX: f32 = 0.12;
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

/// A theme's base tokens, all set.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resolved {
    pub mode: Mode,
    pub background: Color,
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
        let bg = c.background.with_alpha(1.);
        let fg = c.foreground.over(bg).ensure_contrast(bg, MIN_TEXT_CONTRAST);
        let legible = |color: Color| color.ensure_contrast(bg, MIN_COLOR_CONTRAST);
        let given = [c.red, c.green, c.yellow, c.blue, c.magenta, c.cyan];
        let ansi: [Color; 6] = std::array::from_fn(|i| legible(given[i].unwrap_or(DEFAULT_ANSI[i])));
        let given_bright =
            [c.bright_red, c.bright_green, c.bright_yellow, c.bright_blue, c.bright_magenta, c.bright_cyan];
        let bright = std::array::from_fn(|i| given_bright[i].map(legible).unwrap_or(ansi[i]));
        let [red, green, yellow, blue, _, _] = ansi;
        let accent = legible(c.accent.unwrap_or(blue));
        let selection =
            c.selection.map(|s| s.over(bg)).filter(|s| fg.contrast(*s) >= MIN_SELECTION_CONTRAST).unwrap_or_else(
                || {
                    // Toward the accent, less if the text wouldn't read on it.
                    let mixes = [SELECTION_MIX, 0.25, 0.2, 0.15, 0.1];
                    mixes
                        .map(|t| bg.mix(accent, t))
                        .into_iter()
                        .find(|s| fg.contrast(*s) >= MIN_SELECTION_CONTRAST)
                        .unwrap_or(bg.mix(accent, 0.1))
                },
            );
        let panel = c.panel.unwrap_or_else(|| bg.mix(fg, PANEL_MIX));
        Self {
            mode: theme.mode(),
            background: bg,
            foreground: fg,
            muted: c.muted.unwrap_or_else(|| bg.mix(fg, MUTED_MIX)).ensure_contrast(bg, MIN_MUTED_CONTRAST),
            border: c.border.unwrap_or_else(|| bg.mix(fg, BORDER_MIX)),
            panel,
            accent,
            selection,
            cursor: c.cursor.unwrap_or(fg).ensure_contrast(bg, MIN_COLOR_CONTRAST),
            status_bar: c.status_bar.unwrap_or(panel),
            info: legible(c.info.unwrap_or(blue)),
            success: legible(c.success.unwrap_or(green)),
            warning: legible(c.warning.unwrap_or(yellow)),
            danger: legible(c.danger.unwrap_or(red)),
            ansi,
            bright,
        }
    }

    /// `t` of the way from the background to the foreground.
    fn tint(&self, t: f32) -> Color {
        self.background.mix(self.foreground, t)
    }

    /// Text on a button of this color: the background or the foreground,
    /// whichever reads better.
    fn on(&self, color: Color) -> Color {
        color.best_text(&[self.background, self.foreground])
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
    let (bg, fg) = (r.background, r.foreground);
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
    set("input.border", r.tint(0.18));
    set("window.border", r.border);
    set("muted.background", r.tint(0.06));
    set("muted.foreground", r.muted);
    set("accent.background", r.tint(0.08));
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
    set("list.hover.background", r.tint(0.06));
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

    for (i, c) in semantic.iter().take(5).enumerate() {
        set(["chart.1", "chart.2", "chart.3", "chart.4", "chart.5"][i], *c);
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
fn key(prefix: &str, suffix: &str) -> &'static str {
    GPUI_KEYS
        .iter()
        .find(|k| k.len() == prefix.len() + 1 + suffix.len() && k.starts_with(prefix) && k.ends_with(suffix))
        .unwrap_or_else(|| panic!("no GPUI Kit key {prefix}.{suffix}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Colors, LONGHAND_DARK, LONGHAND_LIGHT};

    fn theme(bg: &str, fg: &str) -> Theme {
        Theme {
            name: "T".into(),
            mode: None,
            author: None,
            license: None,
            source: None,
            upstream: None,
            colors: Colors::new(Color::parse(bg).unwrap(), Color::parse(fg).unwrap()),
            overrides: Default::default(),
            semantic: Default::default(),
        }
    }

    #[test]
    fn every_key_gets_a_value() {
        let colors = gpui_colors(&theme("#282828", "#ebdbb2"));
        assert_eq!(colors.len(), GPUI_KEYS.iter().filter(|k| !left_to_gpui_kit(k)).count());
        assert!(colors.iter().all(|(k, _)| !left_to_gpui_kit(k)));
        let mut keys: Vec<_> = GPUI_KEYS.to_vec();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), GPUI_KEYS.len(), "no duplicate keys");
    }

    #[test]
    fn two_colors_are_enough() {
        let t = theme("#282828", "#ebdbb2");
        let r = Resolved::new(&t);
        assert_eq!(r.mode, Mode::Dark);
        assert_eq!(r.panel, r.background.mix(r.foreground, PANEL_MIX));
        assert_eq!(r.border, r.background.mix(r.foreground, BORDER_MIX));
        assert!(r.muted.contrast(r.background) >= MIN_MUTED_CONTRAST);
        for c in r.ansi.iter().chain([r.accent, r.info, r.success, r.warning, r.danger].iter()) {
            assert!(c.contrast(r.background) >= MIN_COLOR_CONTRAST - 0.01, "{c:?}");
        }
        assert!(r.foreground.contrast(r.selection) >= MIN_SELECTION_CONTRAST);
    }

    #[test]
    fn a_selection_that_hides_the_text_is_replaced() {
        let mut t = theme("#282a36", "#f8f8f2");
        // kitty-style inverse selection: the foreground's own color.
        t.colors.selection = Some(Color::parse("#f8f8f2").unwrap());
        let r = Resolved::new(&t);
        assert_ne!(r.selection.to_hex(), "#f8f8f2");
        t.colors.selection = Some(Color::parse("#44475a").unwrap());
        assert_eq!(Resolved::new(&t).selection.to_hex(), "#44475a");
    }

    #[test]
    fn button_text_contrasts_with_its_button() {
        let mut t = theme("#fdf6e3", "#586e75");
        t.colors.accent = Some(Color::parse("#268bd2").unwrap());
        let map = gpui_color_map(&t);
        let on = Color::parse(&map["primary.foreground"]).unwrap();
        let accent = Color::parse(&map["primary.background"]).unwrap();
        assert!(on.contrast(accent) >= 2., "{on:?} on {accent:?}");
    }

    #[test]
    fn overrides_win() {
        let mut t = theme("#282828", "#ebdbb2");
        t.overrides.insert("tab_bar.background".into(), Color::parse("#1d2021").unwrap());
        t.overrides.insert("button.danger.background".into(), Color::parse("#ff0000").unwrap());
        let map = gpui_color_map(&t);
        assert_eq!(map["tab_bar.background"], "#1d2021");
        assert_eq!(map["button.danger.background"], "#ff0000", "an override of a key left to GPUI Kit");
    }

    #[test]
    fn the_longhand_themes_derive_cleanly() {
        for text in [LONGHAND_LIGHT, LONGHAND_DARK] {
            let t = Theme::parse(text).unwrap();
            let r = Resolved::new(&t);
            let c = &t.colors;
            // Hand-picked colors are already legible, so nothing was shifted.
            assert_eq!(Some(r.accent), c.accent, "{}", t.name);
            assert_eq!(Some(r.muted), c.muted, "{}", t.name);
            assert_eq!(Some(r.selection), c.selection, "{}", t.name);
            assert_eq!([c.red, c.green, c.yellow, c.blue, c.magenta, c.cyan].map(Option::unwrap), r.ansi, "{}", t.name);
        }
    }
}
