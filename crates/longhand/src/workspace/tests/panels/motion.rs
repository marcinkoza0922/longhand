//! Panel transitions on the GPUI test clock.

use super::*;
use super::super::manuscript;

fn enable(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    draw(cx);
}

fn tick(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(std::time::Duration::from_millis(ms));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    draw(cx);
}

// docs/spec/workspace.md#ui-021. Check the buttons themselves. A sliding
// background can hide a jump straight to the destination on the first frame.
#[gpui::test]
fn toolbar_buttons_follow_both_sidebars(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    cx.simulate_resize(gpui::size(px(1800.), px(900.)));
    keys(cx, "ctrl-alt-b");
    tick(cx, 160);
    enable(cx);
    let positions = |cx: &mut VisualTestContext| {
        ["pane-header-single", "fmt-bold", "editorial-comment"].map(|id| bounds(cx, id).center().x)
    };
    for (shortcut, direction) in [("ctrl-alt-b", 1.), ("ctrl-alt-i", -1.)] {
        let start = positions(cx);
        keys(cx, shortcut);
        assert_eq!(positions(cx), start);
        tick(cx, 40);
        let middle = positions(cx);
        keys(cx, shortcut);
        assert_eq!(positions(cx), middle);
        tick(cx, 160);
        assert_eq!(positions(cx), start);
        keys(cx, shortcut);
        tick(cx, 160);
        let end = positions(cx);
        for i in 1..=2 {
            let travel = (middle[i] - start[i]) * direction;
            assert!(travel > px(0.) && travel < (end[i] - start[i]) * direction);
            assert!((travel - (middle[0] - start[0]) * direction).abs() <= px(1.));
        }
    }
}

#[gpui::test]
fn opening_inspector_reveals_wrapped_tools_during_the_slide(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    cx.simulate_resize(gpui::size(px(1180.), px(900.)));
    enable(cx);
    let positions = |cx: &mut VisualTestContext| {
        (bounds(cx, "fmt-bold").left(), bounds(cx, "editorial-comment").top())
    };
    let start = positions(cx);
    keys(cx, "ctrl-alt-i");
    assert_eq!(positions(cx), start);
    tick(cx, 40);
    let middle = positions(cx);
    tick(cx, 120);
    let end = positions(cx);
    assert!(start.0 > middle.0 && middle.0 > end.0, "{start:?} to {middle:?} to {end:?}");
    assert!(start.1 < middle.1 && middle.1 < end.1, "{start:?} to {middle:?} to {end:?}");
}

#[gpui::test]
fn inspector_reverses_from_the_rail_and_focus_finishes_the_reveal(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_resize(gpui::size(px(1600.), px(900.)));
    keys(cx, "ctrl-alt-i");
    tick(cx, 160);
    let settled = bounds(cx, "inspector-hide").left();
    enable(cx);
    click(cx, "inspector-hide");
    assert!(!shown(&workspace, cx).1);
    assert!(!is_drawn(cx, "inspector-hide"));
    tick(cx, 30);
    let outer = bounds(cx, "inspector-rail").right();
    click(cx, "inspector-rail");
    let reversed = bounds(cx, "inspector-hide").left();
    assert!(reversed > settled && reversed < outer, "{settled:?} to {reversed:?} at {outer:?}");
    tick(cx, 10);
    assert!(bounds(cx, "inspector-hide").left() < reversed);
    keys(cx, "ctrl-3");
    assert_eq!(bounds(cx, "inspector-hide").left(), settled);
}

#[gpui::test]
fn bottom_panel_moves_vertically_and_focus_reveals_search(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    keys(cx, "ctrl-alt-j");
    tick(cx, 160);
    let settled = bounds(cx, "bottom-tab-search").top();
    keys(cx, "ctrl-alt-j");
    tick(cx, 160);
    enable(cx);
    click(cx, "bottom-panel-toggle");
    let start = bounds(cx, "bottom-tab-search").top();
    tick(cx, 30);
    let middle = bounds(cx, "bottom-tab-search").top();
    assert!(settled < middle && middle < start, "{start:?} to {middle:?} to {settled:?}");
    keys(cx, "ctrl-alt-j");
    assert!(!shown(&workspace, cx).2);
    assert!(!is_drawn(cx, "bottom-tab-search"));
    keys(cx, "ctrl-alt-j");
    assert_eq!(bounds(cx, "bottom-tab-search").top(), middle);
    keys(cx, "ctrl-4");
    assert_eq!(bounds(cx, "bottom-tab-search").top(), settled);
    keys(cx, "ctrl-alt-j");
    tick(cx, 160);
    assert!(!is_drawn(cx, "bottom-tab-search"));
}

#[gpui::test]
fn binder_slide_reverses_and_reduced_motion_finishes_it(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    enable(cx);
    let header = bounds(cx, "pane-header-single").left();
    let start = bounds(cx, "binder-hide").right();
    keys(cx, "ctrl-alt-b");
    assert!(!shown(&workspace, cx).0);
    assert!(!is_drawn(cx, "binder-hide"));
    assert_eq!(binder_edge(cx), px(28.));
    assert_eq!(bounds(cx, "pane-header-single").left(), header);
    tick(cx, 30);
    assert!(bounds(cx, "pane-header-single").left() < header);
    let exit = cx.update(|window, _| window.painted_quads().into_iter()
        .any(|quad| quad.bounds.right() > px(80.).scale(window.scale_factor())
            && quad.bounds.right() < px(230.).scale(window.scale_factor())
            && quad.bounds.size.height > px(400.).scale(window.scale_factor())));
    assert!(exit, "the departing binder still paints at an intermediate position");
    keys(cx, "ctrl-alt-b");
    let reversed = bounds(cx, "binder-hide").right();
    assert!(reversed > px(28.) && reversed < start);
    tick(cx, 30);
    assert!(bounds(cx, "binder-hide").right() > reversed);
    cx.update(|window, cx| {
        cx.set_reduce_motion(true);
        window.refresh();
    });
    assert_eq!(bounds(cx, "binder-hide").right(), start);
    cx.simulate_input("Still here.");
    assert!(editor_text(&workspace, cx).ends_with("Still here."));
}

#[gpui::test]
fn binder_toggle_keeps_the_passage_in_view_when_the_caret_is_offscreen(cx: &mut TestAppContext) {
    super::super::init(cx);
    let prose = "The ship arrived on the evening tide. ".repeat(400);
    let novel = manuscript::start(cx, &[("untitled-scene", &prose)]);
    let cx = novel.cx;
    cx.simulate_resize(gpui::size(px(800.), px(680.)));
    keys(cx, "ctrl-alt-i");
    let editor = novel.workspace.read_with(cx, |ws, _| ws.document_editor().unwrap().clone());
    editor.update(cx, |editor, cx| editor.set_scroll_y(-1900., cx));
    draw(cx);
    let passage = editor.read_with(cx, |editor, cx| {
        assert_eq!(editor.cursor(cx), 0);
        let state = editor.state().read(cx);
        state.index_for_mouse_position(state.input_bounds().center()).0
    });
    assert!(passage > 0);
    let line = |cx: &mut VisualTestContext| editor.read_with(cx, |editor, cx| {
        editor.state().read(cx).range_to_bounds(&(passage..passage)).unwrap().top()
    });
    let before = line(cx);
    keys(cx, "ctrl-alt-b");
    let after = line(cx);
    assert!((after - before).abs() < px(2.), "closing at {passage}: {before:?} to {after:?}");
    let before = editor.read_with(cx, |editor, cx| {
        let state = editor.state().read(cx);
        let offset = state.index_for_mouse_position(state.input_bounds().center()).0;
        (offset, state.range_to_bounds(&(offset..offset)).unwrap().top())
    });
    keys(cx, "ctrl-alt-b");
    let after = editor.read_with(cx, |editor, cx| {
        editor.state().read(cx).range_to_bounds(&(before.0..before.0)).unwrap().top()
    });
    assert!((after - before.1).abs() < px(2.), "opening: {before:?} to {after:?}");
}

// docs/spec/workspace.md#ui-018. Closing transfers focus right away,
// but that automatic transfer must not finish the closing animation.
#[gpui::test]
fn responsive_closing_the_focused_sidebar_returns_focus_during_motion(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.simulate_resize(gpui::size(px(1600.), px(900.)));
    enable(cx);
    for (focus, close) in [("ctrl-1", "ctrl-alt-b"), ("ctrl-3", "ctrl-alt-i")] {
        keys(cx, focus);
        tick(cx, 160);
        let width = |cx: &mut VisualTestContext| bounds(cx, "pane-header-single").size.width;
        let before = width(cx);
        keys(cx, close);
        assert!(cx.update(|window, cx| workspace.read(cx).document_editor().unwrap().read(cx).is_focused(window, cx)));
        assert_eq!(width(cx), before);
        tick(cx, 40);
        let middle = width(cx);
        tick(cx, 160);
        assert!(before < middle && middle < width(cx));
    }
}
