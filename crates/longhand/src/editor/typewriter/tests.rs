//! Typewriter scrolling: the cursor's row stays at the middle through
//! typing, keys, modal motions and clicks; the wheel scrolls away freely.

use std::time::Duration;

use gpui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext, point, px, size,
};

use super::super::{SceneEditor, ProseKind};
use crate::config::{Config, EditorConfig, KeymapConfig, Preset};

/// Forty short paragraphs: far more than the window shows.
fn long_text() -> String {
    (1..=40).map(|n| format!("Paragraph {n} of the scene.")).collect::<Vec<_>>().join("\n\n")
}

fn editor(
    cx: &mut TestAppContext,
    preset: Preset,
    typewriter: bool,
) -> (Entity<SceneEditor>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let config = Config {
            keymap: KeymapConfig { preset, ..Default::default() },
            editor: EditorConfig { typewriter, ..Default::default() },
            ..Default::default()
        };
        crate::app::init_with(config, None, cx);
    });
    let text = long_text();
    let (editor, cx) = cx.add_window_view(|window, cx| SceneEditor::new(&text, ProseKind::PlainText, window, cx));
    cx.simulate_resize(size(px(900.), px(600.)));
    editor.update_in(cx, |editor, window, cx| {
        editor.focus(window, cx);
        editor.state.update(cx, |s, cx| s.set_selected_range(0..0, cx));
    });
    draw(cx);
    (editor, cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    draw(cx);
}

/// Where the cursor's row is from the top of the viewport, as a fraction
/// of its height, and the line height.
fn caret_at(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> (f32, Pixels) {
    editor.read_with(cx, |e, cx| {
        let geometry = e.state.read(cx).prepaint_caret_geometry().expect("laid out");
        let viewport = geometry.input_bounds();
        let top = geometry.cursor_bounds().top() - viewport.top();
        (top / viewport.size.height, geometry.line_height())
    })
}

fn scroll_y(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) -> f64 {
    editor.read_with(cx, |e, cx| e.state.read(cx).scroll_y_f64())
}

/// The cursor's row is at the middle: its top within a row of it.
#[track_caller]
fn assert_centered(editor: &Entity<SceneEditor>, cx: &mut VisualTestContext) {
    let (at, line_height) = caret_at(editor, cx);
    let height = editor.read_with(cx, |e, cx| e.state.read(cx).prepaint_caret_geometry().unwrap().input_bounds().size.height);
    let row = line_height / height;
    assert!((0.5 - row..=0.5 + row / 2.).contains(&at), "the cursor's row is at {at:.3} of the height, not the middle");
}

fn offset_of(editor: &Entity<SceneEditor>, needle: &str, cx: &mut VisualTestContext) -> usize {
    editor.read_with(cx, |e, cx| e.text(cx).find(needle).unwrap())
}

#[gpui::test]
fn arrows_and_typing_keep_the_row_in_the_middle(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Standard, true);
    assert_eq!(scroll_y(&editor, cx), 0., "the first lines can't come to the middle");
    for _ in 0..20 {
        keys(cx, "down");
    }
    assert!(scroll_y(&editor, cx) < 0., "scrolled");
    assert_centered(&editor, cx);
    cx.simulate_input("Typed here. ");
    draw(cx);
    assert_centered(&editor, cx);
    keys(cx, "enter enter");
    assert_centered(&editor, cx);
    // Up again.
    for _ in 0..6 {
        keys(cx, "up");
    }
    assert_centered(&editor, cx);
}

#[gpui::test]
fn the_end_of_the_scene_reaches_the_middle(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Standard, true);
    keys(cx, "ctrl-end");
    assert_centered(&editor, cx);
    cx.simulate_input(" More.");
    draw(cx);
    assert_centered(&editor, cx);
}

#[gpui::test]
fn programmatic_moves_and_modal_motions_center_too(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Vim, true);
    keys(cx, "G");
    assert_centered(&editor, cx);
    keys(cx, "g g");
    assert_eq!(scroll_y(&editor, cx), 0.);
    for _ in 0..12 {
        keys(cx, "}");
    }
    assert_centered(&editor, cx);
    // A jump, as to a diagnostic or an annotation.
    let at = offset_of(&editor, "Paragraph 30", cx);
    editor.update_in(cx, |e, window, cx| e.set_cursor(at, window, cx));
    draw(cx);
    assert_centered(&editor, cx);
}

#[gpui::test]
fn the_wheel_scrolls_away_and_the_next_move_comes_back(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Standard, true);
    for _ in 0..20 {
        keys(cx, "down");
    }
    let centered = scroll_y(&editor, cx);
    let position = editor.read_with(cx, |e, cx| e.state.read(cx).prepaint_caret_geometry().unwrap().input_bounds().center());
    cx.simulate_event(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(-200.))),
        ..Default::default()
    });
    draw(cx);
    assert!(scroll_y(&editor, cx) < centered - 100., "the wheel scrolled: {} vs {centered}", scroll_y(&editor, cx));
    keys(cx, "right");
    assert_centered(&editor, cx);
}

#[gpui::test]
fn a_click_centers_its_row_when_the_button_is_released(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Standard, true);
    for _ in 0..20 {
        keys(cx, "down");
    }
    // A row near the bottom of the window.
    let target = offset_of(&editor, "Paragraph 15", cx);
    let bounds = editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(target..target + 1))).unwrap();
    let (before, _) = caret_at(&editor, cx);
    let at = point(bounds.left() + px(1.), bounds.center().y);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    assert_eq!(editor.read_with(cx, |e, cx| e.cursor(cx)), target);
    let (pressed, _) = caret_at(&editor, cx);
    assert!(pressed > before + 0.1, "not moved under the pointer while the button is down: {pressed}");
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);
    let (released, _) = caret_at(&editor, cx);
    assert!(
        released > before + 0.1,
        "waits briefly for a follow-up click before centering: {released}"
    );
    cx.background_executor.advance_clock(super::SINGLE_CLICK_RECENTER_DELAY);
    draw(cx);
    assert_centered(&editor, cx);
}

#[gpui::test]
fn off_the_cursor_only_scrolls_as_far_as_it_must(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Standard, false);
    for _ in 0..16 {
        keys(cx, "down");
    }
    assert_eq!(scroll_y(&editor, cx), 0., "still on the first screen");
    assert!(caret_at(&editor, cx).0 > 0.6);
    // Turned on: it centers at once.
    cx.update(|_, cx| cx.global_mut::<Config>().editor.typewriter = true);
    editor.update(cx, |_, cx| cx.notify());
    draw(cx);
    assert_centered(&editor, cx);
}

#[gpui::test]
fn double_click_near_viewport_edge_highlights_before_scrolling(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Standard, true);
    editor.update(cx, |e, cx| e.set_smooth_scroll(Some(Duration::from_millis(100)), cx));
    for _ in 0..20 {
        keys(cx, "down");
    }
    // Wait for any initial smooth scroll to settle.
    cx.background_executor.advance_clock(Duration::from_millis(150));
    draw(cx);

    // Pick a word near the very bottom of the visible viewport (within 3 rows
    // of the edge, where `cursor_surrounding_lines = None` would have jumped).
    let target = offset_of(&editor, "Paragraph 15", cx);
    let bounds = editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(target..target + 1))).unwrap();
    let viewport = editor.read_with(cx, |e, cx| e.state.read(cx).prepaint_caret_geometry().unwrap().input_bounds());
    assert!(viewport.bottom() - bounds.bottom() < bounds.size.height * 3.5, "target should sit near bottom edge");

    let at = point(bounds.left() + px(2.), bounds.center().y);
    let initial_scroll = scroll_y(&editor, cx);

    // First click places the caret without scrolling through the single-click window.
    cx.simulate_event(MouseDownEvent { position: at, button: MouseButton::Left, click_count: 1, ..Default::default() });
    draw(cx);
    cx.simulate_event(MouseUpEvent { position: at, button: MouseButton::Left, click_count: 1, ..Default::default() });
    cx.background_executor.advance_clock(Duration::from_millis(200));
    draw(cx);
    assert!(
        (scroll_y(&editor, cx) - initial_scroll).abs() < 1.,
        "must not scroll before the second click arrives: {} vs {initial_scroll}",
        scroll_y(&editor, cx)
    );

    // Second click highlights the word in place with zero jump.
    cx.simulate_event(MouseDownEvent { position: at, button: MouseButton::Left, click_count: 2, ..Default::default() });
    draw(cx);
    let expected = target..target + "Paragraph".len();
    assert_eq!(editor.read_with(cx, |e, cx| e.selection(cx)), expected, "word should be highlighted");
    assert!(
        (scroll_y(&editor, cx) - initial_scroll).abs() < 1.,
        "must not jump while highlighting on click 2 down: {} vs {initial_scroll}",
        scroll_y(&editor, cx)
    );
    cx.simulate_event(MouseUpEvent { position: at, button: MouseButton::Left, click_count: 2, ..Default::default() });
    draw(cx);
    assert_eq!(editor.read_with(cx, |e, cx| e.selection(cx)), expected);
    assert!(
        (scroll_y(&editor, cx) - initial_scroll).abs() < 1.,
        "highlight stays in place before recenter scroll begins"
    );

    // Only after the double-click delay does the page glide to center the word.
    cx.background_executor.advance_clock(super::DOUBLE_CLICK_RECENTER_DELAY);
    draw(cx);
    assert!(
        (scroll_y(&editor, cx) - initial_scroll).abs() < 1.,
        "smooth scroll starts from original offset on frame 0"
    );
    cx.background_executor.advance_clock(Duration::from_millis(120));
    draw(cx);
    assert_eq!(editor.read_with(cx, |e, cx| e.selection(cx)), expected, "selection kept after centering");
    assert_centered(&editor, cx);
}

#[gpui::test]
fn triple_click_highlights_paragraph_then_smooth_scrolls_without_frame_zero_jump(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Standard, true);
    editor.update(cx, |e, cx| e.set_smooth_scroll(Some(Duration::from_millis(120)), cx));
    for _ in 0..20 {
        keys(cx, "down");
    }
    cx.background_executor.advance_clock(Duration::from_millis(160));
    draw(cx);

    let target = offset_of(&editor, "Paragraph 15", cx);
    let bounds = editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(target..target + 1))).unwrap();
    let at = point(bounds.left() + px(2.), bounds.center().y);
    let initial_scroll = scroll_y(&editor, cx);

    for click_count in [1, 2] {
        cx.simulate_event(MouseDownEvent { position: at, button: MouseButton::Left, click_count, ..Default::default() });
        cx.simulate_event(MouseUpEvent { position: at, button: MouseButton::Left, click_count, ..Default::default() });
        draw(cx);
    }
    // Fast third click (down + up before the next frame): paragraph highlights
    // in place on frame 0, then glides smoothly to the middle without teleporting.
    cx.simulate_event(MouseDownEvent { position: at, button: MouseButton::Left, click_count: 3, ..Default::default() });
    cx.simulate_event(MouseUpEvent { position: at, button: MouseButton::Left, click_count: 3, ..Default::default() });
    draw(cx);

    let line = "Paragraph 15 of the scene.";
    assert_eq!(editor.read_with(cx, |e, cx| e.selection(cx)), target..target + line.len());
    assert!(
        (scroll_y(&editor, cx) - initial_scroll).abs() < 1.,
        "frame 0 must not teleport before smooth scroll starts: {} vs {initial_scroll}",
        scroll_y(&editor, cx)
    );

    cx.background_executor.advance_clock(Duration::from_millis(32));
    draw(cx);
    let mid = scroll_y(&editor, cx);
    assert!(mid < initial_scroll - 1., "smooth scroll should be gliding: {mid} vs {initial_scroll}");

    cx.background_executor.advance_clock(Duration::from_millis(120));
    draw(cx);
    assert!(scroll_y(&editor, cx) < mid, "smooth scroll should finish past midpoint: {} vs {mid}", scroll_y(&editor, cx));
    assert_centered(&editor, cx);
}

#[gpui::test]
fn wheel_during_click_delay_does_not_yank_back(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Standard, true);
    for _ in 0..20 {
        keys(cx, "down");
    }
    let target = offset_of(&editor, "Paragraph 15", cx);
    let bounds = editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(target..target + 1))).unwrap();
    let at = point(bounds.left() + px(1.), bounds.center().y);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);

    let center = editor.read_with(cx, |e, cx| e.state.read(cx).prepaint_caret_geometry().unwrap().input_bounds().center());
    cx.simulate_event(ScrollEvent {
        position: center,
        delta: ScrollDelta::Pixels(point(px(0.), px(-240.))),
        ..Default::default()
    });
    draw(cx);
    let wheeled = scroll_y(&editor, cx);

    cx.background_executor.advance_clock(super::SINGLE_CLICK_RECENTER_DELAY);
    draw(cx);
    assert!((scroll_y(&editor, cx) - wheeled).abs() < 1., "pending click timer must not yank back after wheel scroll");
}

#[gpui::test]
fn typing_during_click_delay_recenters_immediately(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Standard, true);
    for _ in 0..20 {
        keys(cx, "down");
    }
    let target = offset_of(&editor, "Paragraph 15", cx);
    let bounds = editor.read_with(cx, |e, cx| e.state.read(cx).range_to_bounds(&(target..target + 1))).unwrap();
    let at = point(bounds.left() + px(1.), bounds.center().y);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);

    keys(cx, "right");
    assert_centered(&editor, cx);
}

#[gpui::test]
fn paging_leaves_the_caret_until_typing_resumes(cx: &mut TestAppContext) {
    use crate::navigation::Scroll;
    let (editor, cx) = editor(cx, Preset::Standard, true);
    let at = offset_of(&editor, "Paragraph 16", cx);
    editor.update_in(cx, |editor, window, cx| editor.set_cursor(at, window, cx));
    draw(cx);
    editor.update(cx, |editor, cx| editor.scroll_screen(Scroll::Bottom, cx));
    draw(cx);
    let bottom = scroll_y(&editor, cx);
    assert_eq!(editor.read_with(cx, |editor, cx| editor.cursor(cx)), at);
    cx.simulate_input("X");
    draw(cx);
    assert!(scroll_y(&editor, cx) > bottom);
    assert_centered(&editor, cx);
}

#[gpui::test]
fn modal_rows_follow_the_cursor(cx: &mut TestAppContext) {
    let (editor, cx) = editor(cx, Preset::Helix, false);
    editor.update(cx, |e, cx| e.set_smooth_scroll(Some(Duration::from_millis(100)), cx));
    for key in ["j", "k"] {
        for _ in 0..36 {
            keys(cx, key);
            cx.background_executor.advance_clock(Duration::from_millis(30));
            draw(cx);
            let at = caret_at(&editor, cx).0;
            assert!((0.0..0.97).contains(&at), "{key}: {at}");
        }
    }
}
