//! Follow an EPUB through the binder, both reader entry points and reopening.
use super::*;
use gpui::{Modifiers, MouseButton, VisualTestContext, point, px, size};
use std::io::{Cursor, Write as _};

fn reference_epub(name: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut file = |path: &str, data: &str| {
        zip.start_file(path, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(data.as_bytes()).unwrap();
    };
    file("mimetype", "application/epub+zip");
    file(
        "META-INF/container.xml",
        r#"<container><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>"#,
    );
    file(
        "book.opf",
        r#"<package><manifest>
        <item id="a" href="cover.xhtml" media-type="application/xhtml+xml"/>
        <item id="b" href="book.xhtml" media-type="application/xhtml+xml"/>
        </manifest><spine><itemref idref="a"/><itemref idref="b"/></spine></package>"#,
    );
    file("cover.xhtml", &format!("<body><h1>{name}</h1></body>"));
    let rows = "<p>The morning boat leaves before dawn.</p>".repeat(80);
    file(
        "book.xhtml",
        &format!("<body><h1>On the water</h1>{rows}<p>Ferry crossing</p>{rows}</body>"),
    );
    zip.finish().unwrap().into_inner()
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(selector).expect(selector);
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn epub_reader_navigates_finds_and_resumes_the_same_edition(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = super::super::setup_with_root(cx);
    let path = "notes/Route.EPUB";
    let other = "research/Route.epub";
    let data = reference_epub("The ferry");
    for file in [path, other] {
        fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        fs::write(root.join(file), &data).unwrap();
    }
    let open = |path: &str, cx: &mut VisualTestContext| {
        workspace.update_in(cx, |ws, w, cx| {
            ws.refresh_from_disk(w, cx);
            ws.open_research(path.into(), true, w, cx);
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("epub-text").is_some());
        assert!(cx.debug_bounds("edit-file-notes").is_none());
    };
    let position = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| {
            let states = ws.current_view_states(cx);
            let pos = &states[&format!("epub-{path}")];
            ["section", "paragraph", "size"].map(|key| pos[key].as_integer().unwrap())
        })
    };
    open(path, cx);
    assert_eq!(position(cx), [0, 0, 18]);
    click("epub-left", cx);
    assert_eq!(position(cx), [0, 0, 18]);
    click("epub-right", cx);
    assert_eq!(position(cx), [1, 0, 18]);
    click("epub-=", cx);
    assert_eq!(position(cx), [1, 0, 20]);
    cx.simulate_keystrokes("pagedown");
    cx.run_until_parked();
    assert!(position(cx)[1] > 0);
    cx.simulate_keystrokes("home o");
    cx.simulate_input("water");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(position(cx), [1, 0, 20]);
    cx.simulate_keystrokes("g");
    cx.simulate_input("1");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(position(cx), [0, 0, 20]);
    cx.simulate_keystrokes("ctrl-f");
    cx.simulate_input("FERRY CROSSING");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(position(cx), [1, 81, 20]);
    assert!(cx.debug_bounds("epub-1-81").is_some());
    open(other, cx);
    open(path, cx);
    assert_eq!(position(cx), [1, 81, 20]);
    cx.simulate_resize(size(px(900.), px(640.)));
    cx.run_until_parked();
    click("toggle-file-details", cx);
    assert!(cx.debug_bounds("edit-file-notes").is_some());
    assert!(cx.debug_bounds("epub-text").unwrap().size.height > px(0.));
    assert_eq!(fs::read(root.join(path)).unwrap(), data);
    open(other, cx);
    fs::write(root.join(path), reference_epub("New edition")).unwrap();
    open(path, cx);
    assert_eq!(position(cx), [0, 0, 18]);
}

#[gpui::test]
fn epub_page_keys_cross_sections_and_text_can_be_copied(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = super::super::setup_with_root(cx);
    let path = "research/Boat.epub";
    fs::write(root.join(path), reference_epub("Boat")).unwrap();
    workspace.update_in(cx, |ws, w, cx| {
        ws.refresh_from_disk(w, cx);
        ws.open_research(path.into(), true, w, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("pagedown");
    cx.run_until_parked();
    let row = cx.debug_bounds("epub-1-1").unwrap();
    let y = row.top() + px(10.);
    let start = point(row.left() + px(16.), y);
    let end = point(row.right() - px(16.), y);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes("ctrl-c");
    assert_eq!(
        cx.read_from_clipboard().unwrap().text().unwrap(),
        "The morning boat leaves before dawn."
    );
    cx.simulate_keystrokes("pageup");
    cx.run_until_parked();
    assert!(cx.debug_bounds("epub-0-0").is_some());
}

#[gpui::test]
fn broken_epub_keeps_notes_and_file_actions(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = super::super::setup_with_root(cx);
    let path = "research/Broken.epub";
    fs::write(root.join(path), b"unreadable").unwrap();
    workspace.update_in(cx, |ws, w, cx| {
        ws.refresh_from_disk(w, cx);
        ws.open_research(path.into(), true, w, cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("epub-reader").is_some());
    assert!(cx.debug_bounds("epub-text").is_none());
    assert!(cx.debug_bounds("open-file").is_some());
    assert!(cx.debug_bounds("edit-file-notes").is_some());
}
