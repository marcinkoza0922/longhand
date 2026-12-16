//! The heading shares scene metadata with the inspector and scrolls with the prose.

use gpui::{Modifiers, TestAppContext, VisualTestContext, px};

use super::{AUTOSAVE_DELAY, editor_text, setup};

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn the_title_edits_metadata_and_enter_goes_to_the_prose(cx: &mut TestAppContext) {
    let (_dir, root, ws, cx) = setup(cx);
    draw(cx);
    let title = cx.debug_bounds("scene-title").expect("a title on an empty scene");
    let first =
        ws.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).state().read(cx).range_to_bounds(&(0..0)).unwrap());
    assert!(title.bottom() < first.top() && title.size.width > px(100.), "{title:?} {first:?}");
    cx.simulate_click(title.center(), Modifiers::none());
    cx.simulate_input("The harbour");
    draw(cx);
    assert_eq!(editor_text(&ws, cx), "");
    ws.read_with(cx, |ws, cx| {
        assert_eq!(ws.inspector.read(cx).scene_meta().unwrap().title, "The harbour");
    });
    cx.simulate_keystrokes("enter");
    cx.simulate_input("A gull called.");
    draw(cx);
    assert_eq!(editor_text(&ws, cx), "A gull called.");
    cx.executor().advance_clock(AUTOSAVE_DELAY * 2);
    draw(cx);
    let saved = longhand_core::Project::open(root).unwrap();
    let scene = saved.scene(&longhand_core::Slug::new("untitled-scene").unwrap()).unwrap();
    assert_eq!(scene.meta().title, "The harbour");
    assert_eq!(scene.prose(), "A gull called.");
}

#[gpui::test]
fn the_heading_moves_with_the_first_line_and_focus_mode_takes_it_away(cx: &mut TestAppContext) {
    let (_dir, _root, ws, cx) = setup(cx);
    cx.simulate_input(&"A paragraph.\n\n".repeat(80));
    ws.update_in(cx, |ws, window, cx| {
        ws.scene_editor().unwrap().update(cx, |editor, cx| editor.set_cursor(0, window, cx));
    });
    draw(cx);
    let state = ws.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).state().clone());
    state.update(cx, |state, cx| state.set_scroll_y_f64(0., cx));
    draw(cx);
    let top = cx.debug_bounds("scene-title").unwrap().top();
    state.update(cx, |state, cx| state.set_scroll_y_f64(-20., cx));
    draw(cx);
    assert_eq!(cx.debug_bounds("scene-title").unwrap().top(), top - px(20.));
    cx.simulate_keystrokes("ctrl-alt-z");
    draw(cx);
    assert!(cx.debug_bounds("scene-title").is_none());
}
