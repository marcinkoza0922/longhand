//! The manuscript axis, distances, and selection are independent of filtering.

use gpui::{AppContext as _, TestAppContext, px, size};

use super::super::{ThreadGraph, ThreadMode, preferences::Detail};
use super::{init, press, redraw, slug};
use crate::manuscript::model::{Filters, Gap};

#[gpui::test]
fn fit_and_word_spacing_include_filtered_scenes_and_resize(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = longhand_core::sample::create(&dir.path().join("Harbour")).unwrap();
    let (view, cx) = cx.add_window_view(|window, cx| ThreadGraph::new(&project, window, cx));
    cx.update(|window, cx| view.update(cx, |v, cx| v.focus(window, cx)));
    redraw(cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.mode, ThreadMode::Manuscript);
        let pacing = &v.model.pacing[&slug("the-inheritance")];
        assert_eq!(
            pacing.longest,
            Some((0, 4, Gap {
                scenes: 3,
                words: ["the-lantern", "the-passenger-list", "the-crossing"]
                    .iter().map(|id| project.document_word_count(&slug(id))).sum(),
            }))
        );
        let subplot = &v.model.pacing[&slug("smuggling-ring")];
        assert_eq!(subplot.last, Some(6));
        assert_eq!(subplot.since.scenes, 1);
        assert_eq!(subplot.missing, ["The Admiralty"]);
        let tip = &v.model.events[&slug("untitled-scene")].tooltip;
        assert!(tip.contains("Inherited from event “Mara arrives"));
        assert!(v.inherited(
            &v.model.graph.nodes[v.model.graph.find(&slug("untitled-scene"), Some(&slug("smuggling-ring"))).unwrap()]
        ));
    });
    press(cx, "= s");
    for width in [600., 1200.] {
        cx.simulate_resize(size(px(width), px(450.)));
        redraw(cx);
        view.read_with(cx, |v, _| {
            assert_eq!(v.prefs.detail, Detail::Overview);
            let cols = &v.model.columns;
            assert!((cols.iter().map(|col| col.width).sum::<f32>() - v.area_size().unwrap().0).abs() < 0.1);
            assert!(cols[0].width > cols[1].width);
            assert!(!v.has_map());
        });
    }
    let before = view.read_with(cx, |v, _| v.model.columns[2].left);
    let filter = Filters { thread: Some(slug("the-inheritance")), ..Filters::default() };
    view.update(cx, |v, cx| v.project_changed_scoped(&project, None, &filter, &Default::default(), cx));
    view.read_with(cx, |v, _| {
        assert!(!v.model.columns[1].matches);
        assert!((v.model.columns[2].left - before).abs() < 0.1);
        assert_eq!(v.model.pacing[&slug("smuggling-ring")].last, Some(6));
    });
    press(cx, "+ +");
    assert!(view.read_with(cx, |v, _| v.has_map()));
}

#[gpui::test]
fn saved_preferences_follow_ids_and_keep_events_separate(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = longhand_core::sample::create(&dir.path().join("Harbour")).unwrap();
    let (view, cx) = cx.add_window_view(|window, cx| ThreadGraph::new(&project, window, cx));
    let state = view.update(cx, |v, cx| {
        v.prefs.words = true;
        v.prefs.pins.push(slug("smuggling-ring"));
        v.prefs.gutter = 276.;
        v.document_detail(Detail::Overview, cx);
        v.view_state()
    });
    let again = cx.update(|_, cx| {
        cx.new(|cx| ThreadGraph::new_scoped(&project, None, Default::default(), &Default::default(), &state, cx))
    });
    again.read_with(cx, |v, _| {
        assert_eq!(v.mode, ThreadMode::Manuscript);
        assert!(v.prefs.words);
        assert_eq!(v.prefs.detail, Detail::Overview);
        assert_eq!(v.lane_id(0), Some(slug("smuggling-ring")));
        assert_eq!(v.lane_id(v.selected_lane().unwrap()), Some(slug("the-inheritance")));
        assert!((v.gutter() - 276.).abs() < 0.1);
    });
}

#[gpui::test]
fn a_long_book_fits_and_the_navigator_and_gutter_drag_independently(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, point};
    use longhand_core::{Project, story::Thread};

    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let mut project = Project::create(dir.path().join("long"), "Long").unwrap();
    let id = project.create_record::<Thread>("Family").unwrap();
    let chapter = project.structure.sections[0].id.clone();
    project.set_section_threads(&chapter, vec![id]).unwrap();
    for ix in 2..=120 {
        project.append_document(&chapter, &format!("Scene {ix}")).unwrap();
    }
    let (view, cx) = cx.add_window_view(|window, cx| ThreadGraph::new(&project, window, cx));
    cx.update(|window, cx| view.update(cx, |v, cx| v.focus(window, cx)));
    cx.simulate_resize(size(px(960.), px(480.)));
    redraw(cx);
    let map = cx.debug_bounds("thread-map").unwrap();
    let start = point(map.left() + px(7.), map.center().y);
    let end = point(map.right() - px(7.), map.center().y);
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(v.scroll.x > v.model.graph.width * 0.9);
        assert_eq!(v.model.graph.nodes.len(), 120);
        assert!(v.inherited(&v.model.graph.nodes[0]));
    });
    press(cx, "= end");
    redraw(cx);
    let start = view.read_with(cx, |v, _| v.viewport.get().origin + point(px(v.gutter()), px(18.)));
    let end = start + point(px(50.), px(0.));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    view.read_with(cx, |v, _| {
        assert!(!v.has_map());
        assert_eq!(v.selected_node().unwrap().column, 119);
        assert!((v.gutter() - super::GUTTER_W - 50.).abs() < 0.5);
        assert!(v.selected_node().unwrap().rect.right() <= v.area_size().unwrap().0);
    });
}

#[test]
fn unplaced_scenes_are_visible_but_have_no_pacing_distance() {
    use super::super::layout::EdgeKind;
    use super::super::model::Model;
    let dir = tempfile::tempdir().unwrap();
    let mut project = longhand_core::sample::create(&dir.path().join("Harbour")).unwrap();
    let loose = slug("the-lantern");
    project.place_document(&loose, None).unwrap();
    let model = Model::build(
        &project,
        ThreadMode::Manuscript,
        None,
        &Filters::default(),
        &Default::default(),
        &Default::default(),
    );
    let id = slug("smuggling-ring");
    let report = &model.pacing[&id];
    assert_eq!(report.count, 5);
    assert_eq!(report.last, Some(5));
    assert_eq!(report.since.scenes, 1);
    assert_eq!(report.longest, Some((2, 5, Gap {
        scenes: 2,
        words: project.document_word_count(&slug("the-summer-house")) + project.document_word_count(&slug("the-audience")),
    })));
    let node = model.graph.find(&loose, Some(&id)).unwrap();
    assert!(!model.graph.edges.iter().any(|edge| edge.kind == EdgeKind::Thread && edge.to == node));
}

#[gpui::test]
fn responsive_graph_reserves_the_selected_node(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = longhand_core::sample::create(&dir.path().join("Harbour")).unwrap();
    let (view, cx) = cx.add_window_view(|window, cx| ThreadGraph::new(&project, window, cx));
    cx.update(|window, cx| view.update(cx, |v, cx| v.focus(window, cx)));
    redraw(cx);
    cx.simulate_resize(size(px(340.), px(244.)));
    redraw(cx);
    view.read_with(cx, |v, _| {
        let node = v.selected_node().unwrap().rect;
        let (_, h) = v.area_size().unwrap();
        assert!(v.scroll.y <= node.y && v.scroll.y + h >= node.bottom(), "{node:?}, {h}");
    });
}

// docs/spec/workspace.md#ui-021. Sample every width on the way to a
// wrapped toolbar. Scrolling and the gutter track the visible rectangle,
// fitting the graph is independent of that sampling rate.
#[gpui::test]
fn responsive_graph_fits_once_per_destination(cx: &mut TestAppContext) {
    init(cx);
    let dir = tempfile::tempdir().unwrap();
    let project = longhand_core::sample::create(&dir.path().join("Harbour")).unwrap();
    let (view, cx) = cx.add_window_view(|window, cx| ThreadGraph::new(&project, window, cx));
    cx.update(|window, cx| view.update(cx, |v, cx| v.focus(window, cx)));
    cx.simulate_resize(size(px(612.), px(340.)));
    redraw(cx);
    let mut fitted = None;
    for width in [612., 578., 504., 425., 380., 360., 340.] {
        view.update(cx, |v, cx| {
            v.reflow.width = px(340.);
            v.reflow.remaining = px(width - 340.);
            cx.notify();
        });
        cx.simulate_resize(size(px(width), px(340.)));
        redraw(cx);
        view.read_with(cx, |v, _| {
            let graph = fitted.get_or_insert_with(|| v.model.graph.clone());
            assert!(std::rc::Rc::ptr_eq(graph, &v.model.graph), "relayout at {width}");
            assert!((v.visible_width() - width).abs() < 1.);
            let (w, _) = v.area_size().unwrap();
            assert!((v.gutter() + w - width).abs() < 1.);
        });
    }
}
