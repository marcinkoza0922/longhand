//! The semantic palette: eight colors for threads, revision passes and
//! knowledge states, the same in every theme up to lightness
//! (`docs/design/ui/themes.md`).
//!
//! It starts from Okabe and Ito's colorblind-safe palette. Each theme shifts
//! the colors' lightness (in OKLCH, keeping hue and chroma) until each has at
//! least 3:1 contrast with its background. Color is never the only signal:
//! the views that use these also label or mark what they color.

use crate::derive::MIN_COLOR_CONTRAST;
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
/// to its background.
pub fn palette(theme: &Theme) -> [Color; 8] {
    let mut colors = adjusted(theme.colors.background.with_alpha(1.));
    for (slot, color) in &theme.semantic {
        if let Some(entry) = slot_index(slot).and_then(|i| colors.get_mut(i)) {
            *entry = *color;
        }
    }
    colors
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
        assert_eq!(slot_index("thread-8"), Some(7));
        assert_eq!(slot_index("thread-9"), None);
    }
}
