//! Tests for color themes in the app.
use std::fs;

use gpui::{AppContext as _, TestAppContext, VisualTestContext, WindowAppearance};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{Context, FocusHandle, InteractiveElement as _, IntoElement, Render, Styled as _, Window, div};
use longhand_theme::{LONGHAND_DARK_NAME, LONGHAND_LIGHT_NAME};

// Not `use super::*`: that would import GPUI's `test` attribute through
// `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
use super::{
    active, appearance_changed, apply, bundled, configured_name, find, hsla, kit_config, list, open_picker,
    semantic_color, take_problems,
};
use crate::config::{Config, ConfigDir, ThemeConfig};

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(Config::default(), None, cx);
    });
}

fn init_with(config: Config, cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(config, None, cx);
    });
}

fn active_name(cx: &mut TestAppContext) -> String {
    cx.read(|cx| active(cx).name.clone())
}

struct Blank(FocusHandle);

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().track_focus(&self.0).size_full()
    }
}

/// A window with GPUI Kit's root view, which the picker's dialog needs.
fn window(cx: &mut TestAppContext) -> &mut VisualTestContext {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (_, cx) = cx.add_window_view(|window, cx| {
        let blank = cx.new(|cx| Blank(cx.focus_handle()));
        blank.read(cx).0.clone().focus(window, cx);
        gpui_kit::base::Root::new(blank, window, cx)
    });
    cx.run_until_parked();
    cx
}

#[gpui::test]
fn longhand_light_by_default(cx: &mut TestAppContext) {
    init(cx);
    assert_eq!(active_name(cx), LONGHAND_LIGHT_NAME);
    cx.read(|cx| {
        assert_eq!(cx.theme().theme_name().as_ref(), LONGHAND_LIGHT_NAME);
        let theme = active(cx);
        assert_eq!(cx.theme().background, hsla(theme.colors.background));
        assert_eq!(cx.theme().foreground, hsla(theme.colors.foreground));
        assert!(!cx.theme().is_dark());
    });
}

#[gpui::test]
fn following_the_system_appearance(cx: &mut TestAppContext) {
    init(cx);
    cx.update(|cx| appearance_changed(WindowAppearance::Dark, cx));
    assert_eq!(active_name(cx), LONGHAND_DARK_NAME);
    cx.read(|cx| assert!(cx.theme().is_dark()));
    cx.update(|cx| appearance_changed(WindowAppearance::Light, cx));
    assert_eq!(active_name(cx), LONGHAND_LIGHT_NAME);

    let config = ThemeConfig { name: None, light: Some("Solarized Light".into()), dark: Some("gruvbox".into()) };
    assert_eq!(configured_name(&config, WindowAppearance::VibrantDark), "gruvbox");
    assert_eq!(configured_name(&config, WindowAppearance::Light), "Solarized Light");
    let config = ThemeConfig { name: Some("Nord".into()), ..config };
    assert_eq!(configured_name(&config, WindowAppearance::Dark), "Nord");
}

#[gpui::test]
fn one_named_theme_ignores_the_appearance(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.theme.name = Some("gruvbox".into());
    init_with(config, cx);
    assert_eq!(active_name(cx), "Gruvbox");
    cx.update(|cx| appearance_changed(WindowAppearance::Light, cx));
    assert_eq!(active_name(cx), "Gruvbox", "a dark theme, even with a light system");
    cx.read(|cx| assert!(cx.theme().is_dark()));
}

#[gpui::test]
fn an_unknown_theme_is_reported(cx: &mut TestAppContext) {
    let mut config = Config::default();
    config.theme.dark = Some("No Such Theme".into());
    init_with(config, cx);
    cx.update(|cx| appearance_changed(WindowAppearance::Dark, cx));
    assert_eq!(active_name(cx), LONGHAND_DARK_NAME, "Longhand's own for the appearance");
    let problems = cx.update(take_problems);
    assert!(problems.iter().any(|p| p.contains("No Such Theme")), "{problems:?}");
    assert!(cx.update(take_problems).is_empty(), "taken");
}

#[gpui::test]
fn names_match_loosely(cx: &mut TestAppContext) {
    init(cx);
    cx.read(|_| {
        assert_eq!(find("Gruvbox Dark Hard").unwrap().name, "Gruvbox Dark Hard");
        assert_eq!(find("gruvbox_dark_hard").unwrap().name, "Gruvbox Dark Hard");
        assert_eq!(find("longhand dark").unwrap().name, LONGHAND_DARK_NAME);
        assert_eq!(find("Gruvbox Dark").unwrap().name, "Gruvbox", "Ghostty's name for it");
        assert_eq!(find("Kanagawa Wave").unwrap().name, "Kanagawa");
        assert!(find("No Such Theme").is_none());
    });
}

/// Every bundled theme becomes a GPUI Kit theme with the colors derived
/// for it: no key GPUI Kit doesn't know, none it drops.
#[gpui::test]
fn every_bundled_theme_applies(cx: &mut TestAppContext) {
    init(cx);
    assert!(bundled().len() > 40, "{}", bundled().len());
    for name in [
        "zenbones_dark",
        "zenbones_light",
        "vimbones",
        "duckbones",
        "seoulbones_dark",
        "oxocarbon_dark",
        "oxocarbon_light",
        "zenwritten_dark",
        "zenwritten_light",
        "forestbones_dark",
        "forestbones_light",
        "nordbones",
    ] {
        assert!(find(name).is_some(), "{name}");
    }
    for b in bundled() {
        let theme = b.theme();
        assert_eq!(theme.name, b.name);
        assert_eq!(theme.mode(), b.mode, "{}", b.name);
        let config = kit_config(&theme);
        let back = serde_json::to_value(&config).unwrap();
        let colors = back["colors"].as_object().unwrap();
        let derived = longhand_theme::derive::gpui_color_map(&theme);
        for (key, value) in &derived {
            assert_eq!(colors.get(*key).and_then(|v| v.as_str()), Some(value.as_str()), "{}: {key}", b.name);
        }
    }
    // Applying one is visible at once.
    let nord = cx.read(|_| find("Nord").unwrap());
    cx.update(|cx| apply(&nord, cx));
    cx.read(|cx| {
        assert_eq!(cx.theme().theme_name().as_ref(), "Nord");
        assert_eq!(cx.theme().background, hsla(nord.colors.background));
        assert!(cx.theme().is_dark());
    });
}

#[gpui::test]
fn the_semantic_palette_follows_the_theme(cx: &mut TestAppContext) {
    init(cx);
    let on_light = cx.read(|cx| semantic_color("thread-7", cx));
    cx.update(|cx| appearance_changed(WindowAppearance::Dark, cx));
    let on_dark = cx.read(|cx| semantic_color("thread-7", cx));
    assert_ne!(on_light, on_dark, "yellow is darkened on light backgrounds");
    cx.read(|cx| {
        let expected = longhand_theme::semantic::palette(active(cx)).map(hsla);
        for (i, slot) in longhand_theme::semantic::SLOTS.iter().enumerate() {
            assert_eq!(semantic_color(slot, cx), expected[i]);
        }
        assert_eq!(crate::story::colors::thread_color(Some("thread-2"), 0, cx), expected[1]);
        assert_eq!(crate::story::colors::thread_color(None, 9, cx), expected[1], "by index, wrapping");
    });
}

#[gpui::test]
fn local_files_cannot_override_bundled_themes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let themes = dir.path().join("themes");
    fs::create_dir(&themes).unwrap();
    fs::write(themes.join("local.toml"), longhand_theme::LONGHAND_LIGHT.replace("Longhand Light", "Nord")).unwrap();
    let mut config = Config::default();
    config.theme.name = Some("Nord".into());
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(config, Some(dir.path().to_owned()), cx);
        super::reload(cx);
        assert!(active(cx).mode().is_dark());
        assert_eq!(list().iter().filter(|t| t.name.as_ref() == "Nord").count(), 1);
    });
}

#[gpui::test]
fn the_picker_previews_and_escape_restores(cx: &mut TestAppContext) {
    init(cx);
    let cx = window(cx);
    cx.update(open_picker);
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| active(cx).name.clone()), LONGHAND_LIGHT_NAME, "the current theme is first");

    cx.simulate_keystrokes("down down");
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| active(cx).name.clone()), LONGHAND_DARK_NAME, "previewed");
    cx.read(|cx| assert!(cx.theme().is_dark()));

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!cx.update(gpui_kit::component::WindowExt::has_active_dialog));
    assert_eq!(cx.read(|cx| active(cx).name.clone()), LONGHAND_LIGHT_NAME, "restored");
    cx.read(|cx| {
        assert!(!cx.theme().is_dark());
        assert_eq!(cx.global::<Config>().theme.name, None, "nothing saved");
    });
}

#[gpui::test]
fn reopening_keeps_theme_order_and_selects_the_current_row(cx: &mut TestAppContext) {
    init(cx);
    let cx = window(cx);
    cx.update(open_picker);
    cx.run_until_parked();
    let initial = crate::picker::testing::rows(cx);
    cx.simulate_keystrokes("down down");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| active(cx).name.clone()), LONGHAND_DARK_NAME);
    cx.update(open_picker);
    cx.run_until_parked();
    assert_eq!(crate::picker::testing::rows(cx), initial);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| active(cx).name.clone()), LONGHAND_DARK_NAME);
}

#[gpui::test]
fn picking_a_theme_keeps_and_saves_it(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    cx.update(|cx| cx.set_global(ConfigDir(Some(dir.path().to_path_buf()))));
    let cx = window(cx);
    cx.update(open_picker);
    cx.run_until_parked();
    cx.simulate_input("gruvbox dark hard");
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| active(cx).name.clone()), "Gruvbox Dark Hard", "previewed while typing");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| active(cx).name.clone()), "Gruvbox Dark Hard");
    cx.read(|cx| assert_eq!(cx.global::<Config>().theme.name.as_deref(), Some("Gruvbox Dark Hard")));
    let saved = fs::read_to_string(dir.path().join("config.toml")).unwrap();
    assert_eq!(saved, "[theme]\nname = \"Gruvbox Dark Hard\"\n");
    assert_eq!(crate::config::load(Some(dir.path())).0.theme.name.as_deref(), Some("Gruvbox Dark Hard"));
}

#[gpui::test]
fn scrollbars_are_always_shown_and_survive_theme_changes(cx: &mut TestAppContext) {
    use gpui_kit::component::scroll::ScrollbarMode;

    init(cx);
    cx.read(|cx| {
        assert_eq!(cx.theme().scrollbar_mode, ScrollbarMode::Always);
        assert_eq!(gpui_kit::base::Theme::global(cx).scrollbar.mode(), ScrollbarMode::Always);
    });
    let dark = cx.read(|_| find(LONGHAND_DARK_NAME)).expect("Longhand Dark");
    cx.update(|cx| apply(&dark, cx));
    cx.read(|cx| {
        assert_eq!(cx.theme().scrollbar_mode, ScrollbarMode::Always);
        assert_eq!(gpui_kit::base::Theme::global(cx).scrollbar.mode(), ScrollbarMode::Always);
    });
}
