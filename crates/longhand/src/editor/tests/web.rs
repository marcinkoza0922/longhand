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
        e.enable_web(cx);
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
        e.enable_web(cx);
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
