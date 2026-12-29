//! The menu bar in the window: F10, Alt alone and Alt-letters, the letters
//! underlined only while Alt is held, keys from the
//! active keymap, items greyed out where they can't run, Close Project and
//! Open Recent, and the welcome screen's Help menu.

use std::path::Path;

use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_kit::SharedString;
use longhand_core::Project;

use crate::app::{LonghandApp, Screen};
use crate::config::{Config, Preset};
use crate::ui_state::UiStateStore;

mod panels;
mod selection;

/// Longhand in a window with GPUI Kit's root view, on the welcome screen
/// or with `project` open; projects keep no UI state.
fn open<'a>(
    preset: Preset,
    project: Option<&Path>,
    cx: &'a mut TestAppContext,
) -> (Entity<LonghandApp>, &'a mut VisualTestContext) {
    let mut config = Config::default();
    config.keymap.preset = preset;
    open_with_config(config, project, cx)
}

fn open_with_config<'a>(
    config: Config,
    project: Option<&Path>,
    cx: &'a mut TestAppContext,
) -> (Entity<LonghandApp>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(config, None, cx);
        cx.set_reduce_motion(true);
    });
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let project = project.map(Path::to_path_buf);
    let (_, cx) = cx.add_window_view({
        let slot = slot.clone();
        move |window, cx| {
            let app = cx.new(|cx| {
                let mut app = LonghandApp::new(None, window, cx);
                app.ui_state = |_| UiStateStore::none();
                if let Some(project) = &project {
                    app.open_path(project, window, cx);
                }
                app
            });
            *slot.borrow_mut() = Some(app.clone());
            gpui_kit::base::Root::new(app, window, cx)
        }
    });
    cx.run_until_parked();
    let app = slot.borrow_mut().take().unwrap();
    (app, cx)
}

fn novel(dir: &Path) -> std::path::PathBuf {
    Project::create(dir.join("novel"), "Novel").unwrap().root().to_path_buf()
}

/// The open menu's items: label, whether it can be chosen, whether checked.
fn open_menu(app: &Entity<LonghandApp>, cx: &mut VisualTestContext) -> Option<Vec<(SharedString, bool, bool)>> {
    cx.run_until_parked();
    app.read_with(cx, |app, cx| {
        let popup = app.menu_bar.read(cx).open_popup(cx)?;
        Some(popup.read(cx).item_states())
    })
}

fn enabled(items: &[(SharedString, bool, bool)], label: &str) -> bool {
    items.iter().find(|(l, ..)| l.as_ref() == label).unwrap_or_else(|| panic!("no {label} in {items:?}")).1
}

fn checked(items: &[(SharedString, bool, bool)], label: &str) -> bool {
    items.iter().find(|(l, ..)| l.as_ref() == label).unwrap_or_else(|| panic!("no {label} in {items:?}")).2
}

#[gpui::test]
fn f10_opens_the_first_menu_and_escape_goes_back(cx: &mut TestAppContext) {
    let (app, cx) = open(Preset::Standard, None, cx);
    assert!(open_menu(&app, cx).is_none());
    cx.simulate_keystrokes("f10");
    let items = open_menu(&app, cx).expect("F10 opens File");
    assert_eq!(items.first().map(|(l, ..)| l.as_ref()), Some("New Project…"));
    cx.simulate_keystrokes("escape");
    assert!(open_menu(&app, cx).is_none(), "Escape closes it");
    let focused = app.read_with(cx, |app, _| app.focus.clone());
    cx.update(|window, _| assert!(focused.is_focused(window), "the keyboard is back where it was"));
}

#[gpui::test]
fn enter_runs_the_first_item(cx: &mut TestAppContext) {
    let (_app, cx) = open(Preset::Standard, None, cx);
    cx.simulate_keystrokes("f10");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("new-project-dialog").is_some(), "New Project opens setup");
}

#[gpui::test]
fn alt_alone_opens_the_menu_bar_in_every_preset(cx: &mut TestAppContext) {
    let (app, cx) = open(Preset::Vim, None, cx);
    cx.simulate_modifiers_change(Modifiers::alt());
    cx.simulate_modifiers_change(Modifiers::none());
    assert!(open_menu(&app, cx).is_some(), "Alt alone opens the menu bar");
    cx.simulate_modifiers_change(Modifiers::alt());
    cx.simulate_modifiers_change(Modifiers::none());
    assert!(open_menu(&app, cx).is_none(), "and closes it");
    // Alt with something else isn't Alt alone.
    cx.simulate_modifiers_change(Modifiers::alt());
    cx.simulate_keystrokes("alt-x");
    cx.simulate_modifiers_change(Modifiers::none());
    assert!(open_menu(&app, cx).is_none());
}

#[gpui::test]
fn cycling_search_scope_does_not_open_file_on_alt_release(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = novel(dir.path());
    let (app, cx) = open(Preset::Standard, Some(&root), cx);
    cx.simulate_keystrokes("ctrl-shift-f");
    cx.run_until_parked();
    cx.simulate_modifiers_change(Modifiers::alt());
    cx.simulate_keystrokes("alt-s");
    cx.simulate_modifiers_change(Modifiers::none());
    cx.run_until_parked();
    assert!(open_menu(&app, cx).is_none());
}

#[gpui::test]
fn the_menus_letters_are_underlined_only_while_alt_is_held(cx: &mut TestAppContext) {
    let (app, cx) = open(Preset::Standard, None, cx);
    let shown = |cx: &mut VisualTestContext| app.read_with(cx, |app, cx| app.menu_bar.read(cx).shows_mnemonics());
    assert!(!shown(cx), "not underlined at rest");
    cx.simulate_modifiers_change(Modifiers::alt());
    assert!(shown(cx), "underlined while Alt is held");
    cx.simulate_modifiers_change(Modifiers::control_shift());
    assert!(!shown(cx), "not for Ctrl and Shift");
    cx.simulate_modifiers_change(Modifiers::none());
    // Opened from the keyboard, the menu keeps them until it closes.
    cx.simulate_keystrokes("f10");
    assert!(shown(cx), "underlined while a menu opened from the keyboard is open");
    cx.simulate_keystrokes("escape");
    assert!(!shown(cx), "and not once it has closed");
}

#[gpui::test]
fn alt_and_a_letter_open_that_menu(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = novel(dir.path());
    let (app, cx) = open(Preset::Standard, Some(&root), cx);
    cx.simulate_keystrokes("alt-o");
    let items = open_menu(&app, cx).expect("Alt+O opens Format");
    assert_eq!(items.first().map(|(l, ..)| l.as_ref()), Some("Bold"));
    cx.simulate_keystrokes("right");
    let items = open_menu(&app, cx).expect("Right moves to View");
    assert_eq!(items.first().map(|(l, ..)| l.as_ref()), Some("Binder"));
}

#[gpui::test]
fn items_that_cant_run_where_the_keyboard_was_are_greyed_out(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = novel(dir.path());
    let (app, cx) = open(Preset::Standard, Some(&root), cx);
    // The scene is open and has the keyboard.
    cx.simulate_keystrokes("alt-o");
    let items = open_menu(&app, cx).unwrap();
    assert!(enabled(&items, "Bold"), "{items:?}");
    cx.simulate_keystrokes("escape");

    cx.simulate_keystrokes("ctrl-1");
    cx.run_until_parked();
    cx.simulate_keystrokes("alt-o");
    let items = open_menu(&app, cx).unwrap();
    assert!(!enabled(&items, "Bold"), "not from the binder: {items:?}");
    cx.simulate_keystrokes("escape");
    cx.simulate_keystrokes("alt-f");
    let items = open_menu(&app, cx).unwrap();
    assert!(enabled(&items, "New Document…"), "{items:?}");
    assert!(!items.iter().any(|(l, ..)| l.as_ref() == "Close Project"), "{items:?}");
}

#[gpui::test]
fn keys_come_from_the_active_keymap(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = novel(dir.path());
    let (app, cx) = open(Preset::Helix, Some(&root), cx);
    cx.simulate_keystrokes("f10");
    cx.run_until_parked();
    for _ in 0..3 {
        cx.simulate_keystrokes("right");
    }
    let items = open_menu(&app, cx).unwrap();
    assert_eq!(items.first().map(|(l, ..)| l.as_ref()), Some("Binder"), "the View menu");
    assert!(cx.debug_bounds("kbd:Space v t").is_some(), "Timeline shows Helix's keys");
}

#[gpui::test]
fn the_keymap_menu_follows_the_preset(cx: &mut TestAppContext) {
    let (app, cx) = open(Preset::Standard, None, cx);
    cx.update(|window, cx| window.dispatch_action(Box::new(crate::app::UseHelixKeymap), cx));
    cx.run_until_parked();
    let keymap = app.read_with(cx, |_, cx| {
        let menus = gpui_kit::component::GlobalState::global(cx).app_menus().to_vec();
        let view = menus.into_iter().find(|m| m.name.as_ref() == "View").expect("no mnemonics in Helix");
        view.items
            .into_iter()
            .find_map(|item| match item {
                gpui_kit::OwnedMenuItem::Submenu(menu) if menu.name.as_ref() == "Keymap" => Some(menu),
                _ => None,
            })
            .unwrap()
    });
    let checked: Vec<String> = keymap
        .items
        .iter()
        .filter_map(|item| match item {
            gpui_kit::OwnedMenuItem::Action { name, checked: true, .. } => Some(name.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(checked, ["Helix"]);
}

#[gpui::test]
fn close_project_goes_back_to_the_welcome_screen_and_open_recent_returns(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = novel(dir.path());
    let (app, cx) = open(Preset::Standard, Some(&root), cx);
    cx.update(|window, cx| window.dispatch_action(Box::new(super::super::projects::CloseProject), cx));
    cx.run_until_parked();
    app.read_with(cx, |app, _| assert!(matches!(app.screen, Screen::Welcome)));
    let recent = cx.update(|_, cx| crate::recent_projects::list(cx));
    assert_eq!(recent, [root.canonicalize().unwrap()]);

    cx.simulate_keystrokes("alt-f");
    let items = open_menu(&app, cx).unwrap();
    assert!(!items.iter().any(|(l, ..)| l.as_ref() == "Close Project"), "{items:?}");
    cx.simulate_keystrokes("escape");

    let path = recent.into_iter().next().unwrap();
    cx.update(|window, cx| window.dispatch_action(Box::new(crate::recent_projects::OpenRecentProject { path }), cx));
    cx.run_until_parked();
    app.read_with(cx, |app, _| assert!(matches!(app.screen, Screen::Workspace(_))));
}

#[gpui::test]
fn the_welcome_screens_help_menu_opens_the_manual(cx: &mut TestAppContext) {
    let (app, cx) = open(Preset::Standard, None, cx);
    cx.simulate_keystrokes("alt-h");
    let items = open_menu(&app, cx).expect("Alt+H opens Help");
    for label in ["Manual", "Search Manual", "Keyboard Reference", "About Longhand…"] {
        assert!(enabled(&items, label), "{label}: {items:?}");
    }
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let at = app.read_with(cx, |app, cx| app.manual.as_ref().map(|view| view.read(cx).location()));
    assert_eq!(at.as_deref(), Some("getting-started.md"), "Manual shows the manual in place of the welcome screen");
}

/// The menus too tall for a window this high, so that they scroll.
fn cut_off(app: &Entity<LonghandApp>, height: f32, cx: &mut VisualTestContext) -> Vec<&'static str> {
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(height)));
    let mut cut = Vec::new();
    for (ix, menu) in crate::menus::MENUS.iter().enumerate() {
        app.update_in(cx, |app, window, cx| app.menu_bar.update(cx, |bar, cx| bar.open(ix, window, cx)));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let popup = app.read_with(cx, |app, cx| app.menu_bar.read(cx).open_popup(cx)).unwrap();
        if popup.read_with(cx, |popup, _| popup.is_cut_off()) {
            cut.push(menu.name);
        }
        cx.simulate_keystrokes("escape");
    }
    cut
}

#[gpui::test]
fn every_menu_fits_the_window_the_app_opens_with(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = novel(dir.path());
    let (app, cx) = open(Preset::Standard, Some(&root), cx);
    assert_eq!(cut_off(&app, 820., cx), Vec::<&str>::new());
    assert!(!cut_off(&app, 640., cx).contains(&"&Story"));
    assert!(cut_off(&app, 400., cx).contains(&"&File"), "a short window's scrolls");
}

#[gpui::test]
fn the_keyboards_item_is_never_under_a_cut_edge(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = novel(dir.path());
    let (app, cx) = open(Preset::Standard, Some(&root), cx);
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(400.)));
    cx.simulate_keystrokes("alt-f");
    // To the last item, and over all of them, up and then down.
    for key in std::iter::repeat_n("up", 20).chain(std::iter::repeat_n("down", 20)) {
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let popup = app.read_with(cx, |app, cx| app.menu_bar.read(cx).open_popup(cx)).unwrap();
        assert!(popup.read_with(cx, |popup, cx| popup.is_cut_off() && popup.selected_is_clear(cx)), "{key}");
    }
}

#[gpui::test]
fn snapshot_buttons_compare_and_open_the_copy_as_a_new_project(cx: &mut TestAppContext) {
    use gpui::{MouseButton, px, size};
    use longhand_core::vcs::snapshot;
    let dir = tempfile::tempdir().unwrap();
    let root = novel(dir.path());
    let (app, cx) = open(Preset::Standard, Some(&root), cx);
    cx.simulate_resize(size(px(1550.), px(1100.)));
    cx.simulate_input("First version.");
    cx.dispatch_action(crate::workspace::SaveSnapshot);
    cx.run_until_parked();
    cx.simulate_input("For Jo");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let id = snapshot::list(&root).unwrap()[0].0.id;
    cx.simulate_input(" Second version.");
    cx.dispatch_action(crate::workspace::ShowSnapshots);
    cx.run_until_parked();
    let click = |action: &str, cx: &mut VisualTestContext| {
        let name = Box::leak(format!("{action}-{id}").into_boxed_str());
        let at = cx.debug_bounds(name).unwrap().center();
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    };
    click("compare", cx);
    assert!(cx.debug_bounds("draft-comparison").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    click("copy", cx);
    assert!(cx.did_prompt_for_new_path());
    let dest = dir.path().join("new.longhand");
    cx.simulate_new_path_selection(|_| Some(dir.path().join("new")));
    cx.run_until_parked();
    let copy = Project::open(&dest).unwrap();
    let source = Project::open(&root).unwrap();
    assert_ne!(copy.manifest.id, source.manifest.id);
    let id = source.structure.scenes().next().unwrap();
    assert_eq!(copy.scene(id).unwrap().prose(), "First version.");
    assert!(source.scene(id).unwrap().prose().contains("Second version."));
    app.read_with(cx, |app, cx| {
        assert!(matches!(&app.screen, Screen::Workspace(_)));
        assert_eq!(crate::recent_projects::list(cx).first(), Some(&dest));
    });
}

#[gpui::test]
fn focus_mode_hides_menu_bar_until_opened_with_f10(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = novel(dir.path());
    let (app, cx) = open(Preset::Standard, Some(&root), cx);

    app.read_with(cx, |app, cx| {
        assert!(app.render_menu_bar(cx).is_some(), "menu bar visible outside focus mode");
    });

    cx.simulate_keystrokes("ctrl-alt-z");
    cx.run_until_parked();
    app.read_with(cx, |app, cx| {
        assert!(app.render_menu_bar(cx).is_none(), "menu bar hidden in focus mode");
    });

    cx.simulate_keystrokes("f10");
    cx.run_until_parked();
    app.read_with(cx, |app, cx| {
        assert!(app.render_menu_bar(cx).is_some(), "F10 reveals menu bar on demand in focus mode");
    });

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    app.read_with(cx, |app, cx| {
        assert!(app.render_menu_bar(cx).is_none(), "closing menu hides menu bar again in focus mode");
    });
}

#[gpui::test]
fn view_toggles_show_checkmarks_and_update(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = novel(dir.path());
    let (app, cx) = open(Preset::Standard, Some(&root), cx);

    cx.simulate_keystrokes("alt-v");
    let items = open_menu(&app, cx).expect("Alt+V opens View");
    assert!(checked(&items, "Binder"), "binder starts open: {items:?}");
    assert!(!checked(&items, "Typewriter Scrolling"), "typewriter starts off: {items:?}");
    assert!(!checked(&items, "Focus Mode"), "focus mode starts off: {items:?}");
    assert!(!checked(&items, "Reading Mode"), "reading mode starts off: {items:?}");
    cx.simulate_keystrokes("escape");

    cx.dispatch_action(crate::workspace::ToggleBinder);
    cx.update(|window, cx| {
        let toggle = cx.build_action("workspace::ToggleTypewriterScrolling", None).unwrap();
        window.dispatch_action(toggle, cx);
    });
    cx.run_until_parked();

    cx.simulate_keystrokes("alt-v");
    let items = open_menu(&app, cx).expect("Alt+V opens View");
    assert!(!checked(&items, "Binder"), "binder toggled off: {items:?}");
    assert!(checked(&items, "Typewriter Scrolling"), "typewriter toggled on: {items:?}");
    cx.simulate_keystrokes("escape");
}
