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
fn zooming_changes_the_size_drawn_and_nothing_written(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    let config = cx.update(|_, cx| cx.global::<Config>().clone());
    let drawn = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| (f32::from(prose_size(cx).0), f32::from(prose_column_width(false, cx))))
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

#[gpui::test]
fn focus_mode_has_a_wider_page(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    cx.simulate_resize(size(px(2000.), px(1000.)));
    let sheet = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        f32::from(cx.debug_bounds("sheet").unwrap().size.width)
    };
    let usual = sheet(cx);
    keys(cx, "ctrl-alt-z");
    assert!(sheet(cx) > usual * 1.3, "wider: {usual} to {}", sheet(cx));

    // Never narrower than the writer's own line length.
    cx.update(|_, cx| cx.global_mut::<Config>().prose.measure = 140.);
    let (in_focus, outside) = cx.update(|_, cx| (prose_column_width(true, cx), prose_column_width(false, cx)));
    assert_eq!(in_focus, outside);
}
