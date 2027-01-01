//! Zoom: the prose's size on screen, apart from its size in the config; and
//! the width of the text in focus mode.

use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px, size};

use super::{open, setup};
use crate::config::Config;
use crate::editor::{prose_column_width, prose_size};
use crate::ui_state::UiStateStore;
use crate::zoom::Zoom;

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

fn percent(cx: &mut VisualTestContext) -> u16 {
    cx.update(|_, cx| Zoom::get(cx).percent())
}

#[gpui::test]
fn a_long_scene_opens_and_zooms_with_its_heading_in_view(cx: &mut TestAppContext) {
    super::init(cx);
    let prose = "The ship arrived on the evening tide. ".repeat(400);
    let novel = super::manuscript::start(cx, &[("untitled-scene", &prose)]);
    let cx = novel.cx;
    for key in [None, Some("ctrl-="), Some("ctrl-0")] {
        if let Some(key) = key {
            keys(cx, key);
        }
        let sheet = cx.debug_bounds("sheet").unwrap();
        let title = cx.debug_bounds("scene-title").unwrap();
        let caret = novel.workspace.read_with(cx, |ws, cx| {
            let editor = ws.document_editor().unwrap().read(cx);
            assert_eq!(editor.cursor(cx), 0);
            editor.state().read(cx).range_to_bounds(&(0..0)).unwrap()
        });
        assert!(sheet.top() <= title.top() && title.bottom() < caret.top() && caret.bottom() < sheet.bottom(),
            "{key:?} {title:?} {caret:?} {sheet:?}");
    }
}

#[gpui::test]
fn zooming_changes_the_size_drawn_and_nothing_written(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    let config = cx.update(|_, cx| cx.global::<Config>().clone());
    let drawn = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| (f32::from(prose_size(cx).0), f32::from(prose_column_width(false, window, cx))))
    };
    let (size, width) = drawn(cx);

    keys(cx, "ctrl-= ctrl-= ctrl-=");
    assert_eq!(percent(cx), 150);
    let (zoomed, wide) = drawn(cx);
    assert_eq!(zoomed, size * 1.5);
    assert!(wide > width * 1.35, "the page widens with its text: {width} to {wide}");
    cx.update(|_, cx| assert_eq!(*cx.global::<Config>(), config, "the size in Settings stays"));

    keys(cx, "ctrl--");
    assert_eq!(percent(cx), 125);
    keys(cx, "ctrl-0");
    assert_eq!(drawn(cx), (size, width));
}

#[gpui::test]
fn the_status_bar_shows_the_zoom_and_resets_it(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    cx.simulate_resize(size(px(1400.), px(800.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("zoom").is_none(), "nothing to say at 100%");
    keys(cx, "ctrl-=");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let button = cx.debug_bounds("zoom").expect("the zoom is shown");
    cx.simulate_click(button.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(percent(cx), 100);
}

#[gpui::test]
fn ctrl_and_the_wheel_zoom_over_the_prose(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let position = cx.debug_bounds("sheet").unwrap().center();
    let mut wheel = |delta, modifiers| {
        cx.simulate_mouse_move(position, None, Modifiers::none());
        cx.simulate_event(ScrollEvent { position, delta, modifiers, ..Default::default() });
        cx.run_until_parked();
        percent(cx)
    };
    let lines = |y: f32| ScrollDelta::Lines(point(0., y));
    let pixels = |y: f32| ScrollDelta::Pixels(point(px(0.), px(y)));
    assert_eq!(wheel(lines(3.), Modifiers::none()), 100, "the wheel alone scrolls");
    assert_eq!(wheel(lines(3.), Modifiers::control()), 110, "a notch is one level");
    assert_eq!(wheel(lines(-3.), Modifiers::control()), 100);
    assert_eq!(wheel(pixels(30.), Modifiers::control()), 100, "a touchpad adds up");
    assert_eq!(wheel(pixels(30.), Modifiers::control()), 110);
}

#[gpui::test]
fn the_zoom_is_kept_with_the_project(cx: &mut TestAppContext) {
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = longhand_core::Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    let (_workspace, vcx) = open(cx, &root, store.clone());
    keys(vcx, "ctrl-= ctrl-=");
    assert_eq!(store.load().zoom, Some(125));

    let (_workspace, vcx) = open(cx, &root, store.clone());
    assert_eq!(percent(vcx), 125);
    keys(vcx, "ctrl-0");
    assert_eq!(store.load().zoom, None);
    // Another project has its own.
    let (_workspace, vcx) = open(cx, &root, UiStateStore::none());
    assert_eq!(percent(vcx), 100);
}

fn sheet(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    f32::from(cx.debug_bounds("sheet").unwrap().size.width)
}

#[gpui::test]
fn resizing_the_window_and_focus_widen_the_page_with_limits(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    cx.simulate_resize(size(px(1400.), px(800.)));
    let regular = sheet(cx);
    cx.simulate_resize(size(px(2200.), px(1000.)));
    let wide = sheet(cx);
    assert!(wide > regular * 1.3, "{regular} to {wide}");
    cx.simulate_resize(size(px(3200.), px(1000.)));
    let capped = sheet(cx);
    assert!(capped >= wide, "{wide} to {capped}");
    cx.simulate_resize(size(px(4000.), px(1000.)));
    assert_eq!(sheet(cx), capped, "stops at the upper line-length limit");

    cx.simulate_resize(size(px(2200.), px(1000.)));
    assert_eq!(sheet(cx), wide);
    keys(cx, "ctrl-alt-z");
    let focus = sheet(cx);
    assert!(focus > wide && focus < 2200., "{wide} to {focus}");
    keys(cx, "ctrl-alt-z");
    assert_eq!(sheet(cx), wide);
    cx.simulate_resize(size(px(1400.), px(800.)));
    assert_eq!(sheet(cx), regular);
}

#[gpui::test]
fn windowed_focus_follows_the_window_and_zoom_with_limits(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    cx.update(|_, cx| cx.global_mut::<Config>().focus.fullscreen = false);
    keys(cx, "ctrl-alt-z");
    cx.simulate_resize(size(px(600.), px(800.)));
    assert_eq!(sheet(cx), 600., "a narrow pane is all sheet");
    cx.simulate_resize(size(px(1600.), px(800.)));
    let width = sheet(cx);
    keys(cx, "ctrl-=");
    assert!(sheet(cx) > width * 1.08, "zoom enlarges the page too");
    keys(cx, "ctrl-0");
    assert_eq!(sheet(cx), width);
    cx.simulate_resize(size(px(3000.), px(1000.)));
    let capped = sheet(cx);
    assert!(capped > width, "{width} to {capped}");
    cx.simulate_resize(size(px(4000.), px(1000.)));
    assert_eq!(sheet(cx), capped);
}

#[gpui::test]
fn explicit_line_lengths_still_control_window_resizes_and_focus(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    cx.update(|_, cx| {
        let config = cx.global_mut::<Config>();
        config.prose.measure = Some(70.);
        config.focus.measure = Some(100.);
    });
    cx.simulate_resize(size(px(1400.), px(800.)));
    let fixed = sheet(cx);
    cx.simulate_resize(size(px(2200.), px(1000.)));
    assert_eq!(sheet(cx), fixed);
    cx.update(|window, _| window.toggle_fullscreen());
    assert_eq!(sheet(cx), fixed);
    keys(cx, "ctrl-alt-z");
    let focus = sheet(cx);
    assert!(focus > fixed);
    cx.simulate_resize(size(px(2600.), px(1000.)));
    assert_eq!(sheet(cx), focus);
    cx.update(|_, cx| cx.global_mut::<Config>().prose.measure = Some(130.));
    let longer = sheet(cx);
    assert!(longer > focus, "the prose measure sets a lower bound");
    keys(cx, "ctrl-alt-z");
    assert_eq!(sheet(cx), longer);
}
