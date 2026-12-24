//! Tests of Settings › Key bindings on a real `keymap.toml`: recording keys
//! for a binding, conflicts, removing and resetting, finding by key, and
//! editing a preset that isn't the active one.

use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};

use super::KeyBindingsView;
use super::record::Target;
use crate::config::{Config, Preset};
use crate::keymap::layers::Origin;
use crate::keymap::table::{Conflict, State};
use crate::settings::{ConfigSource, SettingsView};

/// Settings in a fresh configuration folder, at Key bindings filtered by
/// `query`; the folder, the page and the window.
fn setup<'a>(
    query: &str,
    cx: &'a mut TestAppContext,
) -> (tempfile::TempDir, Entity<SettingsView>, Entity<KeyBindingsView>, &'a mut VisualTestContext) {
    let dir = tempfile::tempdir().unwrap();
    let config_dir = dir.path().to_path_buf();
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(Config::default(), Some(config_dir), cx);
        cx.set_reduce_motion(true);
    });
    let slot = Rc::new(std::cell::RefCell::new(None));
    let (_, cx) = cx.add_window_view({
        let slot = slot.clone();
        let query = query.to_owned();
        move |window, cx| {
            let view = cx.new(|cx| SettingsView::new(Rc::new(ConfigSource), None, window, cx));
            view.update(cx, |view, cx| view.show_bindings(&query, window, cx));
            *slot.borrow_mut() = Some(view.clone());
            gpui_kit::base::Root::new(view, window, cx)
        }
    });
    cx.run_until_parked();
    let settings = slot.borrow_mut().take().unwrap();
    let page = settings.read_with(cx, |view, _| view.bindings()).unwrap();
    (dir, settings, page, cx)
}

fn keymap_text(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("keymap.toml")).unwrap_or_default()
}

fn record(page: &Entity<KeyBindingsView>, target: Target, cx: &mut VisualTestContext) {
    page.update_in(cx, |page, window, cx| page.start_recording(target, window, cx));
    cx.run_until_parked();
}

const SAVE: Target = Target::Binding { command: "workspace::Save", replacing: None };

#[gpui::test]
fn the_page_lists_commands_with_their_keys(cx: &mut TestAppContext) {
    let (_dir, _, page, cx) = setup("save", cx);
    page.read_with(cx, |page, _| {
        assert_eq!(page.visible().first().map(|c| c.name), Some("workspace::Save"));
        assert_eq!(page.preset(), Preset::Standard, "the active preset");
        let save = page.table().bindings_of("workspace::Save");
        assert_eq!(save.first().map(|s| s.keys.as_str()), Some("Ctrl+S"));
    });
}

#[gpui::test]
fn recorded_keys_are_saved_to_keymap_toml(cx: &mut TestAppContext) {
    let (dir, _, page, cx) = setup("save", cx);
    record(&page, SAVE, cx);
    cx.simulate_keystrokes("ctrl-alt-shift-f9 enter");
    page.read_with(cx, |page, _| {
        let review = page.recording.as_ref().and_then(|r| r.review.as_ref()).expect("reviewing the keys");
        assert_eq!(review.keys, "ctrl-alt-shift-f9");
        assert_eq!(review.context.as_deref(), Some("Workspace"), "the command's usual context");
        assert_eq!(review.conflicts, []);
    });
    assert_eq!(keymap_text(dir.path()), "", "nothing is written before Save");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        keymap_text(dir.path()),
        "[[section]]\ncontext = \"Workspace\"\npreset = \"standard\"\n\n[section.bindings]\n\"ctrl-alt-shift-f9\" = \"workspace::Save\"\n"
    );
    page.read_with(cx, |page, _| {
        assert!(page.recording.is_none());
        let save = page.table().bindings_of("workspace::Save");
        assert!(save.iter().any(|s| s.keys == "Ctrl+Alt+Shift+F9" && s.origin == Origin::Mine(Some(Preset::Standard))));
        assert!(page.table().is_changed("workspace::Save"));
    });
    // The keymap follows at once.
    let bound = cx.update(|_, cx| {
        let action = cx.build_action("workspace::Save", None).unwrap();
        cx.key_bindings().borrow().bindings_for_action(action.as_ref()).any(|b| crate::keys::format_binding(b) == "Ctrl+Alt+Shift+F9")
    });
    assert!(bound);
}

#[gpui::test]
fn conflicts_are_shown_and_escape_saves_nothing(cx: &mut TestAppContext) {
    let (dir, _, page, cx) = setup("save", cx);
    record(&page, SAVE, cx);
    cx.simulate_keystrokes("ctrl-n enter");
    page.read_with(cx, |page, _| {
        let review = page.recording.as_ref().and_then(|r| r.review.as_ref()).unwrap();
        assert!(
            review.conflicts.iter().any(|c| matches!(c, Conflict::Takes { command, .. } if command == "workspace::NewDocument")),
            "{:?}",
            review.conflicts
        );
    });
    cx.simulate_keystrokes("escape");
    page.read_with(cx, |page, _| assert!(page.recording.is_none()));
    assert_eq!(keymap_text(dir.path()), "");
    // Escape while keys are recorded cancels too, and isn't recorded.
    record(&page, SAVE, cx);
    cx.simulate_keystrokes("escape");
    page.read_with(cx, |page, _| assert!(page.recording.is_none()));
}

#[gpui::test]
fn removing_a_presets_binding_and_resetting(cx: &mut TestAppContext) {
    let (dir, _, page, cx) = setup("save", cx);
    let entry = page.read_with(cx, |page, _| page.table().bindings_of("workspace::Save").first().map(|s| s.entry)).unwrap();
    page.update(cx, |page, cx| page.remove(entry, cx));
    assert_eq!(
        keymap_text(dir.path()),
        "[[section]]\ncontext = \"Workspace\"\npreset = \"standard\"\n\n[section.bindings]\n\"ctrl-s\" = false\n"
    );
    page.read_with(cx, |page, _| {
        assert_eq!(page.table().bindings_of("workspace::Save").first().map(|s| s.state.clone()), Some(State::Removed));
        assert_eq!(page.changed_count(), 1);
    });
    assert_eq!(cx.update(|_, cx| crate::keys::keys_for_name("workspace::Save", cx)), None, "unbound at once");
    page.update(cx, |page, cx| page.reset("workspace::Save", cx));
    assert_eq!(keymap_text(dir.path()), "");
    assert_eq!(cx.update(|_, cx| crate::keys::keys_for_name("workspace::Save", cx)).as_deref(), Some("Ctrl+S"));
}

#[gpui::test]
fn finding_commands_by_their_keys(cx: &mut TestAppContext) {
    let (_dir, _, page, cx) = setup("", cx);
    record(&page, Target::Find, cx);
    cx.simulate_keystrokes("ctrl-alt-v");
    // A pause ends the recording.
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    page.read_with(cx, |page, _| {
        assert_eq!(page.find_keys.as_deref(), Some(&["ctrl-alt-v".to_owned()][..]));
        let names: Vec<&str> = page.visible().iter().map(|c| c.name).collect();
        assert!(names.contains(&"workspace::OpenTimeline") && names.contains(&"workspace::OpenProgress"), "{names:?}");
        assert!(names.contains(&"workspace::OpenFindings") && names.contains(&"workspace::OpenStoryView"), "{names:?}");
        assert!(!names.contains(&"workspace::Save"));
    });
    cx.simulate_keystrokes("escape");
    page.read_with(cx, |page, _| {
        assert!(page.find_keys.is_none());
        assert!(page.visible().len() > 100, "every command again");
    });
}

#[gpui::test]
fn another_presets_keys_are_edited_on_their_own(cx: &mut TestAppContext) {
    let (dir, _, page, cx) = setup("save", cx);
    page.update(cx, |page, cx| page.set_preset(Preset::Helix, cx));
    record(&page, SAVE, cx);
    // The leader key starts a sequence: written as `leader`.
    cx.simulate_keystrokes("space w enter enter");
    assert_eq!(
        keymap_text(dir.path()),
        "[[section]]\ncontext = \"Workspace\"\npreset = \"helix\"\n\n[section.bindings]\n\"leader w\" = \"workspace::Save\"\n"
    );
    page.read_with(cx, |page, _| assert!(page.table().is_changed("workspace::Save")));
    // The active Standard keymap doesn't have it.
    let in_standard = cx.update(|_, cx| {
        let action = cx.build_action("workspace::Save", None).unwrap();
        cx.key_bindings().borrow().bindings_for_action(action.as_ref()).count()
    });
    assert_eq!(in_standard, 1, "only Ctrl+S");
}

#[gpui::test]
fn a_broken_keymap_toml_is_read_only(cx: &mut TestAppContext) {
    let (dir, _, page, cx) = setup("save", cx);
    std::fs::write(dir.path().join("keymap.toml"), "[[section]\n").unwrap();
    cx.update(|_, cx| crate::settings::reload(cx));
    cx.run_until_parked();
    page.read_with(cx, |page, _| assert!(page.problem.is_some()));
    record(&page, SAVE, cx);
    page.read_with(cx, |page, _| assert!(page.recording.is_none(), "no recording while the file is broken"));
    assert_eq!(keymap_text(dir.path()), "[[section]\n");
}

#[gpui::test]
fn settings_search_names_the_commands_it_matches(cx: &mut TestAppContext) {
    let (_dir, settings, _, cx) = setup("", cx);
    let (count, titles) = cx.update(|_, cx| KeyBindingsView::matches("checkpoint", cx));
    assert!(count >= 1);
    assert_eq!(titles.first().map(AsRef::as_ref), Some("Checkpoint…"));
    settings.update_in(cx, |view, window, cx| view.set_query("checkpoint", window, cx));
    cx.run_until_parked();
    settings.read_with(cx, |view, _| assert!(view.visible().is_empty(), "no setting matches"));
}

#[gpui::test]
fn the_keyboard_goes_from_settings_search_to_a_recording(cx: &mut TestAppContext) {
    let (dir, settings, page, cx) = setup("", cx);
    settings.update_in(cx, |view, window, cx| view.focus(window, cx));
    // Down from Settings' search goes to the page's filter, then the rows.
    cx.simulate_keystrokes("down down down enter");
    page.read_with(cx, |page, _| {
        let recording = page.recording.as_ref().expect("Enter on a row records keys");
        assert_eq!(recording.target, Target::Binding { command: page.visible()[1].name, replacing: None });
    });
    cx.simulate_keystrokes("ctrl-alt-shift-f11 enter enter");
    let name = page.read_with(cx, |page, _| page.visible()[1].name);
    assert!(keymap_text(dir.path()).contains(&format!("\"ctrl-alt-shift-f11\" = \"{name}\"")), "{}", keymap_text(dir.path()));
}
