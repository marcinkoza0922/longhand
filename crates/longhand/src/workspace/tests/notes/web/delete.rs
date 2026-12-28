//! Confirm and recover individual web excerpts through the inspector.

use super::excerpts::{click, fixture};
use super::*;
use crate::workspace::notes::{
    DeleteExcerpt, ShowExcerpts,
    bookmark::{AfterBookmarkWrite, Change, FailBookmarkWrite},
};
use longhand_core::vcs::history::{file_at, head_id};

fn keys(input: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(input);
    cx.run_until_parked();
}

fn ids(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    ws.read_with(cx, |ws, _| {
        ws.project
            .note(ws.open_note_path().unwrap())
            .unwrap()
            .bookmark()
            .unwrap()
            .excerpts()
            .iter()
            .map(|e| e.id.clone())
            .collect()
    })
}

#[gpui::test]
fn bookmark_delete_selection_and_cancel(cx: &mut TestAppContext) {
    let file = fixture(4, "Same passage");
    let (_dir, root, ws, cx) = setup(&[("a.md", &file), ("b.md", &file)], cx);
    cx.simulate_resize(gpui::size(gpui::px(1450.), gpui::px(900.)));
    open_item(&ws, note("a.md"), cx);
    for name in ["notes/a.md", "notes/b.md"] {
        if name.ends_with("b.md") {
            ws.update_in(cx, |ws, window, cx| {
                ws.open_to_side(note("b.md"), window, cx)
            });
            cx.run_until_parked();
        }
        let original = ids(&ws, cx);
        let [first, second, third, last] = original.as_slice() else {
            panic!("four entries")
        };
        run(ShowExcerpts, cx);
        keys("enter", cx);
        click("excerpt-delete", cx);
        assert!(cx.debug_bounds("delete-preview").is_some());
        keys("escape", cx);
        run(DeleteExcerpt, cx);
        click("cancel-delete", cx);
        assert_eq!(read(&root, name), file);
        assert_eq!(ids(&ws, cx), original);
        assert!(cx.debug_bounds("excerpt-detail").is_some());
        for (navigate, removed, survivor) in [
            ("", first, Some(second)),
            ("down enter", third, Some(last)),
            ("enter", last, Some(second)),
            ("enter", second, None),
        ] {
            if !navigate.is_empty() {
                keys(navigate, cx);
            }
            let before = ids(&ws, cx);
            click("excerpt-delete", cx);
            click("delete-excerpt", cx);
            assert_eq!(
                ids(&ws, cx),
                before
                    .into_iter()
                    .filter(|id| id != removed)
                    .collect::<Vec<_>>()
            );
            ws.read_with(cx, |ws, cx| {
                assert!(ws.panels.excerpts.snapshot(cx).is_none())
            });
            if let Some(id) = survivor {
                ws.read_with(cx, |ws, _| assert_eq!(ws.panels.excerpts.selection(), id));
            } else {
                ws.read_with(cx, |ws, cx| assert!(!ws.has_excerpts(cx)));
                cx.simulate_input("!");
                cx.run_until_parked();
                assert!(text(&ws, cx).contains('!'));
                keys("ctrl-z", cx);
                assert_eq!(text(&ws, cx), "Tide");
            }
        }
        assert!(read(&root, name).contains("https://current.test"));
    }
}

#[gpui::test]
fn bookmark_delete_checkpoint_retry_restore(cx: &mut TestAppContext) {
    let (dir, root, ws, cx) = setup(&[("a.md", HEADER)], cx);
    let chart = dir.path().join("chart.txt");
    fs::write(&chart, "Harbor").unwrap();
    open_item(&ws, note("a.md"), cx);
    ws.update(cx, |ws, cx| {
        let mut origin = ws.bookmark_origin(cx).unwrap();
        ws.save_bookmark(&mut origin, &Change::Add("Tide".into()), cx)
            .unwrap();
    });
    let file = "notes/a.md";
    let snapshot = read(&root, file);
    cx.simulate_input("High");
    cx.run_until_parked();
    let before = format!("{snapshot}High");
    run(ShowExcerpts, cx);
    keys("enter", cx);
    run(DeleteExcerpt, cx);
    let vcs = ws.update(cx, |ws, _| ws.vcs.take());
    click("delete-excerpt", cx);
    assert_eq!(read(&root, file), before);
    assert!(cx.debug_bounds("delete-error").is_some());
    let limit = ws.update(cx, |ws, _| {
        ws.vcs = vcs;
        std::mem::replace(&mut ws.project.manifest.versioning.max_file_mb, 0.)
    });
    click("delete-excerpt", cx);
    assert_eq!(read(&root, file), before);
    let journal = root.join(".git/longhand-update.json");
    fs::write(&journal, "{}").unwrap();
    ws.update(cx, |ws, _| {
        ws.project.manifest.versioning.max_file_mb = limit
    });
    click("delete-excerpt", cx);
    assert_eq!(read(&root, file), before);
    fs::remove_file(journal).unwrap();
    cx.update(|_, cx| cx.set_global(FailBookmarkWrite));
    click("delete-excerpt", cx);
    assert_eq!(read(&root, file), before);
    let revision = head_id(&root).unwrap();
    assert_eq!(
        file_at(&root, &revision, file).unwrap().unwrap(),
        before.as_bytes()
    );
    click("delete-excerpt", cx);
    assert_eq!(read(&root, file), format!("{HEADER}High"));
    ws.update(cx, |ws, cx| {
        ws.project.enable_item_links().unwrap();
        let file =
            longhand_core::research::copy_reference(&root, "research", &chart, None).unwrap();
        ws.project.refresh();
        ws.project
            .attach_files(
                &path("a.md"),
                &[longhand_core::items::ItemPath::parse(&file).unwrap()],
            )
            .unwrap();
        ws.refresh_page_files();
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("attachments").is_some());
    keys("ctrl-z", cx);
    assert_eq!(text(&ws, cx), "");
    ws.update_in(cx, |ws, window, cx| {
        let doc = ws.history_doc().unwrap();
        let attachments = ws.project.attachments(&path("a.md")).unwrap();
        ws.restore_version(&revision, &doc, "then", window, cx);
        assert_eq!(ws.project.attachments(&path("a.md")).unwrap(), attachments);
    });
    assert_eq!(read(&root, file), before);
}

#[gpui::test]
fn bookmark_delete_stale_and_competing_write(cx: &mut TestAppContext) {
    let file = fixture(1, "Tide");
    let (_dir, root, ws, cx) = setup(&[("a.md", &file), ("b.md", &file)], cx);
    open_item(&ws, note("a.md"), cx);
    run(ShowExcerpts, cx);
    keys("enter", cx);
    run(DeleteExcerpt, cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.open_to_side(note("b.md"), window, cx)
    });
    cx.run_until_parked();
    click("delete-excerpt", cx);
    assert_eq!(read(&root, "notes/a.md"), file);
    assert_eq!(read(&root, "notes/b.md"), file);
    run(ShowExcerpts, cx);
    keys("enter", cx);
    run(DeleteExcerpt, cx);
    let external = file.replace("Tide", "Sea");
    write(&root, "b.md", &external);
    click("delete-excerpt", cx);
    assert_eq!(read(&root, "notes/b.md"), external);
    write(&root, "b.md", &file);
    run(DeleteExcerpt, cx);
    cx.update(|_, cx| {
        cx.set_global(AfterBookmarkWrite(|path| {
            assert!(!fs::read_to_string(path).unwrap().contains("old0.test"));
            fs::write(path, HEADER).unwrap();
        }))
    });
    click("delete-excerpt", cx);
    assert_eq!(read(&root, "notes/b.md"), HEADER);
    assert!(ids(&ws, cx).is_empty());
    ws.update_in(cx, |ws, window, cx| ws.reload_open(window, cx));
    cx.run_until_parked();
    assert_eq!(text(&ws, cx), "");
    assert!(ids(&ws, cx).is_empty());
}
