//! Tests for the thread graph's layout.
use std::collections::BTreeMap;

use longhand_core::Slug;
use longhand_core::story::Calendars;
use longhand_core::story::timeline::Timeline;
use longhand_core::story::{Event, Thread};

use super::*;

fn slug(s: &str) -> Slug {
    Slug::new(s).unwrap()
}

/// An event from the body of its file (`id` and `title` are added).
fn event(id: &str, body: &str) -> (Slug, Event) {
    let text = format!("id = \"{id}\"\ntitle = \"{id}\"\n{body}");
    (slug(id), toml::from_str(&text).unwrap())
}

fn thread(id: &str, body: &str) -> (Slug, Thread) {
    let text = format!("id = \"{id}\"\ntitle = \"{id}\"\n{body}");
    (slug(id), toml::from_str(&text).unwrap())
}

/// Layout fixtures can specify each edge once. Complete the reciprocal
/// references in fixture order before passing the records to the graph.
fn linked(threads: Vec<(Slug, Thread)>, mut events: Vec<(Slug, Event)>) -> (BTreeMap<Slug, Thread>, BTreeMap<Slug, Event>) {
    let mut threads: BTreeMap<_, _> = threads.into_iter().collect();
    for (id, event) in &mut events {
        for (thread_id, thread) in &mut threads {
            if thread.events.contains(id) && !event.threads.contains(thread_id) {
                event.threads.push(thread_id.clone());
            } else if event.threads.contains(thread_id) && !thread.events.contains(id) {
                thread.events.push(id.clone());
            }
        }
    }
    (threads, events.into_iter().collect())
}

fn graph(threads: Vec<(Slug, Thread)>, events: Vec<(Slug, Event)>) -> Graph {
    let (threads, events) = linked(threads, events);
    let timeline = Timeline::build(&Calendars::default(), &events, &[], &[]);
    build(&threads, &events, &timeline)
}

/// Each lane as `thread: event event …`, left to right.
fn lanes_of(g: &Graph) -> Vec<String> {
    g.lanes
        .iter()
        .map(|lane| {
            let name = lane.thread.as_ref().map_or("-".to_owned(), |t| t.to_string());
            let nodes: Vec<String> = lane.nodes.iter().map(|&n| g.nodes[n].event.to_string()).collect();
            format!("{name}: {}", nodes.join(" "))
        })
        .collect()
}

/// Edges of a kind as `from>to` with the lanes, e.g. `a@0>b@1`.
fn edges_of(g: &Graph, kind: EdgeKind) -> Vec<String> {
    let name = |n: usize| format!("{}@{}", g.nodes[n].event, g.nodes[n].lane);
    g.edges.iter().filter(|e| e.kind == kind).map(|e| format!("{}>{}", name(e.from), name(e.to))).collect()
}

fn node<'g>(g: &'g Graph, event: &str, lane: usize) -> &'g Node {
    g.nodes.iter().find(|n| n.event.as_str() == event && n.lane == lane).unwrap()
}

/// The sample's shape: two threads sharing an event, leads_to links, an
/// undated member.
fn sample() -> Graph {
    graph(
        vec![
            thread("inheritance", "kind = \"main\"\nevents = [\"affair\", \"born\", \"arrives\", \"audience\"]"),
            thread("smuggling", "events = [\"borrows\"]"),
        ],
        vec![
            event("affair", "time = { at = \"1157-06\" }\nleads_to = [\"born\"]"),
            event("born", "time = { at = \"1158-11-02\" }"),
            event("arrives", "time = { at = \"1182-01-14\" }\nthreads = [\"smuggling\"]\nleads_to = [\"audience\"]"),
            event("audience", "time = { at = \"1182-01-16\" }"),
            event("borrows", "time = { at = \"1181\" }\nleads_to = [\"teeth\"]"),
            event("supper", "time = { at = \"1182-01-14T21:00\" }\nthreads = [\"smuggling\"]"),
            event("teeth", "threads = [\"smuggling\"]"),
        ],
    )
}

#[test]
fn columns_follow_story_order_across_lanes() {
    let g = sample();
    let columns: Vec<&str> = g.columns.iter().map(|c| c.as_str()).collect();
    assert_eq!(columns, ["affair", "born", "borrows", "arrives", "supper", "audience", "teeth"]);
    assert_eq!(g.dated_columns, 6);
    // One x per column, shared by the lanes.
    assert_eq!(node(&g, "arrives", 0).rect.x, node(&g, "arrives", 1).rect.x);
    for lane in &g.lanes {
        let xs: Vec<f32> = lane.nodes.iter().map(|&n| g.nodes[n].rect.x).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "left to right: {xs:?}");
    }
    assert!(node(&g, "borrows", 1).rect.x < node(&g, "arrives", 0).rect.x, "1181 is before 1182 in any lane");
    assert!(g.width >= node(&g, "teeth", 1).rect.right());
    assert_eq!(g.height, 2. * LANE_H);
}

#[test]
fn lanes_are_threads_main_first_with_members_in_each() {
    let g = sample();
    assert_eq!(lanes_of(&g), ["inheritance: affair born arrives audience", "smuggling: borrows arrives supper teeth"]);
    assert!(g.lanes[0].top < g.lanes[1].top);
    let (a, b) = (node(&g, "affair", 0), node(&g, "borrows", 1));
    assert!(a.rect.y >= g.lanes[0].top && a.rect.bottom() <= g.lanes[0].top + LANE_H, "inside its lane");
    assert!(b.rect.y >= g.lanes[1].top);

    // Kinds, then titles: an arc after a subplot, whatever the ids.
    let g = graph(
        vec![thread("a-arc", "kind = \"arc\""), thread("b-sub", ""), thread("c-main", "kind = \"main\"")],
        vec![event("e", "threads = [\"a-arc\", \"b-sub\", \"c-main\"]")],
    );
    assert_eq!(lanes_of(&g), ["c-main: e", "b-sub: e", "a-arc: e"]);
}

#[test]
fn an_event_in_several_threads_has_a_node_in_each_joined_by_a_line() {
    let g = sample();
    assert_eq!(edges_of(&g, EdgeKind::Shared), ["arrives@0>arrives@1"]);
    let shared = g.edges.iter().find(|e| e.kind == EdgeKind::Shared).unwrap();
    let (top, bottom) = (node(&g, "arrives", 0).rect, node(&g, "arrives", 1).rect);
    assert_eq!(shared.route, vec![pt(top.center_x(), top.bottom()), pt(bottom.center_x(), bottom.y)]);

    // Across a lane it isn't in: the line passes the empty column.
    let g = graph(
        vec![thread("a", "kind = \"main\""), thread("b", ""), thread("c", "kind = \"arc\"")],
        vec![event("x", "threads = [\"a\", \"c\"]"), event("y", "threads = [\"b\"]")],
    );
    assert_eq!(edges_of(&g, EdgeKind::Shared), ["x@0>x@2"]);
    assert_ne!(node(&g, "y", 1).column, node(&g, "x", 0).column);
}

#[test]
fn thread_edges_join_members_in_thread_order() {
    let g = sample();
    assert_eq!(
        edges_of(&g, EdgeKind::Thread),
        [
            "affair@0>born@0",
            "born@0>arrives@0",
            "arrives@0>audience@0",
            "borrows@1>arrives@1",
            "arrives@1>supper@1",
            "supper@1>teeth@1",
        ]
    );
    // In story order and next to each other: a straight line.
    assert!(g.edges.iter().filter(|e| e.kind == EdgeKind::Thread).all(|e| !e.is_routed()));

    // A thread that lists a later event first: the edge going back is
    // routed below the nodes, so it doesn't cross the one in between.
    let g = graph(
        vec![thread("t", "events = [\"c\", \"a\", \"b\"]")],
        vec![
            event("a", "time = { at = \"1\" }"),
            event("b", "time = { at = \"2\" }"),
            event("c", "time = { at = \"3\" }"),
        ],
    );
    assert_eq!(edges_of(&g, EdgeKind::Thread), ["c@0>a@0", "a@0>b@0"]);
    let back = &g.edges[0];
    assert!(back.is_routed());
    let below = node(&g, "a", 0).rect.bottom();
    assert!(back.route[1..back.route.len() - 1].iter().all(|p| p.y > below), "{:?}", back.route);
    assert!(!g.edges[1].is_routed());
}

#[test]
fn undated_members_come_after_the_dated_ones() {
    let g = sample();
    let teeth = node(&g, "teeth", 1);
    assert!(!teeth.dated);
    assert!(node(&g, "supper", 1).dated);
    assert_eq!(teeth.column, g.columns.len() - 1);
    let divider = g.undated_divider().unwrap();
    assert!(node(&g, "audience", 0).rect.right() < divider && divider < teeth.rect.x);

    // Only undated events: no divider.
    let g = graph(vec![thread("t", "")], vec![event("a", "threads = [\"t\"]"), event("b", "threads = [\"t\"]")]);
    assert_eq!(g.dated_columns, 0);
    assert_eq!(g.undated_divider(), None);
}

#[test]
fn leads_to_links_take_the_closest_nodes_and_route_between_nodes() {
    let g = sample();
    assert_eq!(edges_of(&g, EdgeKind::LeadsTo), ["affair@0>born@0", "arrives@0>audience@0", "borrows@1>teeth@1"]);
    // Within a lane: over the top of the nodes, arriving from above.
    let link = g.edges.iter().find(|e| e.kind == EdgeKind::LeadsTo).unwrap();
    let born = node(&g, "born", 0).rect;
    assert!(link.route[1].y < born.y);
    assert_eq!(link.route.last().unwrap().y, born.y);

    // Across lanes, several columns apart: through the gaps and the
    // channel between the lanes, never through a node.
    let g = graph(
        vec![thread("a", "kind = \"main\""), thread("b", "")],
        vec![
            event("x", "time = { at = \"1\" }\nthreads = [\"a\"]\nleads_to = [\"z\"]"),
            event("y", "time = { at = \"2\" }\nthreads = [\"a\", \"b\"]"),
            event("z", "time = { at = \"3\" }\nthreads = [\"b\"]"),
        ],
    );
    assert_eq!(edges_of(&g, EdgeKind::LeadsTo), ["x@0>z@1"]);
    let link = g.edges.iter().find(|e| e.kind == EdgeKind::LeadsTo).unwrap();
    assert_eq!(link.route.len(), 6);
    let (start, end) = (link.route[0], *link.route.last().unwrap());
    let (x, z) = (node(&g, "x", 0).rect, node(&g, "z", 1).rect);
    assert_eq!(start.x, x.right());
    assert!(start.y > x.center_y() && start.y < x.bottom(), "leaves below the middle, towards z");
    assert_eq!(end.x, z.x);
    assert!(end.y < z.center_y() && end.y > z.y, "arrives above the middle, from x");
    assert_eq!(link.route[2].y, LANE_H, "along the channel between the lanes");
    for segment in link.route.windows(2) {
        let bounds = Rect::around(segment);
        let bounds =
            Rect { x: bounds.x + 0.5, y: bounds.y + 0.5, w: (bounds.w - 1.).max(0.), h: (bounds.h - 1.).max(0.) };
        for n in &g.nodes {
            let inner = Rect { x: n.rect.x + 1., y: n.rect.y + 1., w: n.rect.w - 2., h: n.rect.h - 2. };
            assert!(!bounds.intersects(&inner), "{segment:?} crosses {}", n.event);
        }
    }

    // Unknown targets and links to itself are left out; a link to an event
    // with nodes in two lanes picks the one in the same lane.
    let g = graph(
        vec![thread("a", "kind = \"main\""), thread("b", "")],
        vec![
            event("x", "time = { at = \"1\" }\nthreads = [\"b\"]\nleads_to = [\"y\", \"x\", \"nowhere\"]"),
            event("y", "time = { at = \"2\" }\nthreads = [\"a\", \"b\"]"),
        ],
    );
    assert_eq!(edges_of(&g, EdgeKind::LeadsTo), ["x@1>y@1"]);
}

#[test]
fn overlapping_arcs_in_a_lane_get_different_levels() {
    let g = graph(
        vec![thread("t", "")],
        vec![
            event("a", "time = { at = \"1\" }\nthreads = [\"t\"]\nleads_to = [\"c\"]"),
            event("b", "time = { at = \"2\" }\nthreads = [\"t\"]\nleads_to = [\"d\"]"),
            event("c", "time = { at = \"3\" }\nthreads = [\"t\"]"),
            event("d", "time = { at = \"4\" }\nthreads = [\"t\"]"),
        ],
    );
    let ys: Vec<f32> = g.edges.iter().filter(|e| e.kind == EdgeKind::LeadsTo).map(|e| e.route[1].y).collect();
    assert_eq!(ys.len(), 2);
    assert_ne!(ys[0], ys[1]);
    let top = g.lanes[0].top;
    assert!(ys.iter().all(|&y| y > top && y < node(&g, "a", 0).rect.y), "inside the lane, above the nodes: {ys:?}");
}

#[test]
fn events_in_no_thread_get_an_unthreaded_lane_at_the_bottom() {
    let g = graph(
        vec![thread("t", "events = [\"a\"]")],
        vec![
            event("a", "time = { at = \"1\" }"),
            event("loose", "time = { at = \"2\" }"),
            event("other", "threads = [\"no-such-thread\"]"),
        ],
    );
    assert_eq!(lanes_of(&g), ["t: a", "-: loose other"]);
    assert!(edges_of(&g, EdgeKind::Thread).is_empty(), "the unthreaded events aren't joined");

    // None: no Unthreaded lane.
    assert_eq!(lanes_of(&sample()).len(), 2);
    // No threads at all: everything is unthreaded.
    let g = graph(vec![], vec![event("a", "")]);
    assert_eq!(lanes_of(&g), ["-: a"]);
    // Nothing: no lanes.
    let g = graph(vec![], vec![]);
    assert!(g.lanes.is_empty() && g.nodes.is_empty());
    assert_eq!(g.first_selection(), None);
}

#[test]
fn moves_go_along_lanes_and_to_the_nearest_node_in_the_next() {
    let g = sample();
    let n = |event: &str, lane: usize| Selection::Node(g.find(&slug(event), g.lanes[lane].thread.as_ref()).unwrap());
    assert_eq!(g.first_selection(), Some(n("affair", 0)));
    assert_eq!(g.step(n("affair", 0), Step::Right), n("born", 0));
    assert_eq!(g.step(n("audience", 0), Step::Right), n("audience", 0), "stays at the end");
    assert_eq!(g.step(n("affair", 0), Step::Left), Selection::Lane(0), "the lane's title");
    assert_eq!(g.step(Selection::Lane(0), Step::Right), n("affair", 0));
    assert_eq!(g.step(Selection::Lane(0), Step::Down), Selection::Lane(1));
    assert_eq!(g.step(Selection::Lane(0), Step::Up), Selection::Lane(0));
    assert_eq!(g.step(n("born", 0), Step::LaneEnd), n("audience", 0));
    assert_eq!(g.step(n("audience", 0), Step::LaneStart), n("affair", 0));

    // Down from born (column 1) to borrows (column 2) in the next lane; up
    // from supper (4) to arrives (3) and audience (5): the left one on a tie.
    assert_eq!(g.step(n("born", 0), Step::Down), n("borrows", 1));
    assert_eq!(g.step(n("supper", 1), Step::Up), n("arrives", 0));
    assert_eq!(g.step(n("teeth", 1), Step::Up), n("audience", 0));
    assert_eq!(g.step(n("teeth", 1), Step::Down), n("teeth", 1), "no lane below");
    assert_eq!(g.step(n("arrives", 0), Step::Down), n("arrives", 1), "the same event below");

    // A thread with no events: its title.
    let g = graph(vec![thread("a", "kind = \"main\""), thread("b", "")], vec![event("x", "threads = [\"a\"]")]);
    assert_eq!(g.step(Selection::Node(0), Step::Down), Selection::Lane(1));
    assert_eq!(g.step(Selection::Lane(1), Step::Right), Selection::Lane(1));
}

mod scaled;
