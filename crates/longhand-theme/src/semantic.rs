//! The semantic palette: eight colors for threads, revision passes and
//! knowledge states, the same in every theme up to lightness
//! (`docs/design/ui/themes.md`).
//!
//! It starts from Okabe and Ito's colorblind-safe palette. Each theme shifts
//! the colors' lightness (in OKLCH, keeping hue and chroma) until each has at
//! least 3:1 contrast with its page. Color is never the only signal:
//! the views that use these also label or mark what they color.
//!
//! Two more slots color the binder's structured sections, the Manuscript
//! and the Codex ([`sections`]).

use crate::derive::{MIN_COLOR_CONTRAST, MIN_TEXT_CONTRAST, Surfaces};
use crate::{Color, Theme};

/// The slot names, as in a thread's `color` key and a theme's `[semantic]`.
pub const SLOTS: [&str; 8] =
    ["thread-1", "thread-2", "thread-3", "thread-4", "thread-5", "thread-6", "thread-7", "thread-8"];

/// Okabe & Ito (2008), "Color Universal Design": blue, vermillion, bluish
/// green, reddish purple, sky blue, orange, yellow, and black: a neutral,
/// which dark themes lighten to a gray.
pub const OKABE_ITO: [Color; 8] = [
    Color::rgb(0x00, 0x72, 0xb2),
    Color::rgb(0xd5, 0x5e, 0x00),
    Color::rgb(0x00, 0x9e, 0x73),
    Color::rgb(0xcc, 0x79, 0xa7),
    Color::rgb(0x56, 0xb4, 0xe9),
    Color::rgb(0xe6, 0x9f, 0x00),
    Color::rgb(0xf0, 0xe4, 0x42),
    Color::rgb(0x00, 0x00, 0x00),
];

/// The slots of the binder's sections, in the order [`sections`] has them.
pub const SECTION_SLOTS: [&str; 2] = ["manuscript", "codex"];

/// Optional `[semantic]` slot for manuscript-role levels and books.
pub const BOOK_SLOT: &str = "book";

/// Blue and reddish purple. Not orange or yellow, which would read as the
/// warning color of a stale record beside them.
const SECTION_COLORS: [Color; 2] = [Color::rgb(0x00, 0x72, 0xb2), Color::rgb(0xcc, 0x79, 0xa7)];

/// Bluish green (Okabe & Ito) for manuscript-role levels and books: distinct
/// from Project blue, Codex purple, and amber warning/stale indicators.
const BOOK_COLOR: Color = Color::rgb(0x00, 0x9e, 0x73);

/// The index of a slot name: `thread-3` → 2.
pub fn slot_index(slot: &str) -> Option<usize> {
    SLOTS.iter().position(|s| *s == slot)
}

/// The palette on a background: each Okabe–Ito color with its lightness
/// shifted, if needed, to 3:1 contrast with it.
pub fn adjusted(background: Color) -> [Color; 8] {
    OKABE_ITO.map(|c| c.ensure_contrast(background, MIN_COLOR_CONTRAST))
}

/// A theme's palette: its `[semantic]` colors as given, the rest adjusted
/// to its page.
pub fn palette(theme: &Theme) -> [Color; 8] {
    let mut colors = adjusted(Surfaces::new(theme).page);
    for (slot, color) in &theme.semantic {
        if let Some(entry) = slot_index(slot).and_then(|i| colors.get_mut(i)) {
            *entry = *color;
        }
    }
    colors
}

/// The colors of the binder's Manuscript and Codex rows: the theme's own as
/// given, or the defaults with their lightness shifted until they read as
/// text on its panels.
pub fn sections(theme: &Theme) -> [Color; 2] {
    let panel = Surfaces::new(theme).panel;
    let mut colors = SECTION_COLORS.map(|c| c.ensure_contrast(panel, MIN_TEXT_CONTRAST));
    for (color, slot) in colors.iter_mut().zip(SECTION_SLOTS) {
        if let Some(given) = theme.semantic.get(slot) {
            *color = *given;
        }
    }
    colors
}

/// The distinct color for Manuscript levels and manuscript rows in the UI:
/// the theme's own `[semantic] book` if given, or bluish green adjusted for
/// text contrast on panels.
pub fn book(theme: &Theme) -> Color {
    if let Some(given) = theme.semantic.get(BOOK_SLOT) {
        return *given;
    }
    let panel = Surfaces::new(theme).panel;
    BOOK_COLOR.ensure_contrast(panel, MIN_TEXT_CONTRAST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_color_reads_on_any_background() {
        for bg in ["#000000", "#1e1e1e", "#282a36", "#002b36", "#7f7f7f", "#fdf6e3", "#ffffff", "#ffffd7"] {
            let bg = Color::parse(bg).unwrap();
            for (i, c) in adjusted(bg).iter().enumerate() {
                assert!(c.contrast(bg) >= MIN_COLOR_CONTRAST - 0.01, "{} on {bg:?}: {c:?}", SLOTS[i]);
            }
        }
    }

    #[test]
    fn hues_are_kept() {
        let dark = Color::parse("#1e1e1e").unwrap();
        for (orig, adj) in OKABE_ITO.iter().zip(adjusted(dark)).take(7) {
            let (a, b) = (orig.to_oklch()[2], adj.to_oklch()[2]);
            let diff = (a - b).abs().min(360. - (a - b).abs());
            assert!(diff < 3., "{orig:?} → {adj:?}");
        }
    }

    #[test]
    fn colors_already_legible_are_unchanged() {
        let white = Color::WHITE;
        // Blue and vermillion read on white as they are.
        assert_eq!(adjusted(white)[0], OKABE_ITO[0]);
        assert_eq!(adjusted(white)[1], OKABE_ITO[1]);
        // Yellow doesn't.
        assert_ne!(adjusted(white)[6], OKABE_ITO[6]);
    }

    #[test]
    fn a_theme_can_set_its_own() {
        let mut theme = Theme::parse(crate::LONGHAND_DARK).unwrap();
        theme.semantic.insert("thread-2".into(), Color::parse("#ff0000").unwrap());
        let p = palette(&theme);
        assert_eq!(p[1].to_hex(), "#ff0000");
        assert_eq!(p[0], adjusted(theme.colors.background)[0]);
        theme.semantic.insert("codex".into(), Color::parse("#00ff00").unwrap());
        assert_eq!(sections(&theme)[1].to_hex(), "#00ff00");
        assert!(theme.problems().is_empty(), "{:?}", theme.problems());
        assert_eq!(slot_index("thread-8"), Some(7));
        assert_eq!(slot_index("thread-9"), None);
    }
}
