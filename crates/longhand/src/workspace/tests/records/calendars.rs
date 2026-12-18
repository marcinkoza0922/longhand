//! Calendars in the workspace: editing, built-in read-only Gregorian, and
//! commands (new, rename, change id, delete).

use gpui::TestAppContext;

use super::{CALDER, WEDDING, calendar_editor, go_to, notice, open_target, pause, read, save_state, select, setup, slug};
use crate::binder::BinderRef;

#[gpui::test]
fn calendars_are_edited_as_text_and_saved_while_valid(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Calendar(slug("calder")), cx);
    let editor = calendar_editor(&workspace, cx);
    assert!(editor.read_with(cx, |e, cx| e.can_save(cx)));
    editor.update_in(cx, |e, window, cx| {
        e.set_mode(crate::story::calendar_editor::EditorMode::Toml, window, cx);
        e.focus(window, cx);
    });
    cx.simulate_keystrokes("ctrl-end");
    cx.simulate_input("\n[[month]]\nname = \"Frost\"\ndays = ");
    pause(cx);
    assert!(!editor.read_with(cx, |e, cx| e.can_save(cx)));
    assert!(!read(&root, CALDER).contains("Frost"), "not saved while invalid");
    assert!(save_state(&workspace, cx).starts_with("Failed(\"not saved: "), "{}", save_state(&workspace, cx));

    // Opening something else asks before dropping what was typed.
    go_to(&workspace, BinderRef::Event(slug("the-wedding")), cx);
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Calendar(slug("calder"))));
    assert!(cx.update(gpui_kit::component::WindowExt::has_active_dialog));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    editor.update_in(cx, |e, window, cx| {
        e.set_mode(crate::story::calendar_editor::EditorMode::Toml, window, cx);
        e.focus(window, cx);
    });

    cx.simulate_input("30\n");
    pause(cx);
    let text = read(&root, CALDER);
    assert!(text.starts_with("# Port Calder's reckoning.\n"), "kept as typed: {text}");
    assert!(text.ends_with("name = \"Frost\"\ndays = 30\n"), "{text}");
    let days = workspace.read_with(cx, |ws, _| ws.project.calendars().get(&slug("calder")).unwrap().months.len());
    assert_eq!(days, 2);
}

#[gpui::test]
fn the_built_in_gregorian_is_read_only(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    go_to(&workspace, BinderRef::Calendar(slug("gregorian")), cx);
    let editor = calendar_editor(&workspace, cx);
    assert!(editor.read_with(cx, |e, _| e.is_read_only()));
    editor.update_in(cx, |e, window, cx| {
        e.set_mode(crate::story::calendar_editor::EditorMode::Toml, window, cx);
        e.focus(window, cx);
    });
    let before = editor.read_with(cx, |e, cx| e.text(cx));
    cx.simulate_input("x");
    pause(cx);
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), before);
    assert!(!root.join("codex/calendars/gregorian.toml").exists());

    // It can't be renamed, renumbered or deleted.
    select(&workspace, BinderRef::Calendar(slug("gregorian")), cx);
    cx.simulate_keystrokes("f2");
    cx.run_until_parked();
    assert!(notice(&workspace, cx).unwrap().contains("built-in"));
}

#[gpui::test]
fn calendar_commands(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = setup(cx);
    cx.dispatch_action(crate::workspace::NewCalendar);
    cx.run_until_parked();
    // Pick "Fictional / custom calendar" (first option in the preset picker).
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("Sea Reckoning");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(read(&root, "codex/calendars/sea-reckoning.toml").contains("name = \"Sea Reckoning\""));
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Calendar(slug("sea-reckoning"))));

    // Adding a real-world preset (Chinese) creates and syncs it automatically.
    cx.dispatch_action(crate::workspace::NewCalendar);
    cx.run_until_parked();
    cx.simulate_input("chinese");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(read(&root, "codex/calendars/chinese.toml").contains("system = \"chinese\""));
    assert_eq!(open_target(&workspace, cx), Some(BinderRef::Calendar(slug("chinese"))));

    // Built-in real-world calendars cannot be renamed, though they can still be deleted.
    let chinese = BinderRef::Calendar(slug("chinese"));
    workspace.read_with(cx, |ws, _| {
        assert!(!ws.can_be_renamed(&chinese));
        assert!(ws.can_delete(&chinese));
    });
    select(&workspace, chinese, cx);
    cx.simulate_keystrokes("f2");
    cx.run_until_parked();
    assert!(notice(&workspace, cx).unwrap().contains("can't be renamed"));

    // Rename keeps the rest of the text as typed.
    go_to(&workspace, BinderRef::Event(slug("the-letter")), cx);
    select(&workspace, BinderRef::Calendar(slug("calder")), cx);
    cx.simulate_keystrokes("f2 ctrl-a");
    cx.simulate_input("Calder Reckoning");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let text = read(&root, CALDER);
    assert!(text.starts_with("# Port Calder's reckoning.\nname = \"Calder Reckoning\"\n"), "{text}");

    // A new id is written where times name it.
    select(&workspace, BinderRef::Calendar(slug("calder")), cx);
    cx.simulate_keystrokes("shift-f2");
    cx.simulate_input("port");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(notice(&workspace, cx), None);
    assert!(read(&root, WEDDING).contains("calendar = \"port\""));
    assert!(root.join("codex/calendars/port.toml").is_file());

    select(&workspace, BinderRef::Calendar(slug("port")), cx);
    cx.simulate_keystrokes("delete");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(!root.join("codex/calendars/port.toml").exists());
    workspace.read_with(cx, |ws, _| assert!(ws.project.calendars().get(&slug("port")).is_none()));
}
