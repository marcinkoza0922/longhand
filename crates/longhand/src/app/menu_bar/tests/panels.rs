//! Close and reopen panels through the drawn menu, including its focus restoration.

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};

use super::{LonghandApp, Preset, Screen, enabled, novel, open, open_menu};

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn click(name: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(name).unwrap_or_else(|| panic!("no {name}"));
    cx.simulate_click(bounds.center(), Modifiers::none());
}

fn toggle(app: &Entity<LonghandApp>, mouse: bool, item: usize, cx: &mut VisualTestContext) {
    if mouse {
        click("app-menu-View", cx);
    } else {
        cx.simulate_keystrokes("alt-v");
    }
    draw(cx);
    let items = open_menu(app, cx).expect("View opened");
    for label in ["Binder", "Inspector", "Bottom Panel"] {
        assert!(enabled(&items, label), "{items:?}");
    }
    if mouse {
        click(["menu-item-Binder", "menu-item-Inspector", "menu-item-Bottom Panel"][item], cx);
    } else {
        for _ in 0..item {
            cx.simulate_keystrokes("down");
        }
        cx.simulate_keystrokes("enter");
    }
    draw(cx);
    assert!(open_menu(app, cx).is_none());
}

#[gpui::test]
fn view_reopens_panels_and_typing_returns_to_the_scene(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (app, cx) = open(Preset::Standard, Some(&novel(dir.path())), cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    let editor = app.read_with(cx, |app, cx| {
        let Screen::Workspace(ws) = &app.screen else { panic!("no workspace") };
        ws.read(cx).scene_editor().unwrap().clone()
    });
    for mouse in [true, false] {
        for (focus, item, selector) in [
            ("ctrl-1", 0, "binder-hide"),
            ("ctrl-1 ctrl-f", 0, "binder-hide"),
            ("ctrl-2", 0, "binder-hide"),
            ("ctrl-3", 1, "inspector-hide"),
            ("ctrl-4", 2, "bottom-tab-review"),
        ] {
            cx.simulate_keystrokes(focus);
            draw(cx);
            let before = cx.debug_bounds(selector).unwrap();
            toggle(&app, mouse, item, cx);
            assert!(cx.debug_bounds(selector).is_none(), "{focus}, mouse {mouse}");
            assert!(cx.update(|window, cx| editor.read(cx).is_focused(window, cx)), "{focus}, mouse {mouse}");
            toggle(&app, mouse, item, cx);
            assert_eq!(cx.debug_bounds(selector), Some(before));
            let text = editor.read_with(cx, |editor, cx| editor.text(cx));
            cx.simulate_input("a");
            draw(cx);
            assert_eq!(editor.read_with(cx, |editor, cx| editor.text(cx)), format!("{text}a"));
        }
    }
}

#[gpui::test]
fn view_returns_to_the_workspace_with_nothing_open(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = novel(dir.path());
    let path = root.join("longhand.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(path, format!("{text}\n[startup]\nopen = \"none\"\n")).unwrap();
    let (app, cx) = open(Preset::Standard, Some(&root), cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    for mouse in [true, false] {
        for (focus, item) in [("ctrl-1", 0), ("ctrl-3", 1), ("ctrl-4", 2)] {
            cx.simulate_keystrokes(focus);
            draw(cx);
            toggle(&app, mouse, item, cx);
            assert!(cx.update(|window, _| window.context_stack().last().is_some_and(|k| k.contains("Workspace"))));
            toggle(&app, mouse, item, cx);
        }
    }
}
