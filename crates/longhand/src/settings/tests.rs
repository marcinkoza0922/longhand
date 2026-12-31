//! Tests for Settings: the registry against `config.toml`'s types and the
//! manual, and the view working on a real `config.toml`.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};

use super::keys::{keys_of, keys_under};
use super::registry::{self, Control, Scope, Setting};
use super::source::{ConfigSource, SettingsSource as _, to_table, with_value};
use super::{ConfigProblem, SettingsEvent, SettingsView, file};
use crate::config::Config;

mod novel;

fn setting(key: &str) -> &'static Setting {
    registry::find(Scope::Config, key).unwrap()
}

#[test]
fn startup_view_is_an_all_projects_preference() {
    // Older projects can still contain [startup], but it is ignored (docs/spec/workspace.md#ui-003).
    let startup = setting("startup.open");
    assert!(startup.description.contains("every project"));
    assert!(registry::find(Scope::Novel, startup.key).is_none());
}

#[test]
fn the_registry_names_every_key_config_toml_accepts() {
    let accepted = keys_of::<Config>();
    assert!(accepted.iter().any(|k| k == "prose.size"), "{accepted:?}");
    assert!(accepted.iter().any(|k| k == "images.downscale"), "{accepted:?}");
    let registered: Vec<&str> = registry::settings(Scope::Config).iter().map(|s| s.key).collect();
    for key in &accepted {
        assert!(registered.contains(&key.as_str()), "config.toml takes `{key}`, which has no entry in the settings registry");
    }
    for key in &registered {
        assert!(accepted.iter().any(|a| a == key), "the settings registry has `{key}`, which config.toml doesn't take");
    }
    let mut unique = registered.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), registered.len(), "a key is in the registry twice");
}

#[test]
fn keys_are_read_from_nested_types() {
    // As Project settings read `longhand.toml`'s sections (`tests/novel.rs`).
    let keys = keys_under::<longhand_core::manifest::Versioning>("versioning");
    assert_eq!(keys, ["versioning.max_file_mb", "versioning.max_binaries_mb", "versioning.allow_large", "versioning.auto_push"]);
}

#[test]
fn defaults_and_choices_are_what_config_toml_takes() {
    let defaults = to_table(&Config::default());
    for s in registry::settings(Scope::Config) {
        assert_eq!(s.scope, Scope::Config, "{}", s.key);
        let actual = file::get(&defaults, s.key);
        assert!(s.default.is(actual), "{}: the registry's default is {:?}, Config's {actual:?}", s.key, s.default);
        match &s.control {
            Control::Choice(choices) => {
                for choice in *choices {
                    if let Err(e) = with_value(&Config::default(), s.key, choice.value.to_value()) {
                        panic!("{}: “{}” isn't taken: {e}", s.key, choice.label);
                    }
                }
            }
            Control::Number(range) => {
                for n in [range.min, range.max] {
                    let value =
                        if range.integer { toml::Value::Integer(n.round().to_string().parse().unwrap()) } else { toml::Value::Float(n) };
                    if let Err(e) = with_value(&Config::default(), s.key, Some(value)) {
                        panic!("{}: {n} isn't taken: {e}", s.key);
                    }
                }
            }
            Control::Switch
            | Control::Text { .. }
            | Control::Line { .. }
            | Control::Lines { .. }
            | Control::Multiline { .. }
            | Control::Guidelines
            | Control::Date
            | Control::Key
            | Control::Theme { .. }
            | Control::Font { .. }
            | Control::Options { .. }
            | Control::Folder
            | Control::Cover
            | Control::Fields | Control::Templates | Control::Levels | Control::World
            | Control::Rules { .. } => {}
        }
    }
}

#[test]
fn every_setting_links_to_a_section_of_the_manual() {
    for s in registry::settings(Scope::Config).iter().chain(registry::settings(Scope::Novel)) {
        let (file, anchor) = s.manual.split_once('#').unwrap_or((s.manual, ""));
        let chapter = crate::manual::chapter_index(file).unwrap_or_else(|| panic!("{}: no chapter {file}", s.key));
        if !anchor.is_empty() {
            let source = crate::manual::chapters()[chapter].source;
            assert!(
                crate::manual::headings(source).iter().any(|h| h.anchor == anchor),
                "{}: {file} has no section #{anchor}",
                s.key
            );
        }
    }
}

#[test]
fn the_configuration_chapter_says_where_each_setting_is() {
    let chapter = crate::manual::chapter_index("configuration.md").unwrap();
    let source = crate::manual::chapters()[chapter].source;
    for s in registry::settings(Scope::Config).iter().chain(registry::settings(Scope::Novel)) {
        assert!(source.contains(&s.place()), "configuration.md doesn't say “{}” for `{}`", s.place(), s.key);
    }
}

// ---- The view --------------------------------------------------------------

/// A Settings view on `config.toml` in a fresh configuration directory, and
/// the events it sends.
fn setup(
    cx: &mut TestAppContext,
) -> (tempfile::TempDir, Entity<SettingsView>, Rc<RefCell<Vec<SettingsEvent>>>, &mut VisualTestContext) {
    let dir = tempfile::tempdir().unwrap();
    let config_dir = dir.path().to_path_buf();
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(Config::default(), Some(config_dir), cx);
        cx.set_reduce_motion(true);
    });
    let slot = Rc::new(RefCell::new(None));
    let events = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let (slot, events) = (slot.clone(), events.clone());
        move |window, cx| {
            let view = cx.new(|cx| SettingsView::new(Rc::new(ConfigSource), None, window, cx));
            cx.subscribe(&view, move |_, _, event: &SettingsEvent, _| events.borrow_mut().push(event.clone())).detach();
            view.update(cx, |view, cx| view.focus(window, cx));
            *slot.borrow_mut() = Some(view.clone());
            gpui_kit::base::Root::new(view, window, cx)
        }
    });
    cx.run_until_parked();
    let view = slot.borrow_mut().take().unwrap();
    (dir, view, events, cx)
}

fn config(cx: &mut VisualTestContext) -> Config {
    cx.update(|_, cx| cx.global::<Config>().clone())
}

fn file_text(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("config.toml")).unwrap_or_default()
}

#[gpui::test]
fn a_switch_writes_config_toml_and_reset_removes_it(cx: &mut TestAppContext) {
    let (dir, view, _, cx) = setup(cx);
    std::fs::write(dir.path().join("config.toml"), "# Mine\n[editor]\ntypewriter = true # yes\n").unwrap();
    cx.update(|_, cx| super::reload(cx));
    assert!(config(cx).editor.typewriter);

    view.update_in(cx, |view, window, cx| view.activate(setting("editor.autocorrect"), window, cx));
    assert!(!config(cx).editor.autocorrect, "applied at once");
    assert_eq!(file_text(dir.path()), "# Mine\n[editor]\ntypewriter = true # yes\nautocorrect = false\n", "comments kept");

    view.update(cx, |view, cx| view.write(setting("editor.autocorrect"), None, cx));
    assert!(config(cx).editor.autocorrect);
    assert_eq!(file_text(dir.path()), "# Mine\n[editor]\ntypewriter = true # yes\n");

    // Choosing the default removes the key too.
    view.update(cx, |view, cx| view.write(setting("editor.typewriter"), Some(toml::Value::Boolean(false)), cx));
    assert_eq!(file_text(dir.path()), "# Mine\n[editor]\n");
}

#[gpui::test]
fn numbers_out_of_range_are_refused(cx: &mut TestAppContext) {
    let (dir, view, _, cx) = setup(cx);
    view.update_in(cx, |view, window, cx| view.activate(setting("prose.size"), window, cx));
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("100");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    view.read_with(cx, |view, _| assert_eq!(view.error("prose.size").as_deref(), Some("Between 8 and 72")));
    assert_eq!(config(cx).prose.size, 17.);
    assert_eq!(file_text(dir.path()), "");

    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("19.5");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    view.read_with(cx, |view, _| assert_eq!(view.error("prose.size"), None));
    assert_eq!(config(cx).prose.size, 19.5);
    assert_eq!(file_text(dir.path()), "[prose]\nsize = 19.5\n");
}

#[gpui::test]
fn line_length_can_be_fixed_at_the_old_default_and_cleared_to_auto(cx: &mut TestAppContext) {
    let (dir, view, _, cx) = setup(cx);
    let length = setting("prose.measure");
    view.update_in(cx, |view, window, cx| view.activate(length, window, cx));
    cx.simulate_input("70");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(config(cx).prose.measure, Some(70.));
    assert!(file_text(dir.path()).contains("measure = 70"));

    view.update_in(cx, |view, window, cx| view.activate(length, window, cx));
    cx.simulate_keystrokes("ctrl-a backspace enter");
    cx.run_until_parked();
    assert_eq!(config(cx).prose.measure, None);
    assert!(!file_text(dir.path()).contains("measure"));
}

#[gpui::test]
fn search_ranks_settings_and_escape_clears_then_goes_back(cx: &mut TestAppContext) {
    let (_dir, view, events, cx) = setup(cx);
    cx.simulate_input("leading");
    cx.run_until_parked();
    view.read_with(cx, |view, _| assert_eq!(view.visible().first().map(|s| s.name), Some("Line height")));

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert_eq!(view.query(), "");
        assert_eq!(view.visible().first().map(|s| s.key), Some("theme.name"), "the page is back");
    });
    assert!(events.borrow().is_empty());
    cx.simulate_keystrokes("escape");
    assert_eq!(*events.borrow(), [SettingsEvent::Back]);

    // No match: Enter hands the query to Search the manual.
    cx.simulate_input("zzqx");
    cx.simulate_keystrokes("enter");
    assert_eq!(events.borrow().last(), Some(&SettingsEvent::SearchManual("zzqx".into())));
}

#[gpui::test]
fn down_moves_into_the_results_and_enter_flips_a_switch(cx: &mut TestAppContext) {
    let (_dir, _view, _, cx) = setup(cx);
    cx.simulate_input("typewriter");
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert!(config(cx).editor.typewriter);
    cx.simulate_keystrokes("enter");
    assert!(!config(cx).editor.typewriter, "Enter again flips it back");
}

#[gpui::test]
fn the_leader_key_records_a_key_press(cx: &mut TestAppContext) {
    let (dir, view, events, cx) = setup(cx);
    view.update_in(cx, |view, window, cx| view.activate(setting("keymap.leader"), window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-g");
    cx.run_until_parked();
    assert_eq!(config(cx).keymap.leader, "ctrl-g");
    assert_eq!(file_text(dir.path()), "[keymap]\nleader = \"ctrl-g\"\n");

    // Escape leaves it as it was, and doesn't go back.
    view.update_in(cx, |view, window, cx| view.activate(setting("keymap.leader"), window, cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(config(cx).keymap.leader, "ctrl-g");
    assert!(events.borrow().is_empty());
}

#[gpui::test]
fn a_broken_file_makes_settings_read_only_until_start_over(cx: &mut TestAppContext) {
    let (dir, view, _, cx) = setup(cx);
    std::fs::write(dir.path().join("config.toml"), "[prose]\nsize = 20\n").unwrap();
    cx.update(|_, cx| super::reload(cx));
    assert_eq!(config(cx).prose.size, 20., "a change outside the app is followed");

    let broken = "[prose]\nsize = 21\nsiez = 3\n";
    std::fs::write(dir.path().join("config.toml"), broken).unwrap();
    cx.update(|_, cx| super::reload(cx));
    let problem = cx.update(|_, cx| cx.global::<ConfigProblem>().0.clone()).unwrap();
    assert!(problem.contains("siez"), "{problem}");
    assert_eq!(config(cx).prose.size, 20., "the settings stay as they were");

    view.update_in(cx, |view, window, cx| view.activate(setting("editor.typewriter"), window, cx));
    assert!(!config(cx).editor.typewriter, "read-only");
    assert!(cx.update(|_, cx| ConfigSource.write("editor.typewriter", Some(true.into()), cx)).is_err());
    assert_eq!(file_text(dir.path()), broken, "what the writer typed is kept");

    view.update(cx, |view, cx| view.start_over(cx));
    assert_eq!(std::fs::read_to_string(dir.path().join("config.toml.broken")).unwrap(), broken);
    assert!(!dir.path().join("config.toml").exists());
    assert_eq!(config(cx), Config::default());
    assert!(cx.update(|_, cx| cx.global::<ConfigProblem>().0.is_none()));
    view.update_in(cx, |view, window, cx| view.activate(setting("editor.typewriter"), window, cx));
    assert!(config(cx).editor.typewriter, "writable again");
}

#[gpui::test]
fn a_choice_opens_a_dropdown(cx: &mut TestAppContext) {
    let (dir, view, _, cx) = setup(cx);
    view.update_in(cx, |view, window, cx| view.show_page("Keyboard", window, cx));
    cx.run_until_parked();
    view.update_in(cx, |view, window, cx| view.activate(setting("keymap.preset"), window, cx));
    cx.run_until_parked();
    // Standard, Helix, Vim: from Standard, two down.
    cx.simulate_keystrokes("down down enter");
    cx.run_until_parked();
    assert_eq!(config(cx).keymap.preset, crate::config::Preset::Vim);
    assert_eq!(file_text(dir.path()), "[keymap]\npreset = \"vim\"\n");
    let row = view.read_with(cx, |view, _| view.row_focus("keymap.preset"));
    cx.update(|window, _| assert!(row.is_some_and(|row| row.is_focused(window)), "the keyboard is back on the row"));
}

#[gpui::test]
fn page_appearance_is_a_personal_preference(cx: &mut TestAppContext) {
    let (dir, view, _, cx) = setup(cx);
    view.update_in(cx, |view, window, cx| view.activate(setting("prose.page"), window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("down down enter");
    cx.run_until_parked();
    let (saved, problem) = crate::config::load(Some(dir.path()));
    assert_eq!(problem, None);
    assert_eq!(saved.prose.page, crate::config::PageAppearance::Sepia);
    assert_eq!(config(cx).prose.page, saved.prose.page);
    assert_eq!(cx.update(|_, cx| crate::theme::document::current(cx).page.to_hex()), "#f5ead3");
}

#[gpui::test]
fn clicking_a_page_leaves_the_keyboard_in_the_search_field(cx: &mut TestAppContext) {
    let (_dir, view, _, cx) = setup(cx);
    let search = view.read_with(cx, |view, cx| view.search_focus(cx));
    cx.update(|window, _| assert!(search.is_focused(window)));
    let page = cx.debug_bounds("settings-page-Keyboard").expect("the Keyboard page is listed");
    cx.simulate_click(page.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.page()), "Keyboard");
    cx.update(|window, _| assert!(search.is_focused(window), "the search field kept the keyboard throughout"));
}

#[gpui::test]
fn a_font_not_installed_is_still_shown_and_can_be_put_back(cx: &mut TestAppContext) {
    let (dir, view, _, cx) = setup(cx);
    let (font, absent) = registry::settings(Scope::Config)
        .iter()
        .find_map(|s| if let Control::Font { absent } = s.control { Some((s, absent)) } else { None })
        .expect("a font setting");
    view.update_in(cx, |view, window, cx| {
        view.show_page(font.page, window, cx);
        view.write(font, Some(toml::Value::String("Nonesuch Serif".into())), cx);
    });
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, cx| view.dropdown_title(font.key, cx)).as_deref(), Some("Nonesuch Serif"));
    view.update_in(cx, |view, window, cx| view.activate(font, window, cx));
    cx.run_until_parked();
    cx.simulate_input(absent);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, cx| view.value(font, cx)), None, "{}", file_text(dir.path()));
    assert_eq!(view.read_with(cx, |view, cx| view.dropdown_title(font.key, cx)).as_deref(), Some(absent));
}

#[gpui::test]
fn a_theme_is_previewed_and_escape_puts_it_back(cx: &mut TestAppContext) {
    let (dir, view, _, cx) = setup(cx);
    let before = cx.update(|_, cx| crate::theme::active(cx).name.clone());
    view.update_in(cx, |view, window, cx| view.activate(setting("theme.name"), window, cx));
    cx.run_until_parked();
    cx.simulate_input("gruvbox dark hard");
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| crate::theme::active(cx).name.clone()), "Gruvbox Dark Hard", "previewed");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(cx.update(|_, cx| crate::theme::active(cx).name.clone()), before);
    assert_eq!(file_text(dir.path()), "");

    view.update_in(cx, |view, window, cx| view.activate(setting("theme.name"), window, cx));
    cx.run_until_parked();
    cx.simulate_input("gruvbox dark hard");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(config(cx).theme.name.as_deref(), Some("Gruvbox Dark Hard"));
    assert_eq!(file_text(dir.path()), "[theme]\nname = \"Gruvbox Dark Hard\"\n");
}

#[gpui::test]
fn the_system_serif_is_the_choice_after_the_bundled_font(cx: &mut TestAppContext) {
    let (_dir, view, _, cx) = setup(cx);
    let font = setting("prose.font");
    view.update_in(cx, |v, window, cx| v.show_page(font.page, window, cx));
    cx.run_until_parked();
    let label = |cx: &mut VisualTestContext| view.read_with(cx, |v, cx| v.dropdown_title(font.key, cx));
    assert_eq!(label(cx).as_deref(), Some("Source Serif 4"));
    view.update_in(cx, |v, window, cx| v.activate(font, window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert_eq!(config(cx).prose.font.as_deref(), Some("system-serif"));
    assert_eq!(label(cx).as_deref(), Some("The system's serif"));
}

#[gpui::test]
fn default_project_folder_persists_and_resets(cx: &mut TestAppContext) {
    let (dir, view, _, cx) = setup(cx);
    let folder = dir.path().to_path_buf();
    cx.simulate_input("default project folder");
    cx.run_until_parked();
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    cx.simulate_path_prompt_response(|_| Some(vec![folder.clone()]));
    cx.run_until_parked();
    assert_eq!(config(cx).startup.projects_dir, Some(folder.clone()));
    assert_eq!(crate::config::load(Some(dir.path())).0.startup.projects_dir, Some(folder));
    view.update(cx, |view, cx| view.reset(setting("startup.projects_dir"), cx));
    assert_eq!(config(cx).startup.projects_dir, None);
}
