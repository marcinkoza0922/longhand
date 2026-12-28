//! Inspector navigation and bounded rendering of saved snapshots.

use super::*;
use crate::workspace::notes::{ShowExcerpts, excerpts::preview};
use longhand_core::note::web::{Bookmark, Excerpt, Source};

fn fixture(count: usize, text: &str) -> String {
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

fn click(selector: &'static str, cx: &mut VisualTestContext) {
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
