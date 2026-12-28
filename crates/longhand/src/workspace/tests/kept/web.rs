//! Web commands on retained pages and in split panes.

use super::*;

#[gpui::test]
fn web_copy_page_bodies_and_stale_targets(cx: &mut TestAppContext) {
    use crate::editor::web::CopyWebAddress;
    let (_dir, root, ws, cx) = setup(cx);
    let url = "HTTPS://Example.test:443/é?q=1";
    let text = format!("[port]({url} \"map\")");
    for folder in ["notes", "research"] {
        fs::create_dir_all(root.join(folder)).unwrap();
        for name in ["plain.md", "sheet.md", "literal.txt"] {
            let page = format!("{folder}/{name}");
            let header = if name == "sheet.md" {
                "---\ntemplate: character\n---\n\n"
            } else {
                ""
            };
            fs::write(root.join(&page), format!("{header}{text}")).unwrap();
            ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
            go(
                &ws,
                BinderRef::Note(NotePath::page_path(&page).unwrap()),
                cx,
            );
            let editor = ws.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
            assert!(cx.debug_bounds("bookmark-source").is_none());
            editor.update(cx, |e, cx| {
                e.state().update(cx, |s, cx| s.set_selected_range(1..5, cx))
            });
            let target = editor.read_with(cx, |e, cx| e.web_target(None, cx).unwrap());
            for key in ["menu", "shift-f10"] {
                cx.simulate_keystrokes(key);
                cx.run_until_parked();
                let edit = cx.debug_bounds("menu-item-Edit web address…").unwrap();
                cx.simulate_click(edit.center(), gpui::Modifiers::none());
                cx.run_until_parked();
                assert!(cx.debug_bounds("web-save").is_some());
                cx.simulate_keystrokes("escape");
                cx.run_until_parked();
                cx.simulate_keystrokes(key);
                cx.run_until_parked();
                assert!(cx.debug_bounds("menu-item-Copy web address").is_some());
                let open = cx.debug_bounds("menu-item-Open in browser…").unwrap();
                cx.simulate_click(open.center(), gpui::Modifiers::none());
                cx.run_until_parked();
                assert!(cx.debug_bounds("web-host").is_some());
                cx.simulate_keystrokes("escape");
                cx.run_until_parked();
                assert!(cx.opened_url().is_none());
            }
            let point = editor.read_with(cx, |e, cx| {
                e.state()
                    .read(cx)
                    .range_to_bounds(&(2..3))
                    .unwrap()
                    .center()
            });
            cx.simulate_mouse_down(point, gpui::MouseButton::Right, gpui::Modifiers::none());
            cx.simulate_mouse_up(point, gpui::MouseButton::Right, gpui::Modifiers::none());
            cx.run_until_parked();
            let edit = cx.debug_bounds("menu-item-Edit web address…").unwrap();
            cx.simulate_click(edit.center(), gpui::Modifiers::none());
            cx.run_until_parked();
            assert!(cx.debug_bounds("web-save").is_some());
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
            cx.simulate_mouse_down(point, gpui::MouseButton::Right, gpui::Modifiers::none());
            cx.simulate_mouse_up(point, gpui::MouseButton::Right, gpui::Modifiers::none());
            cx.run_until_parked();
            let open = cx.debug_bounds("menu-item-Open in browser…").unwrap();
            cx.simulate_click(open.center(), gpui::Modifiers::none());
            cx.run_until_parked();
            assert!(cx.debug_bounds("web-host").is_some());
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
            cx.simulate_keystrokes("menu");
            cx.run_until_parked();
            let item = cx.debug_bounds("menu-item-Copy web address").unwrap();
            cx.simulate_click(item.center(), gpui::Modifiers::none());
            cx.run_until_parked();
            cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), url));
            cx.dispatch_action(CopyWebAddress);
            cx.update(|_, cx| {
                assert_eq!(
                    cx.read_from_clipboard(),
                    Some(gpui::ClipboardItem::new_string(url.into()))
                )
            });
            assert_eq!(prose(&ws, cx), (text.clone(), 1..5));
            cx.update(|_, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string("unchanged".into()))
            });
            editor.update(cx, |e, cx| {
                e.state().update(cx, |s, cx| s.set_selected_range(2..4, cx))
            });
            editor.update(cx, |e, cx| e.copy_web(&target, cx));
            editor.update(cx, |e, cx| {
                e.state().update(cx, |s, cx| s.set_selected_range(1..5, cx))
            });
            fs::write(root.join(&page), "changed").unwrap();
            editor.update(cx, |e, cx| e.copy_web(&target, cx));
            cx.update(|_, cx| {
                assert_eq!(
                    cx.read_from_clipboard().unwrap().text().unwrap(),
                    "unchanged"
                )
            });
        }
    }
}

#[gpui::test]
fn bookmark_reference_budget_in_both_roots(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    let source = "https://source.example/";
    let target = format!("{source}{}", "a".repeat(4096 - source.len()));
    let label = "[https://decoy.example/][h]";
    let body = format!("[h]: {target}\n\n{}{label} {source}", "[harbor][h] ".repeat(32));
    let file = format!("```longhand-web-v1\n{{\"url\":\"{source}\"}}\n```\n{body}");
    for folder in ["notes", "research"] {
        fs::create_dir_all(root.join(folder)).unwrap();
        let path = format!("{folder}/budget.md");
        fs::write(root.join(&path), &file).unwrap();
        ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
        go(&ws, BinderRef::Note(NotePath::page_path(&path).unwrap()), cx);
        let editor = ws.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
        let start = body.find(label).unwrap();
        for offset in [start, start + 3, start + label.len()] {
            editor.update(cx, |e, cx| {
                e.state().update(cx, |s, cx| s.set_selected_range(offset..offset, cx))
            });
            assert!(editor.read_with(cx, |e, cx| e.web_target(None, cx).is_none()));
        }
        cx.simulate_keystrokes("menu");
        cx.run_until_parked();
        assert!(cx.debug_bounds("menu-item-Copy web address").is_none());
        cx.simulate_keystrokes("escape ctrl-end");
        cx.run_until_parked();
        assert!(editor.read_with(cx, |e, cx| e.web_target(None, cx).is_some()));
    }
}

#[gpui::test]
fn bookmark_source_in_either_pane(cx: &mut TestAppContext) {
    use crate::workspace::focus::ToggleFocusMode;
    let (_dir, root, ws, cx) = setup(cx);
    fs::create_dir_all(root.join("research")).unwrap();
    let url = "HTTPS://Example.test:443/harbor#map";
    let file = format!("```longhand-web-v1\n{{\"url\":\"{url}\"}}\n```\nObservation");
    for folder in ["notes", "research"] {
        let path = format!("{folder}/map.md");
        fs::write(root.join(&path), &file).unwrap();
        ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
        go(&ws, scene("harbour"), cx);
        cx.simulate_keystrokes("right right");
        let draft = prose(&ws, cx);
        assert!(cx.debug_bounds("bookmark-source").is_none());
        let page = BinderRef::Note(NotePath::page_path(&path).unwrap());
        ws.update_in(cx, |ws, window, cx| ws.open_to_side(page, window, cx));
        cx.run_until_parked();
        assert_eq!(prose(&ws, cx).0, "Observation");
        cx.dispatch_action(ToggleFocusMode);
        cx.run_until_parked();
        assert!(cx.debug_bounds("bookmark-source").is_none());
        cx.dispatch_action(ToggleFocusMode);
        cx.run_until_parked();
        let row = cx.debug_bounds("bookmark-source").unwrap();
        cx.simulate_click(gpui::point(row.left() + gpui::px(35.), row.center().y), gpui::Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("web-host").is_some());
        let copy = cx.debug_bounds("web-copy").unwrap();
        cx.simulate_click(copy.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), url));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        ws.update_in(cx, |ws, window, cx| ws.switch_pane(window, cx));
        cx.run_until_parked();
        assert_eq!(prose(&ws, cx), draft);
        assert!(cx.debug_bounds("bookmark-source").is_some());
        assert_eq!(fs::read_to_string(root.join(path)).unwrap(), file);
        ws.update_in(cx, |ws, window, cx| ws.close_pane(window, cx));
        cx.run_until_parked();
    }
}

#[gpui::test]
fn web_review_confirm_cancel_and_stale(cx: &mut TestAppContext) {
    use crate::editor::web::OpenInBrowser;
    let (_dir, root, ws, cx) = setup(cx);
    let other = ws.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    let previous = prose(&ws, cx);
    let path = "research/map.md";
    let url = format!("HTTPS://BÜCHER.test:443/é?q={}", "a".repeat(4000));
    let text = format!("[https://decoy.test]({url})");
    fs::create_dir_all(root.join("research")).unwrap();
    fs::write(root.join(path), &text).unwrap();
    ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    let page = BinderRef::Note(NotePath::page_path(path).unwrap());
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(page, window, cx));
    cx.run_until_parked();
    let editor = ws.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    editor.update(cx, |e, cx| {
        e.state().update(cx, |s, cx| s.set_selected_range(1..6, cx))
    });
    assert!(cx.opened_url().is_none());
    cx.dispatch_action(OpenInBrowser);
    cx.run_until_parked();
    assert!(cx.debug_bounds("web-host").is_some());
    cx.simulate_keystrokes("ctrl-a ctrl-c");
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().unwrap(),
            format!("https://xn--bcher-kva.test/%C3%A9?q={}", "a".repeat(4000))
        )
    });
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a ctrl-c");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(cx.read_from_clipboard().unwrap().text().unwrap() == url));
    cx.simulate_keystrokes("shift-tab");
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a ctrl-c");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(cx.read_from_clipboard().unwrap().text().unwrap() != url));
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.update(|_, cx| assert!(cx.read_from_clipboard().unwrap().text().unwrap() == url));
    assert!(cx.opened_url().is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(prose(&ws, cx), (text.clone(), 1..6));
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    cx.simulate_input("open in browser");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let button = cx.debug_bounds("web-open").unwrap();
    fs::write(root.join(path), "changed").unwrap();
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(cx.opened_url().is_none());
    assert!(cx.debug_bounds("web-copy").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    fs::write(root.join(path), &text).unwrap();
    cx.dispatch_action(OpenInBrowser);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        cx.opened_url().unwrap(),
        format!("https://xn--bcher-kva.test/%C3%A9?q={}", "a".repeat(4000))
    );
    assert_eq!(prose(&ws, cx), (text, 1..6));
    assert_eq!(
        other.read_with(cx, |e, cx| (e.text(cx), e.selection(cx))),
        previous
    );
}

#[gpui::test]
fn web_review_notes_button_sends_only_the_destination(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    let path = "notes/Ideas.md";
    let text = "[https://decoy.test](HTTPS://Example.test:443/port#map)";
    fs::write(root.join(path), text).unwrap();
    ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    go(&ws, BinderRef::Note(NotePath::page_path(path).unwrap()), cx);
    cx.simulate_keystrokes("menu");
    cx.run_until_parked();
    let item = cx.debug_bounds("menu-item-Open in browser…").unwrap();
    cx.simulate_click(item.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(cx.opened_url().is_none());
    let button = cx.debug_bounds("web-open").unwrap();
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.test/port#map"));
    assert_eq!(fs::read_to_string(root.join(path)).unwrap(), text);
    assert_eq!(prose(&ws, cx), (text.to_owned(), 0..0));
}

#[gpui::test]
fn web_edit_reference_undo_redo_autosave(cx: &mut TestAppContext) {
    use crate::editor::web::EditWebAddress;
    let (_dir, root, ws, cx) = setup(cx);
    let path = "notes/Ideas.md";
    let tail = " [Tides][port]\n\n[port]: https://old.test \"Guide\"";
    let text = format!("[Map][port]{tail}");
    fs::write(root.join(path), &text).unwrap();
    ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    let page = BinderRef::Note(NotePath::page_path(path).unwrap());
    go(&ws, page.clone(), cx);
    let editor = ws.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    editor.update(cx, |e, cx| e.state().update(cx, |s, cx| s.set_selected_range(1..4, cx)));
    cx.dispatch_action(EditWebAddress);
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a ctrl-c enter");
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "https://old.test"));
    assert_eq!(prose(&ws, cx), (text.clone(), 1..4));
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    cx.simulate_input("edit web address");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let new = "https://new.test/a--b...";
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input(new);
    cx.run_until_parked();
    let save = cx.debug_bounds("web-save").unwrap();
    cx.simulate_click(save.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    let inline = format!("[Map]({new} \"Guide\")");
    let expected = format!("{inline}{tail}");
    assert_eq!(prose(&ws, cx), (expected.clone(), inline.len()..inline.len()));
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    assert_eq!(prose(&ws, cx).0, text);
    cx.simulate_keystrokes("ctrl-y");
    cx.run_until_parked();
    assert_eq!(prose(&ws, cx).0, expected);
    cx.executor().advance_clock(super::super::AUTOSAVE_DELAY * 2);
    cx.run_until_parked();
    assert_eq!(fs::read_to_string(root.join(path)).unwrap(), expected);
    go(&ws, scene("harbour"), cx);
    go(&ws, page, cx);
    assert_eq!(prose(&ws, cx).0, expected);
    let editor = ws.read_with(cx, |ws, cx| ws.prose_editor(cx).unwrap());
    editor.update(cx, |e, cx| e.state().update(cx, |s, cx| s.set_selected_range(1..4, cx)));
    cx.dispatch_action(crate::editor::web::CopyWebAddress);
    cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), new));
    cx.dispatch_action(crate::editor::web::OpenInBrowser);
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(cx.opened_url().as_deref(), Some(new));
}

#[gpui::test]
fn web_edit_retains_invalid_and_stale_input(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    let path = "research/port.txt";
    let text = "https://old.test";
    fs::create_dir_all(root.join("research")).unwrap();
    fs::write(root.join(path), text).unwrap();
    ws.update_in(cx, |ws, window, cx| ws.refresh_from_disk(window, cx));
    let page = BinderRef::Note(NotePath::page_path(path).unwrap());
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(page, window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("menu");
    cx.run_until_parked();
    let item = cx.debug_bounds("menu-item-Edit web address…").unwrap();
    cx.simulate_click(item.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    for value in [
        format!("https://new.test/{}", "a".repeat(8192)),
        format!("https://new.test/{}", "é".repeat(2000)),
        "https://new.test/!".to_owned(),
        "https://new.test/port".to_owned(),
    ] {
        if value.ends_with("/port") {
            fs::write(root.join(path), "external").unwrap();
        }
        cx.simulate_keystrokes("ctrl-a");
        cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string(value.clone())));
        cx.simulate_keystrokes("ctrl-v");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(cx.debug_bounds("web-error").is_some());
        cx.simulate_keystrokes("ctrl-a ctrl-c");
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), value));
    }
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(prose(&ws, cx).0, text);
}

#[gpui::test]
fn web_edit_helix(cx: &mut TestAppContext) {
    modal_web_edit(cx, crate::config::Preset::Helix, "U");
}

#[gpui::test]
fn web_edit_vim(cx: &mut TestAppContext) {
    modal_web_edit(cx, crate::config::Preset::Vim, "ctrl-r");
}

fn modal_web_edit(cx: &mut TestAppContext, preset: crate::config::Preset, redo: &str) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let mut config = crate::config::Config::default();
        config.keymap.preset = preset;
        crate::app::init_with(config, None, cx);
    });
    let dir = tempfile::tempdir().unwrap();
    let root = project(&dir);
    let path = "notes/Ideas.md";
    fs::write(root.join(path), "https://old.test").unwrap();
    let (ws, cx) = open(cx, &root, UiStateStore::none());
    go(&ws, BinderRef::Note(NotePath::page_path(path).unwrap()), cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.dispatch_action(crate::editor::web::EditWebAddress);
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("https://new.test");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(prose(&ws, cx).0, "https://new.test");
    cx.simulate_keystrokes("u");
    cx.run_until_parked();
    assert_eq!(prose(&ws, cx).0, "https://old.test");
    cx.simulate_keystrokes(redo);
    cx.run_until_parked();
    assert_eq!(prose(&ws, cx).0, "https://new.test");
}
