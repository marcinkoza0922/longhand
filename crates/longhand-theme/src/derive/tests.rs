//! Derivation tests: every key gets a value, from as little as two colors,
//! legibly; overrides win; the Longhand themes derive as they are.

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
