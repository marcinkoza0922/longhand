//! File cards hand off only on request, after checking the file again.
use super::*;

#[gpui::test]
fn open_file_uses_the_current_system_path(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = super::super::setup_with_root(cx);
    let path = "research/Tide tables.csv";
    let file = root.join(path);
    fs::write(&file, "time,height").unwrap();
    workspace.update_in(cx, |ws, window, cx| {
        ws.refresh_from_disk(window, cx);
        ws.open_research(path.into(), true, window, cx);
    });
    cx.run_until_parked();
    let button = cx.debug_bounds("open-file").unwrap();
    assert_eq!(cx.opened_path(), None);
    fs::rename(&file, root.join("moved.csv")).unwrap();
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(cx.opened_path(), None);
    assert!(workspace.read_with(cx, |ws, _| ws.notice.is_some()));

    fs::rename(root.join("moved.csv"), &file).unwrap();
    cx.simulate_click(button.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(cx.opened_path(), Some(file));
}
