//! Tests for color themes in the app.
use std::fs;
use std::path::Path;

use gpui::{AppContext as _, TestAppContext, VisualTestContext, WindowAppearance};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{Context, FocusHandle, InteractiveElement as _, IntoElement, Render, Styled as _, Window, div};
use longhand_theme::{Collection, LONGHAND_DARK_NAME, LONGHAND_LIGHT_NAME};

// Not `use super::*`: that would import GPUI's `test` attribute through
// `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
use super::{
    ThemeState, active, appearance_changed, apply, bundled, configured_name, find, hsla, import, kit_config, list,
    open_picker, semantic_color, set_user_dir, take_problems,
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
    cx.read(|cx| {
        assert_eq!(find("Gruvbox Dark Hard", cx).unwrap().name, "Gruvbox Dark Hard");
        assert_eq!(find("gruvbox_dark_hard", cx).unwrap().name, "Gruvbox Dark Hard");
        assert_eq!(find("longhand dark", cx).unwrap().name, LONGHAND_DARK_NAME);
        assert_eq!(find("Gruvbox Dark", cx).unwrap().name, "Gruvbox", "Ghostty's name for it");
        assert_eq!(find("Kanagawa Wave", cx).unwrap().name, "Kanagawa");
        assert!(find("No Such Theme", cx).is_none());
    });
}

/// Every bundled theme becomes a GPUI Kit theme with the colors derived
/// for it: no key GPUI Kit doesn't know, none it drops.
#[gpui::test]
fn every_bundled_theme_applies(cx: &mut TestAppContext) {
    init(cx);
    assert!(bundled().len() > 40, "{}", bundled().len());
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
    let nord = cx.read(|cx| find("Nord", cx).unwrap());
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

const USER_THEME: &str = "name = \"Gruvbox\"\nauthor = \"Me\"\n[colors]\nbackground = \"#000000\"\nforeground = \"#ffffff\"\n\
                          [overrides]\n\"tab_bar.bg\" = \"#111111\"\n";

#[gpui::test]
fn the_writers_themes_load_and_win(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("mine.toml"), USER_THEME).unwrap();
    fs::write(dir.path().join("broken.toml"), "name = \"Broken\"\n").unwrap();
    fs::write(dir.path().join("notes.txt"), "not a theme").unwrap();
    cx.update(|cx| set_user_dir(Some(dir.path().to_path_buf()), cx));

    let problems = cx.update(take_problems);
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert!(problems.iter().any(|p| p.contains("broken.toml") && p.contains("skipped")), "{problems:?}");
    assert!(problems.iter().any(|p| p.contains("tab_bar.bg")), "{problems:?}");
    cx.read(|cx| {
        assert_eq!(find("Gruvbox", cx).unwrap().author.as_deref(), Some("Me"), "the writer's wins");
        let listed = list(cx);
        let gruvboxes: Vec<_> = listed.iter().filter(|l| l.name.as_ref() == "Gruvbox").collect();
        assert_eq!(gruvboxes.len(), 1, "listed once");
        assert_eq!(gruvboxes[0].collection, Collection::User);
        assert_eq!(gruvboxes[0].detail(), "Dark · Your themes");
        let nord = listed.iter().find(|l| l.name.as_ref() == "Nord").unwrap();
        assert_eq!(nord.detail(), "Dark", "not where it was taken from");
        assert!(cx.global::<ThemeState>().user.iter().all(|(t, _)| t.name != "Broken"));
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

fn import_fixture(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path
}

#[gpui::test]
fn importing_converts_writes_and_applies(cx: &mut TestAppContext) {
    init(cx);
    let config = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    cx.update(|cx| {
        cx.set_global(ConfigDir(Some(config.path().to_path_buf())));
        set_user_dir(Some(config.path().join("themes")), cx);
    });

    // A Helix theme inheriting from a bundled one.
    let helix =
        import_fixture(files.path(), "my_gruvbox.toml", "inherits = \"gruvbox\"\n[palette]\nbg0 = \"#101010\"\n");
    let message = cx.update(|cx| import(&helix, cx)).unwrap();
    assert!(message.contains("“My Gruvbox” (Helix theme)"), "{message}");
    let written = config.path().join("themes/my-gruvbox.toml");
    let text = fs::read_to_string(&written).unwrap();
    assert!(text.starts_with("# Imported by Longhand from a Helix theme"), "{text}");
    let theme = longhand_theme::Theme::parse(&text).unwrap();
    assert_eq!(theme.colors.background.to_hex(), "#101010");
    assert_eq!(cx.read(|cx| active(cx).name.clone()), "My Gruvbox", "applied");
    cx.read(|cx| {
        assert_eq!(cx.theme().background, hsla(theme.colors.background));
        assert_eq!(cx.global::<Config>().theme.name.as_deref(), Some("My Gruvbox"));
        assert!(list(cx).iter().any(|l| l.name.as_ref() == "My Gruvbox" && l.collection == Collection::User));
    });

    // A kitty theme, and one that is no theme at all.
    let kitty =
        import_fixture(files.path(), "paper.conf", "## name: Paper Ink\nbackground #f8f4e8\nforeground #202020\n");
    cx.update(|cx| import(&kitty, cx)).unwrap();
    assert!(config.path().join("themes/paper-ink.toml").is_file());
    cx.read(|cx| assert!(!cx.theme().is_dark()));
    let junk = import_fixture(files.path(), "junk.txt", "hello\n");
    let err = cx.update(|cx| import(&junk, cx)).unwrap_err();
    assert!(err.contains("not a Helix, kitty, Ghostty or Longhand theme"), "{err}");
    assert_eq!(cx.read(|cx| active(cx).name.clone()), "Paper Ink", "unchanged by a failed import");

    // Both load again on the next start.
    let (user, problems) = super::load_user_themes(&config.path().join("themes"));
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(user.iter().map(|(t, _)| t.name.as_str()).collect::<Vec<_>>(), ["My Gruvbox", "Paper Ink"]);
}

#[gpui::test]
fn importing_needs_somewhere_to_keep_themes(cx: &mut TestAppContext) {
    init(cx);
    let err = cx.update(|cx| import(Path::new("/nonexistent/theme.conf"), cx)).unwrap_err();
    assert!(err.contains("configuration directory"), "{err}");
}

#[gpui::test]
fn scrollbars_are_always_shown_and_survive_theme_changes(cx: &mut TestAppContext) {
    use gpui_kit::component::scroll::ScrollbarMode;

    init(cx);
    cx.read(|cx| {
        assert_eq!(cx.theme().scrollbar_mode, ScrollbarMode::Always);
        assert_eq!(gpui_kit::base::Theme::global(cx).scrollbar.mode(), ScrollbarMode::Always);
    });
    let dark = cx.read(|cx| find(LONGHAND_DARK_NAME, cx)).expect("Longhand Dark");
    cx.update(|cx| apply(&dark, cx));
    cx.read(|cx| {
        assert_eq!(cx.theme().scrollbar_mode, ScrollbarMode::Always);
        assert_eq!(gpui_kit::base::Theme::global(cx).scrollbar.mode(), ScrollbarMode::Always);
    });
}
