//! The actual menus, inspector and shortcuts follow the focused prose selection.

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use gpui_kit::component::WindowExt as _;

use super::{LonghandApp, Preset, Screen, enabled, novel, open, open_menu};
use crate::editor::ProseEditor;

fn editor(app: &Entity<LonghandApp>, cx: &mut VisualTestContext) -> Entity<ProseEditor> {
    app.read_with(cx, |app, cx| {
        let Screen::Workspace(ws) = &app.screen else { panic!("no workspace") };
        ws.read(cx).document_editor().unwrap().clone()
    })
}

fn click(name: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(name).unwrap_or_else(|| panic!("no {name}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

fn select(editor: &Entity<ProseEditor>, range: std::ops::Range<usize>, cx: &mut VisualTestContext) {
    editor.update(cx, |editor, cx| editor.state().update(cx, |s, cx| s.set_selected_range(range, cx)));
    cx.run_until_parked();
}

fn dialog(cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    cx.update(|window, cx| window.has_active_dialog(cx))
}

fn check_menus(app: &Entity<LonghandApp>, active: bool, insertion: bool, cx: &mut VisualTestContext) {
    for (key, label) in [
        ("alt-s", "Add Comment…"),
        ("alt-e", "Send Selection to Notes"),
        ("alt-e", "Move Selection to Cuts"),
    ] {
        cx.simulate_keystrokes(key);
        let items = open_menu(app, cx).unwrap();
        assert_eq!(enabled(&items, label), if key == "alt-s" { insertion } else { active }, "{label}");
        if key == "alt-s" {
            assert_eq!(enabled(&items, "Suggest Change…"), insertion);
        }
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }
}

#[gpui::test]
fn commands_button_keeps_the_editors_palette_context(cx: &mut TestAppContext) {
    if !super::super::IN_WINDOW {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let (_app, cx) = open(Preset::Standard, Some(&novel(dir.path())), cx);
    cx.simulate_resize(size(px(800.), px(640.)));
    cx.simulate_input("Blue water.");
    cx.run_until_parked();
    click("menu-commands", cx);
    let clicked = crate::picker::testing::rows(cx);
    assert!(!clicked.is_empty());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    assert_eq!(clicked, crate::picker::testing::rows(cx));
}

#[gpui::test]
fn word_at_caret_enables_comments_and_selection_enables_cutting(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (app, cx) = open(Preset::Standard, Some(&novel(dir.path())), cx);
    cx.simulate_resize(size(px(1280.), px(960.)));
    cx.simulate_keystrokes("ctrl-alt-i");
    cx.run_until_parked();
    let editor = editor(&app, cx);
    cx.simulate_input("Blue water.");
    select(&editor, 2..2, cx);
    check_menus(&app, false, true, cx);
    click("inspector-tab-review", cx);
    for id in ["review-add-comment", "review-suggest", "review-report", "review-add"] {
        assert!(cx.debug_bounds(id).is_none(), "{id}");
    }
    click("editorial-comment", cx);
    assert!(dialog(cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-2");
    select(&editor, 2..3, cx);
    check_menus(&app, true, true, cx);
    click("editorial-comment", cx);
    assert!(dialog(cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    click("scene-title", cx);
    cx.simulate_input("A title");
    cx.simulate_keystrokes("ctrl-a");
    check_menus(&app, false, false, cx);
    cx.dispatch_action(crate::editor::annotations::AddSuggestion);
    assert!(!dialog(cx));
    cx.dispatch_action(crate::workspace::MoveToCuts);
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "Blue water.");

    cx.simulate_keystrokes("ctrl-2");
    select(&editor, 0..4, cx);
    click("app-menu-Story", cx);
    click("menu-item-Add Comment…", cx);
    assert!(dialog(cx));
    cx.simulate_input("Check color.");
    cx.simulate_keystrokes("ctrl-enter");
    cx.run_until_parked();
    editor.read_with(cx, |e, _| {
        let (note, range) = e.annotations().iter().next().unwrap();
        assert_eq!(range, Some(&(0..4)));
        assert_eq!(note.anchor.as_ref().unwrap().quote, "Blue");
    });
    select(&editor, 3..3, cx);
    check_menus(&app, false, true, cx);
    cx.simulate_keystrokes("alt-o");
    assert!(enabled(&open_menu(&app, cx).unwrap(), "Scene Break"));
}

#[gpui::test]
fn suggesting_context_actions_keep_the_selected_passage(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (app, cx) = open(Preset::Standard, Some(&novel(dir.path())), cx);
    let editor = editor(&app, cx);
    cx.simulate_input("Blue water.");
    let actions = ["menu-item-Add comment…", "menu-item-Suggest change…", "menu-item-Report issue…", "menu-item-Add to issue…"];
    let menu = |cx: &mut VisualTestContext, range: std::ops::Range<usize>| {
        select(&editor, range.clone(), cx);
        let point = editor.read_with(cx, |e, cx| e.state().read(cx).range_to_bounds(&range).unwrap().center());
        cx.simulate_mouse_down(point, gpui::MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(point, gpui::MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
    };
    menu(cx, 0..4);
    for (index, label) in actions.iter().enumerate() {
        assert_eq!(cx.debug_bounds(label).is_some(), index == 0);
    }
    cx.simulate_keystrokes("escape");
    click("suggesting", cx);
    menu(cx, 2..2);
    for (index, label) in actions.iter().enumerate() {
        assert_eq!(cx.debug_bounds(label).is_some(), index < 2);
    }
    cx.simulate_keystrokes("escape");
    for label in actions {
        menu(cx, 0..4);
        click(label, cx);
        assert!(dialog(cx), "{label}");
        assert_eq!(editor.read_with(cx, |e, cx| e.passage_range(cx)), 0..4);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert_eq!(editor.read_with(cx, |e, cx| e.passage_range(cx)), 0..4);
    }
    assert!(editor.read_with(cx, |e, _| e.annotations().is_empty()));
}

#[gpui::test]
fn changing_the_selection_while_the_prompt_is_open_cannot_attach_a_stale_comment(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (app, cx) = open(Preset::Standard, Some(&novel(dir.path())), cx);
    let editor = editor(&app, cx);
    cx.simulate_input("Blue water.");
    select(&editor, 0..4, cx);
    cx.simulate_keystrokes("ctrl-alt-m");
    assert!(dialog(cx));
    cx.simulate_input("Check color.");
    select(&editor, 5..10, cx);
    cx.simulate_keystrokes("ctrl-enter");
    assert!(dialog(cx), "keep the text available after a failed submission");
    cx.simulate_keystrokes("escape");
    editor.read_with(cx, |e, _| assert!(e.annotations().iter().next().is_none()));
}

fn shortcuts(preset: Preset, comment: &str, suggestion: &str, cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (app, cx) = open(preset, Some(&novel(dir.path())), cx);
    let editor = editor(&app, cx);
    let modal = preset != Preset::Standard;
    if modal {
        cx.simulate_keystrokes("i");
    }
    cx.simulate_input("A *red* sail.");
    if modal {
        cx.simulate_keystrokes("escape");
    }
    assert_eq!(editor.read_with(cx, |e, cx| e.text(cx)), "A *red* sail.");
    for keys in [comment, suggestion] {
        select(&editor, 4..4, cx);
        cx.simulate_keystrokes(keys);
        assert!(dialog(cx), "{keys} at the cursor");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        for (range, text) in [(3..4, "r"), (0..9, "A red s")] {
            if modal {
                select(&editor, range.start..range.start, cx);
                cx.simulate_keystrokes("v");
                select(&editor, range.start..range.end - 1, cx);
            } else {
                select(&editor, range.clone(), cx);
            }
            cx.simulate_keystrokes(keys);
            assert!(dialog(cx), "{keys} {range:?}");
            editor.read_with(cx, |e, cx| {
                assert_eq!(e.passage_range(cx), range);
                assert_eq!(e.quote(range).as_deref(), Some(text));
            });
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
            if modal {
                cx.simulate_keystrokes("escape");
            }
        }
    }
}

#[gpui::test]
fn standard(cx: &mut TestAppContext) {
    shortcuts(Preset::Standard, "ctrl-alt-m", "ctrl-alt-shift-m", cx);
}

#[gpui::test]
fn helix(cx: &mut TestAppContext) {
    shortcuts(Preset::Helix, "space c c", "space c s", cx);
}

#[gpui::test]
fn vim(cx: &mut TestAppContext) {
    shortcuts(Preset::Vim, "space c c", "space c s", cx);
}
