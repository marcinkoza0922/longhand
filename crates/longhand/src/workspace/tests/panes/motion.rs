//! Pane disclosure on the GPUI test clock.

use super::*;

fn tick(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(std::time::Duration::from_millis(ms));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn uneven_headers_follow_the_moving_split(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.workspace.update(novel.cx, |ws, cx| {
        ws.panels.pane_split = Some(0.7);
        cx.notify();
    });
    novel.beside(scene("harbour"));
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    tick(novel.cx, 0);
    let left = novel.cx.debug_bounds("pane-header-left").unwrap();
    let right = novel.cx.debug_bounds("pane-header-right").unwrap();
    novel.keys("ctrl-alt-b");
    tick(novel.cx, 0);
    let first = novel.cx.debug_bounds("pane-header-left").unwrap();
    assert!((first.right() - left.right()).abs() <= px(2.), "{first:?} vs {left:?}");
    tick(novel.cx, 30);
    let moving = novel.cx.debug_bounds("pane-header-left").unwrap();
    let other = novel.cx.debug_bounds("pane-header-right").unwrap();
    assert!(moving.left() < first.left());
    let width = other.right() - moving.left();
    let expected = novel.workspace.read_with(novel.cx, |ws, _| ws.left_width(width));
    assert!((moving.size.width - expected).abs() <= px(2.));
    assert!((other.left() - moving.right()).abs() <= px(2.));
    assert!((other.right() - right.right()).abs() <= px(2.));
}

#[gpui::test]
fn pane_motion_reverses_and_keeps_keyboard_input_live(cx: &mut TestAppContext) {
    let mut novel = setup(cx);
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    tick(novel.cx, 0);
    let outer = novel.cx.debug_bounds("pane-single").unwrap().right();
    novel.beside(scene("harbour"));
    tick(novel.cx, 0);
    let start = novel.cx.debug_bounds("pane-right").unwrap();
    assert!((start.left() - outer).abs() <= px(1.));
    novel.type_text("Here.");
    tick(novel.cx, 30);
    let middle = novel.cx.debug_bounds("pane-right").unwrap();
    assert!(middle.left() < start.left() && middle.right() > outer);
    assert_eq!(middle.size, start.size);
    novel.keys("ctrl-w");
    assert!(novel.cx.debug_bounds("pane-right").is_none());
    assert!(novel.cx.debug_bounds("pane-single").is_some());
    novel.beside(scene("harbour"));
    tick(novel.cx, 0);
    assert_eq!(novel.cx.debug_bounds("pane-right").unwrap().left(), middle.left());
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(true);
        window.refresh();
    });
    tick(novel.cx, 0);
    assert_eq!(novel.cx.debug_bounds("pane-right").unwrap().right(), outer);
    novel.keys("f6");
    assert_eq!(novel.text_beside(), "Here.");
}

#[gpui::test]
fn pane_motion_closing_left_keeps_the_right_passage(cx: &mut TestAppContext) {
    init(cx);
    let prose = "The ship arrived on the evening tide. ".repeat(400);
    let mut novel = super::super::manuscript::start(cx, &[("harbour", &prose)]);
    novel.workspace.update_in(novel.cx, |ws, window, cx| ws.open_to_side(scene("harbour"), window, cx));
    novel.cx.run_until_parked();
    let editor = novel.workspace.read_with(novel.cx, |ws, _| ws.document_editor().unwrap().clone());
    editor.update(novel.cx, |editor, cx| {
        editor.state().update(cx, |state, cx| state.set_selected_range(0..0, cx));
        editor.set_scroll_y(-1900., cx);
    });
    novel.cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    tick(novel.cx, 0);
    let (passage, before) = editor.read_with(novel.cx, |editor, cx| {
        let state = editor.state().read(cx);
        let offset = state.index_for_mouse_position(state.input_bounds().center()).0;
        (offset, state.range_to_bounds(&(offset..offset)).unwrap().top())
    });
    assert!(passage > 0);
    novel.keys("f6");
    novel.keys("ctrl-w");
    tick(novel.cx, 30);
    novel.workspace.read_with(novel.cx, |ws, _| {
        assert_eq!(ws.pane.target(), Some(&scene("harbour")));
        assert!(ws.beside.is_none());
    });
    assert!(novel.cx.debug_bounds("pane-left").is_none());
    let exit = novel.cx.update(|window, _| {
        let scale = window.scale_factor();
        window.painted_quads().into_iter().any(|quad| {
            quad.content_mask.bounds.left() > px(200.).scale(scale)
                && quad.content_mask.bounds.right() < px(600.).scale(scale)
                && quad.content_mask.bounds.size.height > px(400.).scale(scale)
        })
    });
    assert!(exit, "the closed left pane is still drawn inside its moving clip");
    let after = editor.read_with(novel.cx, |editor, cx| {
        editor.state().read(cx).range_to_bounds(&(passage..passage)).unwrap().top()
    });
    assert!((after - before).abs() < px(2.), "{before:?} to {after:?}");
    tick(novel.cx, 160);
    assert!(novel.cx.debug_bounds("pane-single").is_some());
}
