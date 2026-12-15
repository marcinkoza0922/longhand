//! Tests for the thread graph to scale: switching the spacing, zooming
//! with the keys and the wheel, and keeping both in UI state.
use gpui::{Modifiers, ScrollDelta, ScrollEvent, TestAppContext, point, px};

use super::super::layout::Selection;
use super::super::layout::axis::{MAX_SCALE, ZOOM_STEP};
use super::*;

/// The scale the graph is drawn at (`None` by order).
fn scale(graph: &Entity<ThreadGraph>, cx: &mut VisualTestContext) -> Option<f64> {
    graph.read_with(cx, |g, _| g.model.graph.axis.as_ref().map(|axis| axis.scale))
}

/// The selected node's left edge on screen, in the part the graph scrolls in.
fn selected_x(graph: &Entity<ThreadGraph>, cx: &mut VisualTestContext) -> f32 {
    graph.read_with(cx, |g, _| match g.selected {
        Some(Selection::Node(n)) => g.model.graph.nodes[n].rect.x - g.scroll.x,
        _ => panic!("no node selected"),
    })
}

#[gpui::test]
fn s_switches_between_by_order_and_to_scale(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path(), 0);
    let (graph, cx, _) = setup(cx, &project);
    assert_eq!(scale(&graph, cx), None);
    press(cx, "right right");
    assert_eq!(selected(&graph, cx), event("arrives"));

    press(cx, "s");
    redraw(cx);
    let fitted = scale(&graph, cx).expect("to scale");
    assert_eq!(selected(&graph, cx), event("arrives"), "the selection stays");
    // Fitted: all of story time, from 1157 to 1182, is in the view.
    graph.read_with(cx, |g, _| {
        let (w, _) = g.area_size().unwrap();
        let axis = g.model.graph.axis.as_ref().unwrap();
        assert!(axis.end <= w, "{} in {w}", axis.end);
        assert!(g.model.graph.undated_divider().is_some());
    });
    assert!(fitted < MAX_SCALE);

    press(cx, "s");
    assert_eq!(scale(&graph, cx), None);
    assert_eq!(selected(&graph, cx), event("arrives"));
}

/// Select an event's node and scroll it into sight.
fn select(graph: &Entity<ThreadGraph>, id: &str, cx: &mut VisualTestContext) {
    graph.update(cx, |g, cx| {
        let n = g.model.graph.find(&slug(id), None).unwrap();
        g.select(Some(Selection::Node(n)), cx);
    });
    redraw(cx);
}

#[gpui::test]
fn zoom_keys_zoom_around_the_selected_node(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    // Thirty more events, a year apart from 1200: wider than the view once
    // zoomed in, with room to scroll either side of the selection.
    let project = project(dir.path(), 30);
    let (graph, cx, _) = setup(cx, &project);
    // By order, the zoom keys do nothing.
    press(cx, "+");
    assert_eq!(scale(&graph, cx), None);

    press(cx, "s");
    redraw(cx);
    press(cx, "+ +");
    select(&graph, "later-15", cx);
    let before = (scale(&graph, cx).unwrap(), selected_x(&graph, cx));
    press(cx, "+");
    let after = scale(&graph, cx).unwrap();
    assert!((after / before.0 - ZOOM_STEP).abs() < 1e-9, "{before:?} → {after}");
    assert!((selected_x(&graph, cx) - before.1).abs() < 0.5, "the selected node stays put");
    // And back: where it was.
    press(cx, "-");
    let zoomed = scale(&graph, cx).unwrap();
    assert!((zoomed - before.0).abs() < 1e-12);
    assert!((selected_x(&graph, cx) - before.1).abs() < 0.5, "back where it was");

    // Ctrl+= and Ctrl+- in Standard too.
    press(cx, "ctrl-=");
    assert!(scale(&graph, cx).unwrap() > zoomed);
    press(cx, "ctrl--");
    assert!((scale(&graph, cx).unwrap() - zoomed).abs() < 1e-12);

    // = fits again, from the start.
    press(cx, "=");
    assert!((scale(&graph, cx).unwrap() * ZOOM_STEP.powi(2) - before.0).abs() < 1e-9 * before.0);
    assert_eq!(graph.read_with(cx, |g, _| (g.scale, g.scroll.x)), (None, 0.));
}

#[gpui::test]
fn ctrl_and_the_wheel_zoom_around_the_pointer(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path(), 30);
    let (graph, cx, _) = setup(cx, &project);
    press(cx, "s");
    redraw(cx);
    let pointer = 500.;
    // The pointer in the part the graph scrolls in.
    let anchor = graph.read_with(cx, |g, _| pointer - f32::from(g.viewport.get().origin.x) - GUTTER_W);
    let tick = graph.read_with(cx, |g, _| g.model.graph.axis.as_ref().unwrap().tick_at(g.scroll.x + anchor));
    let on_screen = |graph: &Entity<ThreadGraph>, cx: &mut VisualTestContext| {
        graph.read_with(cx, |g, _| g.model.graph.axis.as_ref().unwrap().x_of(tick) - g.scroll.x)
    };
    let before = scale(&graph, cx).unwrap();
    let wheel = |lines: f32| ScrollEvent {
        position: point(px(pointer), px(200.)),
        delta: ScrollDelta::Lines(point(0., lines)),
        modifiers: Modifiers::control(),
        ..Default::default()
    };
    cx.simulate_event(wheel(2.));
    cx.run_until_parked();
    let after = scale(&graph, cx).unwrap();
    assert!((after / before - ZOOM_STEP.powi(2)).abs() < 1e-6);
    assert!((on_screen(&graph, cx) - anchor).abs() < 0.5, "the same moment under the pointer");
    assert_eq!(graph.read_with(cx, |g, _| g.scroll.y), 0., "Ctrl doesn't scroll");
    cx.simulate_event(wheel(-2.));
    cx.run_until_parked();
    assert!((scale(&graph, cx).unwrap() - before).abs() < 1e-12);
}

#[gpui::test]
fn the_spacing_and_zoom_survive_a_round_trip(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path(), 0);
    let (graph, cx, _) = setup(cx, &project);
    press(cx, "s");
    redraw(cx);
    press(cx, "+ + right");
    let state = graph.read_with(cx, |g, _| g.view_state());
    assert_eq!(state.get("spacing").and_then(|v| v.as_str()), Some("scale"));
    let (zoom, item) = (scale(&graph, cx).unwrap(), selected(&graph, cx));

    let restored = cx.update(|window, cx| {
        cx.new(|cx| {
            let mut g = ThreadGraph::new(&project, window, cx);
            g.restore_view_state(&state, cx);
            g
        })
    });
    assert!((scale(&restored, cx).unwrap() - zoom).abs() < 1e-12);
    assert_eq!(restored.read_with(cx, |g, _| g.selected()), item);

    // By order is saved as such, with no zoom.
    press(cx, "s");
    let state = graph.read_with(cx, |g, _| g.view_state());
    assert_eq!(state.get("spacing").and_then(|v| v.as_str()), Some("order"));
    restored.update(cx, |g, cx| g.restore_view_state(&state, cx));
    assert_eq!(scale(&restored, cx), None);
}
