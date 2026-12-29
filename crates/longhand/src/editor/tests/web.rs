//! Web decorations and revision invalidation in the prose editor.

use gpui::TestAppContext;

use super::{ProseKind, draw, editor};
use crate::editor::MarkSettings;

#[gpui::test]
fn web_ranges_and_visibility(cx: &mut TestAppContext) {
    let text = "*word* [port](https://a.test) [](https://b.test) https://c.test [https://d.test][missing]";
    let (editor, cx) = editor(cx, ProseKind::Formatted, text);
    let marks = |cx: &mut gpui::VisualTestContext| editor.read_with(cx, |e, cx| {
        e.decorations(cx).into_iter().filter(|d| d.style.underline.is_some())
            .map(|d| &text[d.range]).collect::<Vec<_>>()
    });
    let before = editor.read_with(cx, |e, cx| (e.words(), e.state.read(cx).tokens().len()));
    editor.update(cx, |e, cx| {
        e.set_mark_settings(MarkSettings::default(), cx);
        assert_eq!(e.web_stats(), (0, 0));
        e.enable_web(None, cx);
    });
    cx.run_until_parked();
    assert_eq!(marks(cx), ["port", "https://b.test", "https://c.test"]);
    for hidden in [MarkSettings::quiet(), MarkSettings { hide_links: true, ..Default::default() }] {
        editor.update(cx, |e, cx| e.set_mark_settings(hidden, cx));
        assert!(marks(cx).is_empty());
    }
    editor.update_in(cx, |e, window, cx| {
        e.set_mark_settings(MarkSettings::default(), cx);
        e.set_cursor(2, window, cx);
        drop(e.context_menu(cx));
    });
    draw(cx);
    cx.simulate_mouse_move(gpui::point(gpui::px(10.), gpui::px(10.)), None, gpui::Modifiers::none());
    cx.run_until_parked();
    editor.read_with(cx, |e, cx| {
        assert_eq!(e.web_stats(), (1, 3));
        assert_eq!(e.text_str(), text);
        assert_eq!((e.words(), e.state.read(cx).tokens().len()), before);
    });
}

#[gpui::test]
fn web_latest_revision_only(cx: &mut TestAppContext) {
    let mut text = String::from("https://a.test\n");
    text.push_str(&"x\n".repeat((1024 * 1024 - text.len()) / 2));
    text.push('x');
    let (editor, cx) = editor(cx, ProseKind::PlainText, &text);
    editor.update(cx, |e, cx| {
        e.set_mark_settings(MarkSettings::default(), cx);
        e.enable_web(None, cx);
    });
    cx.run_until_parked();
    editor.update_in(cx, |e, window, cx| {
        assert_eq!(e.web_stats(), (1, 1));
        for (old, new) in [("a", "b"), ("b", "c"), ("c", "d")] {
            assert!(e.replace_matches(&[(8..9, old.into(), new.into())], window, cx));
            assert_eq!(e.web_stats(), (2, 0));
            assert!(e.decorations(cx).iter().all(|d| d.style.underline.is_none()));
        }
    });
    cx.run_until_parked();
    editor.read_with(cx, |e, cx| {
        assert_eq!(e.web_stats(), (3, 1));
        assert_eq!(e.text_str().get(..14), Some("https://d.test"));
        assert!(e.state.read(cx).tokens().is_empty());
    });
    cx.simulate_keystrokes("ctrl-z");
    cx.run_until_parked();
    editor.read_with(cx, |e, _| {
        assert_eq!(e.text_str().get(..14), Some("https://c.test"));
        assert_eq!(e.web_stats().1, 1);
    });
    cx.simulate_keystrokes("ctrl-home");
    cx.simulate_input("x");
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert_eq!(e.web_stats().1, 0));
    cx.simulate_keystrokes("ctrl-z ctrl-home");
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert_eq!(e.web_stats().1, 1));
    cx.update(|_, cx| cx.write_to_clipboard(gpui::ClipboardItem::new_string("https://p.test ".into())));
    cx.simulate_keystrokes("ctrl-v");
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert_eq!(e.web_stats().1, 2));
}

#[gpui::test]
fn web_underlines_follow_scrolling_without_rescanning(cx: &mut TestAppContext) {
    let text = "[port](https://example.test/a)\n".repeat(1000);
    let (editor, cx) = editor(cx, ProseKind::Formatted, &text);
    editor.update(cx, |e, cx| {
        e.set_mark_settings(MarkSettings::default(), cx);
        e.enable_web(None, cx);
    });
    cx.run_until_parked();
    draw(cx);
    let marks = |cx: &mut gpui::VisualTestContext| editor.read_with(cx, |e, cx| {
        assert_eq!(e.web_stats(), (1, 1000));
        e.decorations(cx).into_iter().filter(|d| d.style.underline.is_some())
            .map(|d| d.range).collect::<Vec<_>>()
    });
    let first = marks(cx);
    assert_eq!(first.first(), Some(&(1..5)));
    assert!(first.len() < 512);
    cx.simulate_keystrokes("ctrl-end");
    cx.run_until_parked();
    draw(cx);
    draw(cx);
    assert_eq!(marks(cx).last(), Some(&(text.len() - 30..text.len() - 26)));
    cx.simulate_keystrokes("ctrl-home");
    cx.run_until_parked();
    draw(cx);
    draw(cx);
    assert_eq!(marks(cx).first(), Some(&(1..5)));
}

#[gpui::test]
fn web_reuses_only_exact_buffers_after_backspace(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, ProseKind::Formatted, "[port](https://example.test/a)");
    editor.update(cx, |e, cx| e.enable_web(None, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-home x");
    cx.run_until_parked();
    editor.read_with(cx, |e, _| assert_eq!(e.web_stats(), (2, 1)));
    cx.simulate_keystrokes("backspace");
    cx.run_until_parked();
    editor.read_with(cx, |e, cx| {
        assert_eq!(e.web_stats(), (2, 1));
        assert!(e.lacks("scene_editor::CopyWebAddress", cx).is_none());
    });
    cx.simulate_keystrokes("y");
    cx.run_until_parked();
    editor.read_with(cx, |e, cx| {
        assert_eq!(e.web_stats(), (3, 1));
        assert!(e.lacks("scene_editor::CopyWebAddress", cx).is_none());
    });
}

#[gpui::test]
fn web_menu_boundaries_and_selection(cx: &mut TestAppContext) {
    let text = "[a](https://a.test)[b](https://b.test) https://c.test ";
    let (editor, cx) = editor(cx, ProseKind::PlainText, text);
    editor.update(cx, |e, cx| {
        e.enable_web(None, cx);
        e.set_mark_settings(MarkSettings::quiet(), cx);
    });
    cx.run_until_parked();
    let edge = text.find("[b]").unwrap();
    let end = text.trim_end().len();
    for (range, expected) in [(edge..edge, true), (end..end, true), (1..edge, true), (1..edge+1, false)] {
        editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selections(vec![(range, false)], cx)));
        editor.read_with(cx, |e, cx| {
            let groups = e.context_menu_groups(cx);
            assert_eq!(groups.iter().flatten().any(|(label, _)| label == "Copy web address"), expected);
            assert_eq!(e.lacks("scene_editor::CopyWebAddress", cx).is_none(), expected);
            assert_eq!(e.lacks("scene_editor::OpenInBrowser", cx).is_none(), expected);
            assert_eq!(e.lacks("scene_editor::EditWebAddress", cx).is_none(), expected);
            assert_eq!(groups.iter().flatten().any(|(label, _)| label == "Open in browser…"), expected);
        });
    }
    editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selections(vec![(1..1, false), (3..3, false)], cx)));
    editor.read_with(cx, |e, cx| assert!(e.web_target(None, cx).is_none()));
    editor.update_in(cx, |e, window, cx| e.set_cursor(end, window, cx));
    draw(cx);
    editor.read_with(cx, |e, cx| {
        let state = e.state.read(cx);
        let space = state.range_to_bounds(&(end..end+1)).unwrap();
        assert!(e.web_target(Some(space.center()), cx).is_none());
        let last = state.range_to_bounds(&(end-1..end)).unwrap();
        assert!(e.web_target(Some(last.center()), cx).is_some());
    });
}

#[gpui::test]
fn web_unresolved_reference_labels_keep_ordinary_copy(cx: &mut TestAppContext) {
    let source = format!("https://source.example/{}", "x".repeat(4096 - "https://source.example/".len()));
    let text = format!("[h]: {source}\n\n{}[https://decoy.example/][h] [https://missing.example/][no] https://ok.test", "[harbor][h] ".repeat(32));
    let (editor, cx) = editor(cx, ProseKind::Formatted, &text);
    editor.update(cx, |e, cx| e.enable_web(None, cx));
    cx.run_until_parked();
    for label in ["https://decoy.example/", "https://missing.example/"] {
        let start = text.find(label).unwrap();
        editor.update(cx, |e, cx| e.state.update(cx, |s, cx| s.set_selected_range(start..start+label.len(), cx)));
        draw(cx);
        editor.read_with(cx, |e, cx| {
            assert!(e.web_target(None, cx).is_none());
            let bounds = e.state.read(cx).range_to_bounds(&(start..start+1)).unwrap();
            assert!(e.web_target(Some(bounds.center()), cx).is_none());
        });
        cx.dispatch_action(crate::editor::web::OpenInBrowser);
        assert!(cx.opened_url().is_none());
        cx.dispatch_action(gpui_base::input::Copy);
        cx.update(|_, cx| assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), label));
    }
    editor.update_in(cx, |e, window, cx| e.set_cursor(text.len(), window, cx));
    editor.read_with(cx, |e, cx| assert!(e.web_target(None, cx).is_some()));
}
