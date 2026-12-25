//! The manual on the welcome screen: F1, the Help menu's commands and Search
//! the manual show it in place of the welcome content; Escape and Back
//! return to what was showing; Settings hand over to it.

use gpui::{Entity, Modifiers, MouseButton, NavigationDirection, TestAppContext, VisualTestContext, point, px};
use gpui_kit::AppContext as _;
use gpui_kit::component::WindowExt as _;

use crate::app::{LonghandApp, WELCOME_COMMANDS};

fn welcome(cx: &mut TestAppContext) -> (Entity<LonghandApp>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
    cx.update(|cx| cx.set_reduce_motion(true));
    // In GPUI Kit's root view, which pickers need.
    let slot = std::rc::Rc::new(std::cell::RefCell::new(None));
    let (_, cx) = cx.add_window_view({
        let slot = slot.clone();
        move |window, cx| {
            let app = cx.new(|cx| LonghandApp::new(None, window, cx));
            *slot.borrow_mut() = Some(app.clone());
            gpui_kit::base::Root::new(app, window, cx)
        }
    });
    cx.run_until_parked();
    let app = slot.borrow_mut().take().unwrap();
    (app, cx)
}

/// Where the welcome screen's manual is, if it is showing.
fn manual_at(app: &Entity<LonghandApp>, cx: &mut VisualTestContext) -> Option<String> {
    app.read_with(cx, |app, cx| app.manual.as_ref().map(|view| view.read(cx).location()))
}

#[gpui::test]
fn side_buttons_retrace_settings_and_manual_pages(cx: &mut TestAppContext) {
    use NavigationDirection::{Back, Forward};

    let (app, cx) = welcome(cx);
    cx.simulate_keystrokes("ctrl-, f1 ]");
    cx.run_until_parked();
    let next = manual_at(&app, cx).unwrap();
    assert_ne!(next, "settings.md");
    for (direction, settings, manual) in [
        (Back, true, Some("settings.md")),
        (Back, true, None),
        (Back, false, None),
        (Forward, true, None),
        (Forward, true, Some("settings.md")),
        (Forward, true, Some(next.as_str())),
    ] {
        let at = point(px(500.), px(300.));
        let button = MouseButton::Navigate(direction);
        cx.simulate_mouse_down(at, button, Modifiers::none());
        cx.simulate_mouse_up(at, button, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(manual_at(&app, cx).as_deref(), manual);
        app.read_with(cx, |app, _| assert_eq!(app.settings.is_some(), settings));
    }
}

#[gpui::test]
fn f1_shows_the_manual_until_escape(cx: &mut TestAppContext) {
    let (app, cx) = welcome(cx);
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx).as_deref(), Some("getting-started.md"));

    // In the manual, F1 is about the manual; Back returns, as in a project.
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx).as_deref(), Some("getting-started.md#getting-help"));
    cx.simulate_keystrokes("alt-left");
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx).as_deref(), Some("getting-started.md"));
    cx.simulate_keystrokes("alt-right ]");
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx).as_deref(), Some("writing.md"), "the next chapter");

    // Escape leaves the find field first, then the manual.
    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("scene");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx).as_deref(), Some("writing.md"), "still in the manual");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx), None, "back to the welcome screen");

    // The welcome screen has the keyboard again: F1 works again.
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx).as_deref(), Some("getting-started.md"));
}

#[gpui::test]
fn the_help_menus_commands_work_on_the_welcome_screen(cx: &mut TestAppContext) {
    let (app, cx) = welcome(cx);
    cx.dispatch_action(crate::workspace::KeyboardReference);
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx).as_deref(), Some("keyboard.md"));
    cx.dispatch_action(super::CloseManual);
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx), None);
    cx.dispatch_action(crate::workspace::OpenManual);
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx).as_deref(), Some("getting-started.md"));
    cx.dispatch_action(crate::workspace::Help);
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx).as_deref(), Some("getting-started.md#getting-help"));
}

#[gpui::test]
fn search_the_manual_opens_the_section_picked(cx: &mut TestAppContext) {
    let (app, cx) = welcome(cx);
    cx.simulate_keystrokes("shift-f1");
    cx.run_until_parked();
    cx.update(|window, cx| assert!(window.has_active_dialog(cx), "the picker"));
    cx.simulate_input("Ctrl+Alt+V");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let at = manual_at(&app, cx).expect("the manual is showing");
    assert!(at.contains('#'), "a section: {at}");

    // F1 in the picker opens its section.
    cx.simulate_keystrokes("shift-f1");
    cx.run_until_parked();
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx).as_deref(), Some("getting-started.md#getting-help"));
    cx.update(|window, cx| assert!(!window.has_active_dialog(cx), "the picker closed"));
}

#[gpui::test]
fn the_manual_opened_from_settings_goes_back_to_them(cx: &mut TestAppContext) {
    let (app, cx) = welcome(cx);
    cx.simulate_keystrokes("ctrl-,");
    cx.run_until_parked();
    // F1 in Settings: their chapter, over them.
    cx.simulate_keystrokes("f1");
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx).as_deref(), Some("settings.md"));
    app.read_with(cx, |app, _| assert!(app.settings.is_some()));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx), None);
    app.read_with(cx, |app, _| assert!(app.settings.is_some(), "back to Settings"));

    // A search with no matching setting hands over to the manual's search.
    cx.simulate_input("zzqx");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.update(|window, cx| assert!(window.has_active_dialog(cx), "the manual's search"));
    // The first Escape clears what was typed, the second closes the picker.
    cx.simulate_keystrokes("escape escape");
    cx.run_until_parked();
    cx.update(|window, cx| assert!(!window.has_active_dialog(cx)));

    // Settings from the manual take its place.
    cx.dispatch_action(crate::workspace::OpenManual);
    cx.run_until_parked();
    assert!(manual_at(&app, cx).is_some());
    cx.simulate_keystrokes("ctrl-,");
    cx.run_until_parked();
    assert_eq!(manual_at(&app, cx), None);
    app.read_with(cx, |app, _| assert!(app.settings.is_some()));
}

#[gpui::test]
fn the_welcome_palette_lists_the_manuals_commands(cx: &mut TestAppContext) {
    let (_app, cx) = welcome(cx);
    cx.update(|window, cx| {
        let commands = crate::commands::all(cx);
        for name in WELCOME_COMMANDS {
            let command = commands.iter().find(|c| c.name == *name).unwrap_or_else(|| panic!("{name} is a command"));
            assert!(window.is_action_available(command.action.as_ref(), cx), "{name} works on the welcome screen");
        }
    });
}
