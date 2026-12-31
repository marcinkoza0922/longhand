//! The panels around the editor: hidden by button, rail, key and drag; their
//! sizes kept between runs; and the desk beside the sheet.

use gpui::{Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px};
use longhand_core::Project;

use super::{editor_text, open, select, setup};
use crate::ui_state::UiStateStore;
use crate::workspace::Workspace;

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

fn keys(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    draw(cx);
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Bounds<Pixels> {
    draw(cx);
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} isn't drawn"))
}

fn is_drawn(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    draw(cx);
    cx.debug_bounds(selector).is_some()
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = bounds(cx, selector).center();
    cx.simulate_click(at, Modifiers::none());
    draw(cx);
}

/// Press at `from` and move to each of `to`, without releasing.
fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: &[Point<Pixels>]) {
    draw(cx);
    cx.simulate_mouse_move(from, None, Modifiers::none());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    for at in to {
        cx.simulate_mouse_move(*at, MouseButton::Left, Modifiers::none());
        draw(cx);
    }
}

fn release(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    draw(cx);
}

/// The edge between the binder and the editor, and the editor and the
/// inspector.
fn binder_edge(cx: &mut VisualTestContext) -> Pixels {
    bounds(cx, "desk-left").left()
}

fn inspector_edge(cx: &mut VisualTestContext) -> Pixels {
    bounds(cx, "desk-right").right()
}

fn shown(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> (bool, bool, bool) {
    workspace.read_with(cx, |ws, _| (ws.show_binder, ws.show_inspector, ws.show_bottom_panel))
}

fn x(x: Pixels) -> Point<Pixels> {
    point(x, px(400.))
}

#[gpui::test]
fn binder_slide_reverses_and_reduced_motion_finishes_it(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.refresh();
    });
    let start = bounds(cx, "binder-hide").right();
    keys(cx, "ctrl-alt-b");
    assert!(!shown(&workspace, cx).0);
    assert!(!is_drawn(cx, "binder-hide"));
    assert_eq!(binder_edge(cx), px(28.));
    let tick = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(std::time::Duration::from_millis(30));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        draw(cx);
    };
    tick(cx);
    let exit = cx.update(|window, _| window.painted_quads().into_iter()
        .any(|quad| quad.bounds.right() > px(80.).scale(window.scale_factor())
            && quad.bounds.right() < px(230.).scale(window.scale_factor())
            && quad.bounds.size.height > px(400.).scale(window.scale_factor())));
    assert!(exit, "the departing binder still paints at an intermediate position");
    keys(cx, "ctrl-alt-b");
    let reversed = bounds(cx, "binder-hide").right();
    assert!(reversed > px(28.) && reversed < start);
    tick(cx);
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
    super::init(cx);
    let prose = "The ship arrived on the evening tide. ".repeat(400);
    let novel = super::manuscript::start(cx, &[("untitled-scene", &prose)]);
    let cx = novel.cx;
    cx.simulate_resize(gpui::size(px(800.), px(680.)));
    keys(cx, "ctrl-alt-i");
    let editor = novel.workspace.read_with(cx, |ws, _| ws.scene_editor().unwrap().clone());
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

#[gpui::test]
fn buttons_hide_the_panels_and_rails_bring_them_back(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    keys(cx, "ctrl-alt-i");
    let (binder, inspector) = (binder_edge(cx), inspector_edge(cx));
    assert!(bounds(cx, "binder-hide").left() > bounds(cx, "binder-novel-settings").right());
    assert!(bounds(cx, "inspector-hide").right() <= bounds(cx, "inspector-tab-details").left());
    assert!(!is_drawn(cx, "binder-rail") && !is_drawn(cx, "inspector-rail"));

    click(cx, "binder-hide");
    assert_eq!(shown(&workspace, cx), (false, true, false));
    let rail = bounds(cx, "binder-rail");
    assert_eq!((rail.left(), rail.right()), (px(0.), binder_edge(cx)));
    assert_eq!(inspector_edge(cx), inspector, "the inspector stays as it is");

    click(cx, "inspector-hide");
    assert_eq!(shown(&workspace, cx), (false, false, false));
    assert_eq!(bounds(cx, "inspector-rail").left(), inspector_edge(cx));

    // Anywhere on the rail, not just its icon.
    click(cx, "binder-rail");
    click(cx, "inspector-rail");
    assert_eq!(shown(&workspace, cx), (true, true, false));
    assert_eq!((binder_edge(cx), inspector_edge(cx)), (binder, inspector));
    assert!(!is_drawn(cx, "binder-rail") && !is_drawn(cx, "inspector-rail"));
    // The keyboard never left the scene.
    cx.simulate_input("Words.");
    assert!(editor_text(&workspace, cx).ends_with("Words."));
}

#[gpui::test]
fn the_keyboard_leaves_a_panel_that_is_hidden(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    for (focus, hide) in [("ctrl-1", "ctrl-alt-b"), ("ctrl-3", "ctrl-alt-i"), ("ctrl-4", "ctrl-alt-j")] {
        keys(cx, focus);
        keys(cx, hide);
        let focused = cx.update(|window, cx| workspace.read(cx).scene_editor().unwrap().read(cx).is_focused(window, cx));
        assert!(focused, "{hide}");
    }
    assert_eq!(shown(&workspace, cx), (false, false, false));
    // Focusing one opens it.
    keys(cx, "ctrl-1");
    keys(cx, "ctrl-3");
    assert_eq!(shown(&workspace, cx), (true, true, false));
}

#[gpui::test]
fn focus_mode_has_no_rails(cx: &mut TestAppContext) {
    let (_dir, _root, _workspace, cx) = setup(cx);
    keys(cx, "ctrl-alt-i ctrl-alt-b");
    assert!(is_drawn(cx, "binder-rail"));
    keys(cx, "ctrl-alt-z");
    assert!(!is_drawn(cx, "binder-rail") && !is_drawn(cx, "inspector-rail"));
    // A panel shown in it is whole.
    keys(cx, "ctrl-alt-b");
    assert_eq!(binder_edge(cx), px(260.));
    keys(cx, "ctrl-alt-z");
    assert!(is_drawn(cx, "binder-rail"), "as before focus mode");
    assert!(!is_drawn(cx, "inspector-rail"));
}

#[gpui::test]
fn dragging_past_the_threshold_collapses_on_release(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    keys(cx, "ctrl-alt-i");
    let edge = binder_edge(cx);
    assert_eq!(edge, px(260.));
    drag(cx, x(edge), &[x(px(200.)), x(px(100.))]);
    assert_eq!(binder_edge(cx), px(160.), "its minimum, above the threshold");
    cx.simulate_mouse_move(x(px(70.)), MouseButton::Left, Modifiers::none());
    assert!(is_drawn(cx, "binder-rail"), "what releasing would do");
    assert_eq!(binder_edge(cx), px(28.));
    assert_eq!(shown(&workspace, cx), (true, true, false), "not until it's released");
    release(cx, x(px(70.)));
    assert_eq!(shown(&workspace, cx), (false, true, false));
    assert_eq!(binder_edge(cx), px(28.));
    click(cx, "binder-rail");
    assert_eq!(binder_edge(cx), px(260.), "as wide as before the drag");

    let edge = inspector_edge(cx);
    let right = cx.update(|window, _| window.viewport_size().width);
    drag(cx, x(edge), &[x(edge + px(40.)), x(right - px(50.))]);
    assert!(is_drawn(cx, "inspector-rail"));
    release(cx, x(right - px(50.)));
    assert_eq!(shown(&workspace, cx), (true, false, false));
    click(cx, "inspector-rail");
    assert_eq!(inspector_edge(cx), edge);
}

#[gpui::test]
fn dragging_back_cancels_the_collapse(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    // Also with the other panel hidden.
    for other_hidden in [false, true] {
        let edge = binder_edge(cx);
        drag(cx, x(edge), &[x(px(100.)), x(px(40.)), x(px(90.))]);
        assert!(!is_drawn(cx, "binder-rail"), "{other_hidden}");
        assert_eq!(binder_edge(cx), px(160.), "{other_hidden}");
        cx.simulate_mouse_move(x(px(230.)), MouseButton::Left, Modifiers::none());
        release(cx, x(px(230.)));
        assert!(shown(&workspace, cx).0);
        assert_eq!(binder_edge(cx), px(230.), "{other_hidden}");
        keys(cx, "ctrl-alt-i");
        assert_eq!(binder_edge(cx), px(230.), "toggling the inspector leaves the binder: {other_hidden}");
    }
}

#[gpui::test]
fn the_bottom_panel_collapses_by_dragging_too(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    keys(cx, "ctrl-alt-j");
    let top = bounds(cx, "bottom-tab-search").top();
    let bottom = bounds(cx, "desk-left").bottom();
    let status_bar = cx.update(|window, _| window.viewport_size().height) - bottom - px(300.);
    assert!(status_bar > px(0.) && status_bar < px(40.), "300 px tall at first, {status_bar:?} under it");
    let at = |y: Pixels| point(px(800.), y);
    drag(cx, at(bottom), &[at(bottom + px(150.)), at(bottom + px(270.))]);
    assert!(!is_drawn(cx, "bottom-tab-search"));
    assert!(shown(&workspace, cx).2);
    release(cx, at(bottom + px(270.)));
    assert!(!shown(&workspace, cx).2);
    keys(cx, "ctrl-alt-j");
    assert_eq!(bounds(cx, "bottom-tab-search").top(), top, "as tall as before");
}

#[gpui::test]
fn status_bar_button_toggles_the_bottom_panel(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    assert!(!shown(&workspace, cx).2);
    assert!(is_drawn(cx, "bottom-panel-toggle"));
    click(cx, "bottom-panel-toggle");
    assert!(shown(&workspace, cx).2);
    assert!(is_drawn(cx, "bottom-tab-search"));
    click(cx, "bottom-panel-toggle");
    assert!(!shown(&workspace, cx).2);
}

#[gpui::test]
fn the_first_pages_rail_remembers_the_writers_choice(cx: &mut TestAppContext) {
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("novel");
    let project = Project::create(&root, "Novel").unwrap();
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    {
        let (ws, cx) = cx.add_window_view(|window, cx| {
            Workspace::initialize(project, store.clone(), crate::workspace::Start::Writing, window, cx)
        });
        draw(cx);
        assert!(ws.read_with(cx, |ws, _| !ws.show_inspector && ws.marks.clean_page));
        ws.update(cx, |ws, cx| ws.shutdown(cx));
        assert!(store.load().hide_inspector);
    }
    {
        let (_ws, cx) = open(cx, &root, store.clone());
        click(cx, "inspector-rail");
        assert!(!store.load().hide_inspector);
    }
    let (_ws, cx) = open(cx, &root, store);
    assert!(is_drawn(cx, "inspector-hide"));
}

#[gpui::test]
fn sizes_are_kept_between_runs(cx: &mut TestAppContext) {
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    let inspector = {
        let (_workspace, cx) = open(cx, &root, store.clone());
        keys(cx, "ctrl-alt-i");
        keys(cx, "ctrl-alt-j");
        let edge = binder_edge(cx);
        drag(cx, x(edge), &[x(px(300.)), x(px(340.))]);
        release(cx, x(px(340.)));
        let state = store.load();
        assert_eq!((state.binder_width, state.inspector_width, state.bottom_height), (Some(340.), None, None));
        let edge = inspector_edge(cx);
        drag(cx, x(edge), &[x(edge - px(50.))]);
        release(cx, x(edge - px(50.)));
        let bottom = bounds(cx, "desk-left").bottom();
        drag(cx, point(px(800.), bottom), &[point(px(800.), bottom - px(60.))]);
        release(cx, point(px(800.), bottom - px(60.)));
        let state = store.load();
        assert_eq!(
            (state.binder_width, state.inspector_width, state.bottom_height),
            (Some(340.), Some(350.), Some(360.))
        );
        // A hidden panel's size too.
        keys(cx, "ctrl-alt-b");
        inspector_edge(cx)
    };
    let (_workspace, cx) = open(cx, &root, store);
    assert_eq!(inspector_edge(cx), inspector);
    assert!(is_drawn(cx, "binder-rail"));
    keys(cx, "ctrl-alt-b");
    assert_eq!(binder_edge(cx), px(340.));
}

#[gpui::test]
fn a_small_window_still_has_room_for_the_editor(cx: &mut TestAppContext) {
    super::init(cx);
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("novel"), "Novel").unwrap().root().to_path_buf();
    let store = UiStateStore::at(dir.path().join("ui.toml"));
    store.save(&crate::ui_state::UiState {
        hide_inspector: false,
        binder_width: Some(500.),
        inspector_width: Some(540.),
        ..Default::default()
    });
    let (_workspace, cx) = open(cx, &root, store.clone());
    cx.simulate_resize(gpui::size(px(900.), px(700.)));
    let (left, right) = (binder_edge(cx), inspector_edge(cx));
    assert_eq!(right - left, px(320.), "{left:?}–{right:?}");
    assert!(is_drawn(cx, "inspector-hide"));
    cx.simulate_resize(gpui::size(px(1600.), px(900.)));
    assert_eq!(binder_edge(cx), px(500.), "the width chosen, once there is room");
    assert_eq!(store.load().binder_width, Some(500.));
}

#[gpui::test]
fn the_desk_focuses_and_scrolls_the_sheet(cx: &mut TestAppContext) {
    let (_dir, _root, workspace, cx) = setup(cx);
    // Pasted: typing this much takes most of a minute.
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("A line.\n\n".repeat(200)));
    keys(cx, "ctrl-v");
    select(&workspace, 3..3, cx);
    draw(cx);
    let sheet = bounds(cx, "sheet");
    let (left, right) = (bounds(cx, "desk-left"), bounds(cx, "desk-right"));
    assert!(left.size.width > px(24.), "{left:?}");
    assert!((left.size.width - right.size.width).abs() <= px(1.), "centred");
    assert_eq!(sheet.top(), left.top());

    keys(cx, "ctrl-1");
    let focused = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| workspace.read(cx).scene_editor().unwrap().read(cx).is_focused(window, cx))
    };
    assert!(!focused(cx));
    for side in ["desk-left", "desk-right"] {
        keys(cx, "ctrl-1");
        click(cx, side);
        assert!(focused(cx), "{side}");
        let cursor = workspace.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).cursor(cx));
        assert_eq!(cursor, 3, "{side}");
    }

    let scrolled = |cx: &mut VisualTestContext| {
        workspace.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).state().read(cx).scroll_y_f64())
    };
    let before = scrolled(cx);
    cx.simulate_event(gpui::ScrollEvent {
        position: right.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-120.))),
        ..Default::default()
    });
    draw(cx);
    assert_eq!(scrolled(cx), before - 120.);
}

#[gpui::test]
fn document_scroll_buttons_keep_the_selection_and_focus(cx: &mut TestAppContext) {
    let (_dir, _, workspace, cx) = setup(cx);
    cx.simulate_resize(gpui::size(px(1800.), px(800.)));
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("A line.\n\n".repeat(100)));
    keys(cx, "ctrl-v");
    select(&workspace, 2..5, cx);
    draw(cx);
    let before = editor_text(&workspace, cx);
    click(cx, "nav-bottom");
    workspace.update_in(cx, |ws, window, cx| {
        let editor = ws.scene_editor().unwrap().read(cx);
        assert_eq!(editor.selection(cx), 2..5);
        assert!(editor.is_focused(window, cx));
        let screen = editor.screen(cx);
        assert!((screen.top - screen.end).abs() < 1.);
    });
    assert_eq!(editor_text(&workspace, cx), before);
    click(cx, "nav-top");
    click(cx, "nav-down");
    let y = workspace.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).scroll_y(cx));
    assert!(y < -100.);
    click(cx, "nav-up");
    assert_eq!(workspace.read_with(cx, |ws, cx| ws.scene_editor().unwrap().read(cx).scroll_y(cx)), 0.);
}

#[gpui::test]
fn typewriter_paging_stays_at_the_last_line_until_typing(cx: &mut TestAppContext) {
    let (_dir, _, workspace, cx) = setup(cx);
    cx.update(|_, cx| cx.global_mut::<crate::config::Config>().editor.typewriter = true);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("A line.\n\n".repeat(100)));
    keys(cx, "ctrl-v");
    select(&workspace, 2..5, cx);
    draw(cx);
    click(cx, "nav-bottom");
    cx.run_until_parked();
    draw(cx);
    let bottom = workspace.read_with(cx, |ws, cx| {
        let editor = ws.scene_editor().unwrap().read(cx);
        assert_eq!(editor.selection(cx), 2..5);
        editor.screen(cx)
    });
    assert!(bottom.top > 0. && (bottom.top - bottom.end).abs() < 1.);
    cx.simulate_input("X");
    cx.run_until_parked();
    draw(cx);
    workspace.read_with(cx, |ws, cx| {
        let editor = ws.scene_editor().unwrap().read(cx);
        assert!(editor.text(cx).starts_with("A Xe."));
        assert_eq!(editor.screen(cx).top, 0.);
    });
}

#[gpui::test]
fn navigation_visibility_is_saved_and_focus_mode_hides_it_temporarily(cx: &mut TestAppContext) {
    use crate::workspace::{ToggleNavigationControls, ToggleFocusMode};
    let (dir, _, workspace, cx) = setup(cx);
    let path = dir.path().join("ui.toml");
    workspace.update(cx, |ws, _| ws.ui_state = UiStateStore::at(path.clone()));
    cx.simulate_resize(gpui::size(px(1600.), px(800.)));
    assert!(is_drawn(cx, "nav-next"));
    cx.dispatch_action(ToggleFocusMode);
    assert!(!is_drawn(cx, "nav-next"));
    cx.dispatch_action(ToggleFocusMode);
    assert!(is_drawn(cx, "nav-next"));
    cx.dispatch_action(ToggleNavigationControls);
    assert!(!is_drawn(cx, "nav-next"));
    assert!(UiStateStore::at(path).load().toolbars.hide_navigation);
    cx.dispatch_action(ToggleFocusMode);
    cx.dispatch_action(ToggleFocusMode);
    assert!(!is_drawn(cx, "nav-next"));
}

#[gpui::test]
fn compact_navigation_opens_the_same_actions_in_a_split(cx: &mut TestAppContext) {
    let (_dir, _, workspace, cx) = setup(cx);
    cx.simulate_resize(gpui::size(px(1240.), px(780.)));
    workspace.update_in(cx, |ws, window, cx| {
        let chapter = ws.project.structure.sections[0].id.clone();
        let second = ws.project.create_scene(&chapter, "Second").unwrap();
        ws.open_to_side(crate::binder::BinderRef::Scene(second), window, cx);
    });
    draw(cx);
    assert!(is_drawn(cx, "document-navigation"));
    assert!(!is_drawn(cx, "nav-next"));
    click(cx, "document-navigation");
    keys(cx, "escape");
    assert!(is_drawn(cx, "close-pane-left"));
    assert!(is_drawn(cx, "close-pane-right"));
}
