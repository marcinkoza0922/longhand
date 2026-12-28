//! Inspector navigation and bounded rendering of saved snapshots.

use super::*;
use crate::workspace::notes::{ShowExcerpts, excerpts::preview};
use longhand_core::note::web::{Bookmark, Excerpt, Source};
use longhand_core::web::WebAddress;

pub(super) fn fixture(count: usize, text: &str) -> String {
    let source = Source {
        url: "https://current.test".into(),
        author: None,
        publication: None,
        accessed: None,
    };
    let page = Bookmark::new(&source).unwrap();
    let mut file = page.header().strip_suffix("```\n").unwrap().to_owned();
    for i in 0..count {
        let saved = Source {
            url: format!("HTTPS://old{i}.test:443/#map"),
            author: Some("Ada".into()),
            publication: Some("Port".into()),
            accessed: Some("2024-02-29".into()),
        };
        let entry = Excerpt {
            id: uuid::Uuid::new_v4().to_string(),
            text: text.into(),
            source: saved,
        };
        let line = page.with_excerpt(&entry).unwrap();
        file.push_str(line.header().lines().nth(2).unwrap());
        file.push('\n');
    }
    file.push_str("```\nTide");
    file
}

pub(super) fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let at = cx.debug_bounds(selector).unwrap().center();
    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn bookmark_excerpts_in_both_roots(cx: &mut TestAppContext) {
    let quote = "  **Tide**\nhttps://inert.test/\n   ";
    let file = fixture(2, quote);
    let (dir, root, ws, cx) = setup(
        &[
            ("a.md", &file),
            ("plain.md", ""),
            ("empty.md", HEADER),
            ("raw.md", "```longhand-web-v1\n{}\n```\n"),
        ],
        cx,
    );
    fs::create_dir_all(root.join("research")).unwrap();
    fs::write(root.join("research/b.md"), &file).unwrap();
    refresh(&ws, cx);
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(820.)));
    for name in ["plain.md", "empty.md", "raw.md"] {
        open_item(&ws, note(name), cx);
        run(ShowExcerpts, cx);
        assert!(cx.debug_bounds("excerpts").is_none());
        click("page-more", cx);
        assert!(cx.debug_bounds("menu-item-Show excerpts").is_none());
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
    }
    for name in ["notes/a.md", "research/b.md"] {
        let page = NotePath::page_path(name).unwrap();
        open_item(&ws, BinderRef::Note(page.clone()), cx);
        let ids = ws.update_in(cx, |ws, window, cx| {
            if name.starts_with("research") {
                let attachment = dir.path().join("chart.txt");
                fs::write(&attachment, "Harbor").unwrap();
                ws.project.enable_item_links().unwrap();
                let path =
                    longhand_core::research::copy_reference(&root, "research", &attachment, None)
                        .unwrap();
                ws.project.refresh();
                ws.project
                    .attach_files(
                        &page,
                        &[longhand_core::items::ItemPath::parse(&path).unwrap()],
                    )
                    .unwrap();
                ws.refresh_page_files();
            }
            ws.set_inspector_shown(false, window, cx);
            ws.project
                .note(&page)
                .unwrap()
                .bookmark()
                .unwrap()
                .excerpts()
                .iter()
                .map(|e| e.id.clone())
                .collect::<Vec<_>>()
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("excerpts").is_none());
        click("page-more", cx);
        click("menu-item-Show excerpts", cx);
        assert!(cx.debug_bounds("excerpts").is_some());
        assert_eq!(
            cx.debug_bounds("attachments").is_some(),
            name.starts_with("research")
        );
        let [first, second] = ids.as_slice() else {
            panic!("Expected two quotations")
        };
        assert_eq!(
            ws.read_with(cx, |ws, _| ws.panels.excerpts.selection().to_owned()),
            *first
        );
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();
        assert_eq!(
            ws.read_with(cx, |ws, _| ws.panels.excerpts.selection().to_owned()),
            *second
        );
        assert_eq!(
            ws.read_with(cx, |ws, cx| ws.panels.excerpts.snapshot(cx)),
            Some((
                quote.into(),
                "HTTPS://old1.test:443/#map".into(),
                "Ada · Port · 2024-02-29".into()
            ))
        );
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(cx.debug_bounds("excerpt-detail").is_none());
        let row = Box::leak(format!("excerpt-{first}").into_boxed_str());
        click(row, cx);
        assert_eq!(
            ws.read_with(cx, |ws, cx| ws.panels.excerpts.snapshot(cx))
                .unwrap()
                .1,
            "HTTPS://old0.test:443/#map"
        );
        cx.simulate_keystrokes("escape escape ctrl-shift-p");
        cx.run_until_parked();
        answer("show excerpts", cx);
        assert!(cx.debug_bounds(row).is_some());
        assert_eq!(read(&root, name), file);
        assert!(cx.opened_url().is_none());
    }
}

#[gpui::test]
fn bookmark_excerpts_follow_leading_pane_and_edit_menu(cx: &mut TestAppContext) {
    let file = fixture(2, "Tide");
    let (_dir, root, ws, cx) = setup(&[("a.md", &file), ("b.md", &fixture(1, "Sea"))], cx);
    cx.simulate_resize(gpui::size(gpui::px(1450.), gpui::px(850.)));
    open_item(&ws, note("a.md"), cx);
    edit("Show excerpts", cx);

    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("excerpt-detail").is_some());
    ws.update_in(cx, |ws, window, cx| {
        ws.open_to_side(note("b.md"), window, cx)
    });
    cx.run_until_parked();
    run(ShowExcerpts, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.panels.excerpts.snapshot(cx))
            .unwrap()
            .0,
        "Sea"
    );
    ws.update_in(cx, |ws, window, cx| {
        ws.set_inspector_shown(false, window, cx)
    });
    open_item(&ws, note("a.md"), cx);
    assert!(cx.debug_bounds("excerpts").is_none());
    run(ShowExcerpts, cx);
    assert!(cx.debug_bounds("excerpt-detail").is_none());
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.panels.excerpts.snapshot(cx))
            .unwrap()
            .0,
        "Tide"
    );
    write(&root, "a.md", &fixture(1, "New"));
    refresh(&ws, cx);
    assert_eq!(open_id(&ws, cx), note("a.md").id().to_string());
    assert!(cx.debug_bounds("excerpts").is_some());
    assert!(cx.debug_bounds("excerpt-detail").is_none());
    run(ShowExcerpts, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.panels.excerpts.snapshot(cx))
            .unwrap()
            .0,
        "New"
    );
}

#[gpui::test]
fn bookmark_excerpts_virtualize_near_limit(cx: &mut TestAppContext) {
    let text = "潮".repeat(600);
    let file = fixture(520, &text);
    assert!((950_000..=1_048_576).contains(&file.len()));
    let (_dir, root, ws, cx) = setup(&[("a.md", &file)], cx);
    open_item(&ws, note("a.md"), cx);
    ws.update(cx, |ws, _| ws.panels.excerpts.rows = 0);
    run(ShowExcerpts, cx);
    assert!(preview(&text).chars().count() <= 99);
    ws.read_with(cx, |ws, cx| {
        assert!((1..100).contains(&ws.panels.excerpts.rows));
        assert!(ws.panels.excerpts.snapshot(cx).is_none());
    });
    fs::remove_file(root.join("notes/a.md")).unwrap();
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.panels.excerpts.snapshot(cx))
            .unwrap()
            .0,
        text
    );
}

pub(super) fn edit(label: &str, cx: &mut VisualTestContext) {
    let action = cx.update(|_, cx| {
        let menus = crate::menus::build(
            crate::menus::Options {
                project: true,
                mnemonics: false,
            },
            cx,
        );
        menus
            .iter()
            .find(|menu| menu.name.as_ref() == "Edit")
            .unwrap()
            .items
            .iter()
            .find_map(|item| match item {
                gpui::MenuItem::Action {
                    name,
                    action,
                    disabled: false,
                    ..
                } if name.as_ref() == label => Some(action.boxed_clone()),
                _ => None,
            })
            .unwrap()
    });
    cx.update(|window, cx| window.dispatch_action(action, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn bookmark_excerpts_copy_and_review_saved_destination(cx: &mut TestAppContext) {
    use super::source::copied;
    let quote = "  **海**\nhttps://inert.test/\n  ";
    let url = "HTTPS://Bücher.test:443/film?t=42#map";
    let initial = HEADER.replace("https://example.test", url);
    let (_dir, root, ws, cx) = setup(&[("a.md", &initial), ("draft.md", "Draft")], cx);
    let calls = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = calls.clone();
    cx.update(|_, cx| {
        cx.set_global(crate::editor::web::review::BrowserHandler(Box::new(move |url| {
            assert_eq!(url, "https://xn--bcher-kva.test/film?t=42#map");
            count.set(count.get() + 1);
            if count.get() == 1 {
                Err("Browser unavailable. Try again or copy the address.")
            } else {
                Ok(())
            }
        })));
    });
    cx.simulate_resize(gpui::size(gpui::px(1450.), gpui::px(900.)));
    open_item(&ws, note("a.md"), cx);
    ws.update(cx, |ws, cx| {
        use crate::workspace::notes::bookmark::Change;
        let mut origin = ws.bookmark_origin(cx).unwrap();
        ws.save_bookmark(&mut origin, &Change::Add(quote.into()), cx).unwrap();
        let mut origin = ws.bookmark_origin(cx).unwrap();
        let source = Source {
            url: "https://current.test".into(),
            author: None,
            publication: None,
            accessed: None,
        };
        ws.save_bookmark(&mut origin, &Change::Source(source), cx).unwrap();
    });
    let file = read(&root, "notes/a.md");
    open_item(&ws, note("draft.md"), cx);
    let draft = editor(&ws, cx);
    cx.simulate_input("Tide");
    cx.run_until_parked();
    let before = draft.read_with(cx, |e, cx| (e.text_str().to_owned(), e.selection(cx)));
    ws.update_in(cx, |ws, window, cx| ws.open_to_side(note("a.md"), window, cx));
    cx.run_until_parked();
    run(ShowExcerpts, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(cx.debug_bounds("excerpt-copy").is_some());
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    ws.update_in(cx, |ws, window, _| assert!(ws.panels.excerpts.copy_focused(window)));
    cx.simulate_keystrokes("enter");
    cx.simulate_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse("enter").unwrap() });
    cx.run_until_parked();
    assert_eq!(copied(cx), quote);
    click("excerpt-address", cx);
    assert_eq!(copied(cx), url);
    click("excerpt-open", cx);
    assert!(cx.debug_bounds("web-host").is_some());
    click("web-copy", cx);
    assert_eq!(copied(cx), url);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.opened_url().is_none());
    click("excerpt-open", cx);
    write(&root, "a.md", &fixture(1, quote));
    click("web-open", cx);
    assert!(cx.opened_url().is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    write(&root, "a.md", &file);
    click("excerpt-open", cx);
    assert_eq!(calls.get(), 0);
    click("web-open", cx);
    assert_eq!(calls.get(), 1);
    click("web-copy", cx);
    assert_eq!(copied(cx), url);
    click("web-open", cx);
    assert_eq!(calls.get(), 2);
    assert!(cx.debug_bounds("web-open").is_none());
    assert_eq!(read(&root, "notes/a.md"), file);
    assert_eq!(draft.read_with(cx, |e, cx| (e.text_str().to_owned(), e.selection(cx))), before);
}

#[gpui::test]
fn bookmark_excerpts_limits_after_reopen(cx: &mut TestAppContext) {
    use super::source::copied;
    let prefix = "https://example.test/";
    let exact = format!("HTTPS://EXAMPLE.TEST:443/{}", "a".repeat(8192 - 25));
    let encoded = format!("{prefix}{}é", "a".repeat(8165));
    let (_dir, root, ws, cx) = setup(&[("other.md", "")], cx);
    cx.simulate_resize(gpui::size(gpui::px(1280.), gpui::px(900.)));
    for section in ["notes", "research"] {
        fs::create_dir_all(root.join(section)).unwrap();
        for url in [&exact, &encoded] {
            let name = format!("{section}/map.md");
            let file = fixture(1, "Tide").replace("HTTPS://old0.test:443/#map", url);
            let item = BinderRef::Note(NotePath::page_path(&name).unwrap());
            fs::write(root.join(&name), &file).unwrap();
            refresh(&ws, cx);
            open_item(&ws, item.clone(), cx);
            open_item(&ws, note("other.md"), cx);
            open_item(&ws, item.clone(), cx);
            run(ShowExcerpts, cx);
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
            click("excerpt-open", cx);
            cx.simulate_keystrokes("ctrl-a ctrl-c");
            cx.run_until_parked();
            assert_eq!(copied(cx), WebAddress::parse(url).unwrap().browser_url());
            click("web-copy", cx);
            assert_eq!(copied(cx), *url);
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
            open_item(&ws, note("other.md"), cx);
            fs::write(root.join(&name), file.replace(url, &format!("{url}a"))).unwrap();
            refresh(&ws, cx);
            open_item(&ws, item, cx);
            run(ShowExcerpts, cx);
            assert!(cx.debug_bounds("excerpts").is_none());
            assert!(cx.opened_url().is_none());
            open_item(&ws, note("other.md"), cx);
        }
    }
}
