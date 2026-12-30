//! Media previews leave room for content and wrap in a narrow pane.
use gpui::{TestAppContext, px, size};

#[gpui::test]
fn media_header_reflows(cx: &mut TestAppContext) {
    let (_dir, root, workspace, cx) = super::setup_with_root(cx);
    for path in [
        "research/interview.mp3",
        "research/2026-10-07_20-43-33.mp4",
        "research/map.webp",
    ] {
        let image = path.ends_with(".webp");
        if image {
            image::RgbImage::new(540, 604)
                .save(root.join(path))
                .unwrap();
        } else {
            std::fs::write(root.join(path), b"preview").unwrap();
        }
        workspace.update_in(cx, |ws, window, cx| {
            ws.refresh_from_disk(window, cx);
            ws.open_research(path.into(), false, window, cx);
        });
        for width in [1600., 700.] {
            cx.simulate_resize(size(px(width), px(800.)));
            cx.run_until_parked();
            let pane = cx.debug_bounds("research-view").unwrap();
            let notes = cx.debug_bounds("edit-file-notes").unwrap();
            let selector = if image {
                "research-image"
            } else {
                "recording-surface"
            };
            let content = cx.debug_bounds(selector).unwrap();
            assert!(pane.contains(&notes.bottom_right()));
            assert!(notes.bottom() <= content.top());
            assert_eq!(pane.left() + px(8.), content.left());
            if width > 1000. {
                assert!(content.top() - pane.top() < px(if image { 115. } else { 80. }));
            }
        }
    }
}
