//! Capture through each command surface and compare the inspector with disk.

use super::{
    excerpts::edit,
    source::{click, copied},
    *,
};
use crate::workspace::notes::{AddExcerpt, bookmark::AfterBookmarkWrite};
use longhand_core::note::Note;

fn keys(keys: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

#[gpui::test]
fn bookmark_capture_repeated_in_both_roots(cx: &mut TestAppContext) {
    let file = HEADER.replace(
        "\"extra\":42",
        r#""author":"Ada","publication":"Port","accessed":"2024-02-29","extra":42"#,
    );
    let (_dir, root, ws, cx) = setup(&[("a.md", &file)], cx);
    fs::create_dir_all(root.join("research")).unwrap();
    fs::write(root.join("research/b.md"), &file).unwrap();
    refresh(&ws, cx);
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(820.)));
    let quote = "  **海** <b>\"--...\"</b>\n```\n  ";
    for name in ["notes/a.md", "research/b.md"] {
        let path = NotePath::page_path(name).unwrap();
        open_item(&ws, BinderRef::Note(path.clone()), cx);
        cx.simulate_input("Tide");
        cx.run_until_parked();
        let mut previous = String::new();
        for index in 0..3 {
            ws.update_in(cx, |ws, window, cx| {
                ws.set_inspector_shown(false, window, cx)
            });
            cx.run_until_parked();
            assert!(cx.debug_bounds("excerpts").is_none());
            cx.update(|_, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string("unrelated".into()))
            });
            match index {
                0 => {
                    click("page-more", cx);
                    click("menu-item-Add excerpt…", cx);
                }
                1 => edit("Add excerpt…", cx),
                _ => {
                    keys("ctrl-shift-p", cx);
                    answer("add excerpt", cx);
                }
            }
            assert!(cx.debug_bounds("save-excerpt").is_some());
            if index == 0 {
                cx.simulate_input("  **海** <b>\"--...\"</b>");
                keys("enter", cx);
                cx.simulate_input("```");
                keys("enter", cx);
                cx.simulate_input("  ");
                keys("ctrl-enter", cx);
            } else {
                cx.update(|_, cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                        quote.replacen('\n', "\r\n", 1).replace("```\n", "```\r"),
                    ))
                });
                keys("ctrl-v", cx);
                click("save-excerpt", cx);
            }
            assert!(cx.debug_bounds("save-excerpt").is_none());
            let saved = Note::parse(&path, &read(&root, name));
            assert_eq!(saved.prose(), "Tide");
            let page = saved.bookmark().unwrap();
            assert_eq!(page.excerpts().len(), index + 1);
            let entry = page.excerpts().last().unwrap();
            assert_eq!(entry.source, *page.source());
            assert_eq!(entry.text, quote);
            assert_ne!(entry.id, previous);
            assert_eq!(
                ws.read_with(cx, |ws, _| ws.panels.excerpts.selection().to_owned()),
                entry.id
            );
            assert_eq!(
                ws.read_with(cx, |ws, cx| ws.panels.excerpts.snapshot(cx)),
                Some((
                    quote.into(),
                    "https://example.test".into(),
                    "Ada · Port · 2024-02-29".into()
                ))
            );
            previous.clone_from(&entry.id);
            keys("escape escape", cx);
        }
        keys("ctrl-z ctrl-s", cx);
        assert_eq!(Note::parse(&path, &read(&root, name)).prose(), "");
    }
}

#[gpui::test]
fn bookmark_capture_validation_retry_and_cancel(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("a.md", HEADER)], cx);
    open_item(&ws, note("a.md"), cx);
    run(AddExcerpt, cx);
    keys("ctrl-enter", cx);
    assert!(cx.debug_bounds("save-excerpt").is_some());
    cx.simulate_input("  ");
    keys("ctrl-enter", cx);
    assert_eq!(read(&root, "notes/a.md"), HEADER);
    keys("ctrl-a", cx);
    cx.simulate_input("Tide");
    keys("escape", cx);
    assert_eq!(read(&root, "notes/a.md"), HEADER);
    run(AddExcerpt, cx);
    cx.simulate_input("Tide");
    let file = root.join("notes/a.md");
    let original = fs::metadata(&file).unwrap().permissions();
    let mut readonly = original.clone();
    readonly.set_readonly(true);
    fs::set_permissions(&file, readonly).unwrap();
    click("save-excerpt", cx);
    keys("ctrl-a ctrl-c", cx);
    assert_eq!(copied(cx), "Tide");
    fs::set_permissions(&file, original).unwrap();
    click("save-excerpt", cx);
    assert!(read(&root, "notes/a.md").contains("Tide"));
}

#[gpui::test]
fn bookmark_capture_competing_write_never_replays(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("a.md", HEADER)], cx);
    open_item(&ws, note("a.md"), cx);
    cx.update(|_, cx| {
        cx.set_global(AfterBookmarkWrite(|file| {
            let saved = fs::read_to_string(file).unwrap();
            assert!(saved.contains("Tide"));
            fs::write(
                file,
                saved
                    .replace("Tide", "Sea")
                    .replace("example.test", "competitor.test"),
            )
            .unwrap();
        }))
    });
    run(AddExcerpt, cx);
    cx.simulate_input("Tide");
    click("save-excerpt", cx);
    let competing = read(&root, "notes/a.md");
    assert!(competing.contains("Sea"));
    click("save-excerpt", cx);
    assert_eq!(read(&root, "notes/a.md"), competing);
    assert!(cx.debug_bounds("excerpt-detail").is_none());
    assert!(cx.debug_bounds("save-excerpt").is_some());
    keys("ctrl-a ctrl-c", cx);
    assert_eq!(copied(cx), "Tide");
}

#[gpui::test]
fn bookmark_capture_retries_failed_flush_and_full_disk(cx: &mut TestAppContext) {
    use crate::workspace::notes::bookmark::FailBookmarkWrite;
    let (_dir, root, ws, cx) = setup(&[("a.md", HEADER)], cx);
    open_item(&ws, note("a.md"), cx);
    cx.simulate_input("Draft");
    cx.run_until_parked();
    run(AddExcerpt, cx);
    cx.simulate_input("Tide");
    let sidecar = root.join("annotations/notes/a.md.jsonl");
    fs::create_dir_all(&sidecar).unwrap();
    click("save-excerpt", cx);
    assert_eq!(read(&root, "notes/a.md"), format!("{HEADER}Draft"));
    fs::remove_dir(&sidecar).unwrap();
    cx.update(|_, cx| cx.set_global(FailBookmarkWrite));
    click("save-excerpt", cx);
    assert_eq!(read(&root, "notes/a.md"), format!("{HEADER}Draft"));
    keys("ctrl-a ctrl-c", cx);
    assert_eq!(copied(cx), "Tide");
    click("save-excerpt", cx);
    let saved = Note::parse(&path("a.md"), &read(&root, "notes/a.md"));
    assert_eq!(saved.prose(), "Draft");
    assert_eq!(saved.bookmark().unwrap().excerpts().len(), 1);
}

#[gpui::test]
fn bookmark_capture_rejects_refresh_and_pane_switch(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("a.md", HEADER), ("b.md", HEADER)], cx);
    open_item(&ws, note("a.md"), cx);
    run(AddExcerpt, cx);
    cx.simulate_input("Tide");
    let changed = HEADER.replace("example.test", "new.test");
    fs::write(root.join("notes/a.md"), &changed).unwrap();
    refresh(&ws, cx);
    click("save-excerpt", cx);
    assert_eq!(read(&root, "notes/a.md"), changed);
    keys("escape", cx);
    run(AddExcerpt, cx);
    cx.simulate_input("Tide");
    ws.update_in(cx, |ws, window, cx| {
        ws.open_to_side(note("b.md"), window, cx)
    });
    cx.run_until_parked();
    click("save-excerpt", cx);
    assert_eq!(read(&root, "notes/a.md"), changed);
    assert_eq!(read(&root, "notes/b.md"), HEADER);
}
