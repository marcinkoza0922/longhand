//! Bookmark source commands and the shared destination review.

use super::*;
use crate::workspace::notes::{CopyBookmarkSource, OpenBookmarkSource};
use longhand_core::web::WebAddress;

pub(super) fn click(name: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(name).unwrap_or_else(|| panic!("Missing {name}"));
    cx.simulate_click(bounds.center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

pub(super) fn copied(cx: &mut VisualTestContext) -> String {
    cx.update(|_, cx| {
        let item = cx.read_from_clipboard().unwrap();
        assert!(matches!(item.entries(), [gpui::ClipboardEntry::String(_)]));
        item.text().unwrap()
    })
}

fn page(url: &str) -> String {
    format!("{}https://other.test/map", HEADER.replace("https://example.test", url))
}

#[gpui::test]
fn bookmark_source_menu_and_palette_keep_text_links_distinct(cx: &mut TestAppContext) {
    let url = "HTTPS://Bücher.test:443/film?t=42#part";
    let file = page(url);
    let (_dir, root, ws, cx) = setup(&[("map.md", &file)], cx);
    cx.simulate_resize(gpui::size(gpui::px(640.), gpui::px(680.)));
    open_item(&ws, note("map.md"), cx);
    cx.simulate_keystrokes("right shift-right");
    cx.run_until_parked();
    let body = editor(&ws, cx);
    let selection = body.read_with(cx, |e, cx| e.selection(cx));
    run(crate::editor::web::CopyWebAddress, cx);
    assert_eq!(copied(cx), "https://other.test/map");
    click("page-more", cx);
    assert!(cx.debug_bounds("menu-item-Attach file…").is_some());
    click("menu-item-Copy web address", cx);
    assert_eq!(copied(cx), url);
    click("page-more", cx);
    click("menu-item-Open in browser…", cx);
    assert!(cx.debug_bounds("web-host").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.opened_url().is_none());
    click("bookmark-source", cx);
    click("web-copy", cx);
    assert_eq!(copied(cx), url);
    click("web-open", cx);
    assert_eq!(cx.opened_url().as_deref(), Some("https://xn--bcher-kva.test/film?t=42#part"));
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    answer("copy bookmark source address", cx);
    assert_eq!(copied(cx), url);
    assert_eq!(body.read_with(cx, |e, cx| e.selection(cx)), selection);
    assert_eq!(read(&root, "notes/map.md"), file);
}

#[gpui::test]
fn bookmark_source_rechecks_disk_and_revision(cx: &mut TestAppContext) {
    let file = page("https://example.test");
    let (_dir, root, ws, cx) = setup(&[("map.md", &file)], cx);
    open_item(&ws, note("map.md"), cx);
    run(OpenBookmarkSource, cx);
    write(&root, "map.md", &page("https://other.test"));
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("keep".into()));
    click("web-copy", cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(copied(cx), "keep");
    cx.run_until_parked();
    assert!(cx.opened_url().is_none());
    assert!(cx.debug_bounds("web-open").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    write(&root, "map.md", &file);
    run(OpenBookmarkSource, cx);
    editor(&ws, cx).update_in(cx, |e, window, cx| e.state().update(cx, |s, cx| s.replace("Changed", window, cx)));
    click("web-open", cx);
    assert!(cx.opened_url().is_none());
}

#[gpui::test]
fn bookmark_source_limits_after_reopen(cx: &mut TestAppContext) {
    let prefix = "https://example.test/";
    let exact = format!("HTTPS://EXAMPLE.TEST:443/{}", "a".repeat(8192 - 25));
    let encoded = format!("{prefix}{}é", "a".repeat(8192 - prefix.len() - 6));
    for url in [&exact, &encoded] {
        let address = WebAddress::parse(url).unwrap();
        let (_dir, root, ws, cx) = setup(&[("map.md", &page(url)), ("other.md", "")], cx);
        open_item(&ws, note("map.md"), cx);
        open_item(&ws, note("other.md"), cx);
        open_item(&ws, note("map.md"), cx);
        run(CopyBookmarkSource, cx);
        assert_eq!(copied(cx), *url);
        run(OpenBookmarkSource, cx);
        cx.simulate_keystrokes("ctrl-a ctrl-c");
        cx.run_until_parked();
        assert_eq!(copied(cx), address.browser_url());
        cx.simulate_keystrokes("tab ctrl-a ctrl-c");
        cx.run_until_parked();
        assert_eq!(copied(cx), *url);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(cx.opened_url().as_deref(), Some(address.browser_url()));
        write(&root, "map.md", &page(&format!("{url}a")));
        refresh(&ws, cx);
        assert!(cx.debug_bounds("bookmark-source").is_none());
    }
}

#[gpui::test]
fn bookmark_edit_source_retry_and_clear(cx: &mut TestAppContext) {
    use longhand_core::vcs::history::{file_at, head_id};
    let file = "notes/map.md";
    let before = page("HTTPS://Example.test:443/a").replace(
        "\"extra\":42", r#""author":"Ada","publication":"Port","accessed":"2024-02-29","extra":42"#);
    let (_dir, root, ws, cx) = setup(&[("map.md", &before)], cx);
    open_item(&ws, note("map.md"), cx);
    click("page-more", cx);
    click("menu-item-Edit source…", cx);
    cx.simulate_keystrokes("ctrl-a ctrl-c");
    cx.run_until_parked();
    assert_eq!(copied(cx), "HTTPS://Example.test:443/a");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(read(&root, file), before);
    let head = head_id(&root);
    cx.simulate_keystrokes("ctrl-shift-p");
    cx.run_until_parked();
    answer("edit source", cx);
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("https://example.test/c");
    for value in ["Ada", "Port", "2024-02-29"] {
        cx.simulate_keystrokes("tab ctrl-a ctrl-c");
        cx.run_until_parked();
        assert_eq!(copied(cx), value);
        cx.simulate_keystrokes("backspace");
    }
    let vcs = ws.update(cx, |ws, _| ws.vcs.take());
    click("save-web-source", cx);
    assert_eq!(read(&root, file), before);
    assert_eq!(head_id(&root), head);
    ws.update(cx, |ws, _| ws.vcs = vcs);
    click("save-web-source", cx);
    assert!(cx.debug_bounds("save-web-source").is_none());
    let checkpoint = head_id(&root).unwrap();
    assert_eq!(file_at(&root, &checkpoint, file).unwrap().unwrap(), before.as_bytes());
    let saved = read(&root, file);
    assert!(saved.contains("https://example.test/c"));
    assert!(saved.contains("\"extra\":42"));
    assert!(!saved.contains("Ada"));
    assert!(!saved.contains("Port"));
    assert!(!saved.contains("2024-02-29"));
}

#[gpui::test]
fn bookmark_edit_source_validation_and_cancel(cx: &mut TestAppContext) {
    use crate::config::{Config, Preset};
    use crate::workspace::notes::EditBookmarkSource;
    let (_dir, root, ws, cx) = setup(&[("map.md", HEADER)], cx);
    open_item(&ws, note("map.md"), cx);
    for preset in [Preset::Standard, Preset::Helix, Preset::Vim] {
        cx.update(|_, cx| {
            cx.global_mut::<Config>().keymap.preset = preset;
            crate::keymap::reload(cx);
        });
        run(EditBookmarkSource, cx);
        cx.simulate_keystrokes("tab tab tab");
        answer("2023-02-29", cx);
        assert!(cx.debug_bounds("save-web-source").is_some());
        cx.simulate_keystrokes("ctrl-a ctrl-c");
        cx.run_until_parked();
        assert_eq!(copied(cx), "2023-02-29");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("save-web-source").is_none());
        assert_eq!(read(&root, "notes/map.md"), HEADER);
    }
}

#[gpui::test]
fn bookmark_edit_source_rejects_overflow_and_stale_input(cx: &mut TestAppContext) {
    use crate::workspace::notes::EditBookmarkSource;
    let (_dir, root, ws, cx) = setup(&[("map.md", HEADER)], cx);
    open_item(&ws, note("map.md"), cx);
    run(EditBookmarkSource, cx);
    let prefix = "https://example.test/";
    for url in [
        format!("{prefix}{}", "x".repeat(8193 - prefix.len())),
        format!("{prefix}{}é", "x".repeat(8192 - prefix.len() - 5)),
    ] {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(url));
        cx.simulate_keystrokes("ctrl-a ctrl-v");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(cx.debug_bounds("save-web-source").is_some());
        assert_eq!(read(&root, "notes/map.md"), HEADER);
    }
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("https://example.test/c");
    let changed = page("https://example.test/other");
    write(&root, "map.md", &changed);
    refresh(&ws, cx);
    click("save-web-source", cx);
    assert_eq!(read(&root, "notes/map.md"), changed);
    assert!(cx.debug_bounds("save-web-source").is_some());
    cx.simulate_keystrokes("ctrl-a ctrl-c");
    cx.run_until_parked();
    assert_eq!(copied(cx), "https://example.test/c");
}
