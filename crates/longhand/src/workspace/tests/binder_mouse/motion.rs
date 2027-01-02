//! Binder disclosure and insertion motion on the GPUI test clock.

use super::*;

#[gpui::test]
fn binder_insertion_moves_rows_beside_a_fixed_line(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    let frame = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    };
    cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    frame(cx);
    let preceding = in_row("scene:a1", 0., cx);
    let following = in_row("scene:a2", 0., cx);
    let to = drag("scene:b1", "scene:a2", 0.1, cx);
    let line = cx.debug_bounds("binder-drop-line").unwrap();
    assert_eq!(in_row("scene:a2", 0., cx), following);
    cx.executor().advance_clock(std::time::Duration::from_millis(30));
    frame(cx);
    assert!(in_row("scene:a1", 0., cx).y < preceding.y);
    assert!(in_row("scene:a2", 0., cx).y > following.y);
    assert_eq!(cx.debug_bounds("binder-drop-line"), Some(line));
    cx.simulate_keystrokes("escape");
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    frame(cx);
    assert_eq!(marks(cx), (false, false));
    assert_eq!(in_row("scene:a1", 0., cx), preceding);
    assert_eq!(in_row("scene:a2", 0., cx), following);
    assert_eq!(manuscript(&ws, cx), AS_MADE);
}

#[gpui::test]
fn binder_branch_reverses_and_keyboard_navigation_finishes_it(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    let draw = |cx: &mut VisualTestContext, ms| {
        cx.executor().advance_clock(std::time::Duration::from_millis(ms));
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    };
    let beta = |cx: &mut VisualTestContext| in_row("section:beta", 0., cx).y;
    cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    draw(cx, 0);
    let open = beta(cx);
    let parent = in_row("section:alpha", 0.5, cx);
    let chevron = point(parent.x - px(36.), parent.y);
    cx.simulate_click(chevron, Modifiers::none());
    cx.run_until_parked();
    draw(cx, 0);
    assert_eq!(beta(cx), open);
    draw(cx, 30);
    let halfway = beta(cx);
    assert!(halfway < open, "{halfway:?} vs {open:?}");
    assert_eq!(in_row("section:alpha", 0.5, cx), parent);
    cx.simulate_click(chevron, Modifiers::none());
    cx.run_until_parked();
    draw(cx, 0);
    assert_eq!(beta(cx), halfway);
    draw(cx, 140);
    assert_eq!(beta(cx), open);
    cx.simulate_keystrokes("left");
    draw(cx, 30);
    cx.update(|window, cx| {
        cx.set_reduce_motion(true);
        window.refresh();
    });
    draw(cx, 0);
    assert!(beta(cx) < halfway);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    cx.simulate_keystrokes("right down");
    draw(cx, 0);
    assert_eq!(beta(cx), open);
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.binder.read(cx).selected_item().unwrap().id.as_ref(), "scene:a1");
    });
}

#[gpui::test]
fn a_large_nested_branch_reveals_the_sibling_from_outside_the_viewport(cx: &mut TestAppContext) {
    use gpui_kit::component::tree::TreeItem;

    let (_dir, _root, ws, cx) = setup(cx);
    let mut branch = TreeItem::new("folder", "Folder")
        .children((0..3000).map(|i| TreeItem::new(format!("child-{i}"), "Child")))
        .expanded(true);
    for depth in 0..12 {
        branch = TreeItem::new(format!("level-{depth}"), "Level").child(branch).expanded(true);
    }
    let tree = ws.read_with(cx, |ws, _| ws.binder.clone());
    cx.update(|window, cx| {
        tree.update(cx, |tree, cx| {
            tree.set_items(vec![branch, TreeItem::new("sibling", "Sibling")], cx);
            tree.set_selected_index(Some(12), cx);
            tree.focus(window, cx);
        });
        cx.set_reduce_motion(false);
        window.refresh();
    });
    cx.run_until_parked();
    let folder = in_row("folder", 0., cx);
    assert!(cx.debug_bounds("binder-row-sibling").is_none());
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
    assert_eq!(tree.read_with(cx, |tree, _| tree.index_of(&"sibling".into())), Some(13));
    cx.executor().advance_clock(std::time::Duration::from_millis(40));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    assert_eq!(in_row("folder", 0., cx), folder);
    let middle = in_row("sibling", 0., cx).y;
    assert!(middle > folder.y);
    cx.executor().advance_clock(std::time::Duration::from_millis(120));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    assert!(in_row("sibling", 0., cx).y < middle);
}
