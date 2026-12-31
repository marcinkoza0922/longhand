//! Tests for the thread graph view.
use std::cell::RefCell;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use gpui::{
    Entity, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext,
    VisualTestContext, point, px, size,
};
use gpui_kit::AppContext as _;
use longhand_core::story::{Event, Thread};
use longhand_core::{Project, Slug};

// Not `use super::*`: that would import GPUI's `test` attribute through
// `gpui_kit::*`, and `#[gpui::test]` expands to a plain `#[test]`.
use super::layout::{Pt, Selection};
use super::{GUTTER_W, HEADER_H, ThreadGraph};
use crate::binder::BinderRef;
use crate::story::StoryEvent;

type Events = Rc<RefCell<Vec<StoryEvent>>>;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// The sample's threads and events: two threads sharing `arrives`,
/// `leads_to` links, an undated member, and `extra` more events in the
/// smuggling thread, one a year.
fn project(dir: &Path, extra: usize) -> Project {
    let root = Project::create(dir.join("novel"), "Novel").unwrap().root().to_path_buf();
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        "threads/inheritance.toml",
        "id = \"inheritance\"\ntitle = \"The Inheritance\"\nkind = \"main\"\n\
         events = [\"affair\", \"born\", \"arrives\", \"audience\"]\n",
    );
    let later = (0..extra).map(|i| format!(", \"later-{i:02}\"")).collect::<String>();
    write("threads/smuggling.toml", &format!("id = \"smuggling\"\ntitle = \"The Smuggling Ring\"\nevents = [\"borrows\", \"arrives\"{later}, \"teeth\"]\n"));
    let event = |id: &str, body: &str| {
        write(&format!("codex/events/{id}.md"), &format!("---\nid: {id}\ntype: event\nname: {id}\n{body}\n---\n"));
    };
    event("affair", "threads: [inheritance]\ntime: { at: \"1157-06\" }\nleads_to: [born]");
    event("born", "threads: [inheritance]\ntime: { at: \"1158-11-02\" }");
    event("arrives", "time: { at: \"1182-01-14\" }\nthreads: [inheritance, smuggling]\nleads_to: [audience]");
    event("audience", "threads: [inheritance]\ntime: { at: \"1182-01-16\" }");
    event("borrows", "threads: [smuggling]\ntime: { at: \"1181\" }\nleads_to: [teeth]");
    event("teeth", "threads: [smuggling]");
    for i in 0..extra {
        event(&format!("later-{i:02}"), &format!("time: {{ at: \"{}\" }}\nthreads: [smuggling]", 1200 + i));
    }
    Project::open(&root).unwrap()
}

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::app::init_with(crate::config::Config::default(), None, cx);
    });
}

fn events_graph(project: &Project, cx: &mut gpui::Context<ThreadGraph>) -> ThreadGraph {
    let mut state = toml::Table::new();
    state.insert("mode".into(), "events".into());
    ThreadGraph::new_scoped(project, None, Default::default(), &Default::default(), &state, cx)
}

fn setup<'a>(
    cx: &'a mut TestAppContext,
    project: &Project,
) -> (Entity<ThreadGraph>, &'a mut VisualTestContext, Events) {
    init(cx);
    let (graph, cx) = cx.add_window_view(|_, cx| events_graph(project, cx));
    cx.update(|window, _| window.activate_window());
    cx.update(|window, cx| graph.update(cx, |g, cx| g.focus(window, cx)));
    let events = Events::default();
    let sink = events.clone();
    cx.update(|_, cx| {
        cx.subscribe(&graph, move |_, event: &StoryEvent, _| sink.borrow_mut().push(event.clone())).detach()
    });
    redraw(cx);
    (graph, cx, events)
}

/// Draw a frame, so the view knows its size.
fn redraw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

fn press(cx: &mut VisualTestContext, keys: &str) {
    let os = cx.update(|_, cx| cx.platform_info().os);
    for key in keys.split(' ') {
        let keystroke = Keystroke::parse_with_os(key, os).unwrap();
        cx.simulate_event(KeyDownEvent { keystroke: keystroke.clone(), is_held: false, prefer_character_input: false });
        cx.simulate_event(KeyUpEvent { keystroke });
        cx.run_until_parked();
    }
}

fn selected(graph: &Entity<ThreadGraph>, cx: &mut VisualTestContext) -> Option<BinderRef> {
    graph.read_with(cx, |g, _| g.selected())
}

fn event(id: &str) -> Option<BinderRef> {
    Some(BinderRef::Event(slug(id)))
}

fn thread(id: &str) -> Option<BinderRef> {
    Some(BinderRef::Thread(slug(id)))
}

/// The lane of the selected node (its thread, `None` for Unthreaded or a
/// lane's title).
fn selected_lane(graph: &Entity<ThreadGraph>, cx: &mut VisualTestContext) -> Option<Slug> {
    graph.read_with(cx, |g, _| match g.selected {
        Some(Selection::Node(n)) => g.model.graph.lanes[g.model.graph.nodes[n].lane].thread.clone(),
        _ => None,
    })
}

fn opened(events: &Events) -> Vec<BinderRef> {
    events
        .borrow()
        .iter()
        .filter_map(|e| match e {
            StoryEvent::Open(item) => Some(item.clone()),
            _ => None,
        })
        .collect()
}

fn last_selected(events: &Events) -> Option<BinderRef> {
    events.borrow().iter().rev().find_map(|e| match e {
        StoryEvent::Selected(item) => Some(item.clone()),
        _ => None,
    })?
}

/// Where a node is in the window.
fn node_center(graph: &Entity<ThreadGraph>, event: &str, cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    graph.read_with(cx, |g, _| {
        let n = g.model.graph.find(&slug(event), None).unwrap();
        let rect = g.model.graph.nodes[n].rect;
        g.viewport.get().origin + point(px(GUTTER_W + rect.center_x() - g.scroll.x), px(HEADER_H + rect.center_y() - g.scroll.y))
    })
}

#[gpui::test]
fn arrows_move_between_nodes_and_lanes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path(), 0);
    let (graph, cx, events) = setup(cx, &project);
    assert_eq!(selected(&graph, cx), event("affair"), "the first lane's first node");

    press(cx, "right");
    assert_eq!(selected(&graph, cx), event("born"));
    assert_eq!(last_selected(&events), event("born"), "the inspector hears of it");
    press(cx, "right");
    assert_eq!(selected(&graph, cx), event("arrives"));
    // Down: the same event, in the smuggling lane.
    press(cx, "down");
    assert_eq!(selected(&graph, cx), event("arrives"));
    assert_eq!(selected_lane(&graph, cx), Some(slug("smuggling")));
    press(cx, "end");
    assert_eq!(selected(&graph, cx), event("teeth"), "the undated member is last");
    press(cx, "up");
    assert_eq!(selected(&graph, cx), event("audience"), "the nearest node above");
    press(cx, "home left");
    assert_eq!(selected(&graph, cx), thread("inheritance"), "left of the first node: the lane's title");
    press(cx, "down");
    assert_eq!(selected(&graph, cx), thread("smuggling"));
    press(cx, "right");
    assert_eq!(selected(&graph, cx), event("borrows"));
}

#[gpui::test]
fn enter_opens_the_event_or_the_thread(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path(), 0);
    let (_graph, cx, events) = setup(cx, &project);

    press(cx, "right enter");
    assert_eq!(opened(&events), [BinderRef::Event(slug("born"))]);
    press(cx, "shift-enter");
    assert_eq!(opened(&events)[1], BinderRef::Thread(slug("inheritance")), "the node's thread");
    press(cx, "down home left enter");
    assert_eq!(opened(&events)[2], BinderRef::Thread(slug("smuggling")), "the selected title's thread");
}

#[gpui::test]
fn helix_and_vim_keys_move_too(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path(), 0);
    let (graph, cx, _events) = setup(cx, &project);
    cx.update(|_, cx| {
        cx.global_mut::<crate::config::Config>().keymap.preset = crate::config::Preset::Vim;
        crate::keymap::reload(cx);
    });
    press(cx, "l l j");
    assert_eq!(selected(&graph, cx), event("arrives"));
    assert_eq!(selected_lane(&graph, cx), Some(slug("smuggling")));
    press(cx, "$ k");
    assert_eq!(selected(&graph, cx), event("audience"));
}

/// The selected node is inside the part of the view the graph scrolls in.
fn assert_in_sight(graph: &Entity<ThreadGraph>, cx: &mut VisualTestContext) {
    graph.read_with(cx, |g, _| {
        let Some(Selection::Node(n)) = g.selected else { panic!("no node selected") };
        let (rect, scroll, view) = (g.model.graph.nodes[n].rect, g.scroll, g.viewport.get().size);
        let (w, h) = (f32::from(view.width) - GUTTER_W, f32::from(view.height) - HEADER_H);
        assert!(rect.x >= scroll.x && rect.right() <= scroll.x + w, "{rect:?} at {scroll:?} in {w}");
        assert!(rect.y >= scroll.y && rect.bottom() <= scroll.y + h, "{rect:?} at {scroll:?} in {h}");
    });
}

#[gpui::test]
fn the_view_scrolls_to_keep_the_selection_in_sight(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path(), 30);
    let (graph, cx, _events) = setup(cx, &project);
    cx.simulate_resize(size(px(900.), px(500.)));
    redraw(cx);
    assert_eq!(graph.read_with(cx, |g, _| g.scroll), Pt::default());

    press(cx, "down end");
    redraw(cx);
    let far = graph.read_with(cx, |g, _| g.scroll.x);
    assert!(far > 0., "scrolled right");
    assert_in_sight(&graph, cx);

    press(cx, "home");
    assert!(graph.read_with(cx, |g, _| g.scroll.x) < far, "back left");
    assert_in_sight(&graph, cx);
    let home = graph.read_with(cx, |g, _| g.scroll.x);
    press(cx, "left");
    assert_eq!(graph.read_with(cx, |g, _| g.scroll.x), home, "the lane's title is always in sight");
    press(cx, "right");
    graph.update(cx, |g, cx| {
        g.scroll.x = 0.;
        cx.notify();
    });

    // The wheel scrolls, within the content.
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(400.), px(200.)),
        delta: gpui::ScrollDelta::Pixels(point(px(-300.), px(0.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert_eq!(graph.read_with(cx, |g, _| g.scroll.x), 300.);
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(400.), px(200.)),
        delta: gpui::ScrollDelta::Pixels(point(px(1000.), px(1000.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert_eq!(graph.read_with(cx, |g, _| g.scroll), Pt::default());

    // Dragging scrolls too, and the press that started it doesn't select.
    let before = selected(&graph, cx);
    let (button, modifiers) = (MouseButton::Left, Modifiers::none());
    let start = node_center(&graph, "born", cx);
    let end = point(start.x - px(250.), start.y);
    cx.simulate_event(MouseDownEvent { button, position: start, modifiers, click_count: 1, first_mouse: false });
    for x in [start.x - px(50.), end.x] {
        let position = point(x, start.y);
        cx.simulate_event(gpui::MouseMoveEvent { position, pressed_button: Some(button), modifiers });
    }
    cx.simulate_event(MouseUpEvent { button, position: end, modifiers, click_count: 1 });
    cx.run_until_parked();
    assert_eq!(graph.read_with(cx, |g, _| g.scroll.x), 250.);
    assert_eq!(selected(&graph, cx), before);
}

#[gpui::test]
fn a_click_selects_and_a_double_click_opens(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path(), 0);
    let (graph, cx, events) = setup(cx, &project);

    let born = node_center(&graph, "born", cx);
    cx.simulate_click(born, Modifiers::none());
    assert_eq!(selected(&graph, cx), event("born"));
    assert!(opened(&events).is_empty());

    for (count, up) in [(1, false), (1, true), (2, false), (2, true)] {
        let (button, modifiers, position) = (MouseButton::Left, Modifiers::none(), born);
        if up {
            cx.simulate_event(MouseUpEvent { button, position, modifiers, click_count: count });
        } else {
            cx.simulate_event(MouseDownEvent { button, position, modifiers, click_count: count, first_mouse: false });
        }
    }
    cx.run_until_parked();
    assert_eq!(opened(&events), [BinderRef::Event(slug("born"))]);

    // A lane's title.
    let origin = graph.read_with(cx, |g, _| g.viewport.get().origin);
    cx.simulate_click(origin + point(px(40.), px(HEADER_H + 88. + 40.)), Modifiers::none());
    assert_eq!(selected(&graph, cx), thread("smuggling"));
}

#[gpui::test]
fn the_selection_and_scroll_survive_a_round_trip(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let project = project(dir.path(), 30);
    let (graph, cx, _events) = setup(cx, &project);
    cx.simulate_resize(size(px(900.), px(500.)));
    press(cx, "down end left");
    let state = graph.read_with(cx, |g, _| g.view_state());
    let (item, lane, scroll) = (selected(&graph, cx), selected_lane(&graph, cx), graph.read_with(cx, |g, _| g.scroll));
    assert_eq!(item, event("later-29"));
    assert!(scroll.x > 0.);

    let restored = cx.update(|_, cx| {
        cx.new(|cx| {
            let mut g = events_graph(&project, cx);
            g.restore_view_state(&state, cx);
            g
        })
    });
    restored.read_with(cx, |g, _| {
        assert_eq!(g.selected(), item);
        assert_eq!(g.scroll, scroll);
    });
    assert_eq!(selected_lane(&restored, cx), lane);

    // A lane's title; then stale and unknown values are ignored.
    press(cx, "home left");
    let state = graph.read_with(cx, |g, _| g.view_state());
    restored.update(cx, |g, cx| g.restore_view_state(&state, cx));
    assert_eq!(selected(&restored, cx), thread("smuggling"));
    let mut stale = toml::Table::new();
    stale.insert("event".into(), "no-such-event".into());
    stale.insert("thread".into(), "no-such-thread".into());
    stale.insert("scroll_x".into(), "far".into());
    restored.update(cx, |g, cx| g.restore_view_state(&stale, cx));
    assert_eq!(selected(&restored, cx), thread("smuggling"));
}

#[gpui::test]
fn the_view_follows_a_project_change(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut project = project(dir.path(), 0);
    let (graph, cx, events) = setup(cx, &project);
    press(cx, "right right down right");
    assert_eq!(selected(&graph, cx), event("teeth"));
    let before = events.borrow().len();

    // A new event in the thread: the selection stays where it was.
    let id = project.create_record::<Event>("Supper at the Lantern").unwrap();
    let mut supper = project.record::<Event>(&id).unwrap().clone();
    supper.time = Some(toml::from_str("at = \"1182-01-14T21:00\"").unwrap());
    supper.threads = vec![slug("smuggling")];
    project.save_record(supper.clone()).unwrap();
    let mut thread = project.record::<Thread>(&slug("smuggling")).unwrap().clone();
    thread.events.insert(2, id.clone());
    project.save_record(thread).unwrap();
    graph.update(cx, |g, cx| g.project_changed(&project, cx));
    assert_eq!(selected(&graph, cx), event("teeth"));
    assert_eq!(events.borrow().len(), before, "nothing new to tell the inspector");
    press(cx, "left");
    assert_eq!(selected(&graph, cx), Some(BinderRef::Event(id.clone())), "the new node is there");

    // The selected event leaves the thread: it's followed to the
    // Unthreaded lane.
    supper.threads.clear();
    project.save_record(supper).unwrap();
    graph.update(cx, |g, cx| g.project_changed(&project, cx));
    assert_eq!(selected(&graph, cx), Some(BinderRef::Event(id.clone())));
    assert_eq!(selected_lane(&graph, cx), None);
    assert_eq!(last_selected(&events), Some(BinderRef::Event(id.clone())), "its lane changed");

    // The selected event is deleted: the nearest node in its lane.
    press(cx, "up right");
    assert_eq!(selected(&graph, cx), event("teeth"));
    project.delete_record::<Event>(&slug("teeth")).unwrap();
    graph.update(cx, |g, cx| g.project_changed(&project, cx));
    assert_eq!(selected(&graph, cx), event("arrives"));
    assert_eq!(selected_lane(&graph, cx), Some(slug("smuggling")));
    assert_eq!(last_selected(&events), event("arrives"));
}

/// The screenshot sample (`crates/longhand-core/sample`): two threads, a shared
/// event, `leads_to` links, an undated event and a stale one.
#[gpui::test]
fn the_sample_project_lays_out(cx: &mut TestAppContext) {
    fn copy(from: &Path, to: &Path) {
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let target = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                fs::create_dir_all(&target).unwrap();
                copy(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), &target).unwrap();
            }
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let root = Project::create(dir.path().join("Harbour"), "Harbour").unwrap().root().to_path_buf();
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../longhand-core/sample"), &root);
    let project = Project::open(&root).unwrap();
    let (graph, cx, _events) = setup(cx, &project);
    graph.read_with(cx, |g, _| {
        let lanes: Vec<_> = g.model.graph.lanes.iter().map(|l| l.thread.as_ref().map(|t| t.to_string())).collect();
        assert_eq!(lanes, [Some("the-inheritance".to_owned()), Some("smuggling-ring".to_owned())]);
        assert_eq!(g.model.graph.nodes.len(), 9, "8 events, one in both threads");
        assert!(g.model.events[&slug("mara-arrives")].stale);
        assert_eq!(g.model.events[&slug("the-run-to-the-teeth")].date, None);
    });
}

mod scale;
mod scenes;
