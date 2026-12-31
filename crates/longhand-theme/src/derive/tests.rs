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
        document: None,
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
    assert_eq!(r.page, t.colors.background, "the page keeps the theme's background");
    assert!((r.page.lightness() - r.panel.lightness() - CHROME_SHIFT).abs() < 0.005, "{:?}", r.panel);
    assert_eq!((r.desk, r.status_bar), (r.panel, r.panel));
    assert_eq!(r.border, r.page.mix(r.foreground, BORDER_MIX));
    assert_eq!(r.page_border, r.border);
    assert!(r.muted.contrast(r.page) >= MIN_MUTED_CONTRAST);
    for c in r.ansi.iter().chain([r.accent, r.info, r.success, r.warning, r.danger].iter()) {
        assert!(c.contrast(r.page) >= MIN_COLOR_CONTRAST - 0.01, "{c:?}");
    }
    assert!(r.foreground.contrast(r.selection) >= MIN_SELECTION_CONTRAST);
}

#[test]
fn a_panel_that_stands_apart_is_kept() {
    let mut t = theme("#282828", "#ebdbb2");
    // Lighter or darker, it's the author's choice.
    for panel in ["#3c3836", "#181a1b"] {
        t.colors.panel = Some(Color::parse(panel).unwrap());
        let r = Resolved::new(&t);
        assert_eq!((r.panel.to_hex().as_str(), r.desk.to_hex().as_str()), (panel, panel));
    }
    // Too close to the page to tell: moved away from it.
    t.colors.panel = Some(Color::parse("#2c2c2c").unwrap());
    t.colors.desk = t.colors.panel;
    t.colors.status_bar = t.colors.panel;
    let r = Resolved::new(&t);
    assert!(r.page.lightness() - r.panel.lightness() >= MIN_CHROME_DISTANCE, "{:?}", r.panel);
    assert_eq!((r.desk, r.status_bar), (r.panel, r.panel));
    // Each can be set apart from the others.
    t.colors.desk = Some(Color::parse("#101010").unwrap());
    t.colors.page_border = Some(Color::parse("#ff0000").unwrap());
    let r = Resolved::new(&t);
    assert_eq!((r.desk.to_hex().as_str(), r.page_border.to_hex().as_str()), ("#101010", "#ff0000"));
    assert_ne!(r.panel, r.desk);
}

#[test]
fn a_black_page_is_lifted() {
    let mut t = theme("#000000", "#e0e0e0");
    let r = Resolved::new(&t);
    assert_eq!(r.panel.to_hex(), "#000000", "the chrome takes the theme's background");
    assert!((r.page.lightness() - CHROME_SHIFT).abs() < 0.005, "{:?}", r.page);
    assert_eq!(gpui_color_map(&t)["background"], r.page.to_hex());
    // A page the theme chose stays, and the chrome is lifted.
    t.colors.page = Some(Color::BLACK);
    let r = Resolved::new(&t);
    assert_eq!(r.page.to_hex(), "#000000");
    assert!(r.panel.lightness() >= MIN_CHROME_DISTANCE, "{:?}", r.panel);
}

#[test]
fn a_page_of_its_own_is_what_the_rest_is_derived_from() {
    let mut t = theme("#eeeeee", "#202020");
    t.colors.page = Some(Color::parse("#ffffff").unwrap());
    let r = Resolved::new(&t);
    assert_eq!(r.page.to_hex(), "#ffffff");
    assert_eq!(r.border, Color::WHITE.mix(r.foreground, BORDER_MIX));
    assert!(r.panel.lightness() < r.page.lightness());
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
        assert_eq!([c.page, c.desk, c.panel, c.status_bar], [r.page, r.desk, r.panel, r.status_bar].map(Some), "{}", t.name);
        assert_eq!(Some(r.page_border), c.page_border, "{}", t.name);
        assert_eq!(Some(r.accent), c.accent, "{}", t.name);
        assert_eq!(Some(r.muted), c.muted, "{}", t.name);
        assert_eq!(Some(r.selection), c.selection, "{}", t.name);
        assert_eq!([c.red, c.green, c.yellow, c.blue, c.magenta, c.cyan].map(Option::unwrap), r.ansi, "{}", t.name);
    }
}
