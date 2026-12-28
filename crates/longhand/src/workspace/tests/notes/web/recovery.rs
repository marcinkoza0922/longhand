//! Publication failures and reopening a saved web page.

use super::*;
use longhand_core::items::Section;
use longhand_core::note::web::Source;

#[gpui::test]
fn web_page_reopens_after_failed_navigation(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("Draft.md", "")], cx);
    open_item(&ws, note("Draft.md"), cx);
    let file = root.join("notes/Port.md");
    ws.update_in(cx, |ws, window, cx| {
        let source = Source {
            url: "https://example.test".into(),
            author: None,
            publication: None,
            accessed: None,
        };
        let saved = ws.create_bookmark(Section::Notes, None, "Port", &source, cx).unwrap();
        let bytes = fs::read(&file).unwrap();
        fs::remove_file(&file).unwrap();
        ws.open_created_bookmark(saved, window, cx);
        fs::write(&file, bytes).unwrap();
    });
    assert_eq!(open_id(&ws, cx), "note:Draft.md");
    assert!(notice(&ws, cx).contains("Saved notes/Port.md"));
    open_item(&ws, note("Port.md"), cx);
    cx.simulate_input("Observations");
    autosave(cx);
    assert!(read(&root, "notes/Port.md").ends_with("Observations"));
    assert_eq!(fs::read_dir(root.join("notes")).unwrap().count(), 2);
}

#[gpui::test]
fn web_page_keeps_draft_when_save_fails(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(&[("Draft.md", "")], cx);
    open_item(&ws, note("Draft.md"), cx);
    cx.simulate_input("Unsaved");
    fs::write(root.join("notes/Draft.md"), "Changed").unwrap();
    run(crate::workspace::notes::AddWebPage, cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    cx.simulate_input("https://example.test");
    cx.simulate_keystrokes("tab");
    answer("Port", cx);
    assert!(asking(cx));
    assert_eq!(text(&ws, cx), "Unsaved");
    assert_eq!(read(&root, "notes/Draft.md"), "Changed");
    assert!(!root.join("notes/Port.md").exists());
}
