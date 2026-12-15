//! Tests for the thread graph's layout to scale.
use std::collections::BTreeMap;

use longhand_core::story::Calendars;
use longhand_core::story::time::TimeRef;
use longhand_core::story::timeline::Timeline;

use super::*;

const HOUR: f64 = 3600.;
const DAY: f64 = 86_400.;

/// The graph to scale, at `scale` pixels per second, and its timeline.
fn scaled(threads: Vec<(Slug, Thread)>, events: Vec<(Slug, Event)>, scale: f64) -> (Graph, Timeline) {
    let threads: BTreeMap<Slug, Thread> = threads.into_iter().collect();
    let events: BTreeMap<Slug, Event> = events.into_iter().collect();
    let timeline = Timeline::build(&Calendars::default(), &events, &[], &[]);
    (Inputs::new(&threads, &events, &timeline).layout(Spacing::Scale(scale)), timeline)
}

fn start(timeline: &Timeline, id: &str) -> f64 {
    longhand_core::num::LossyFrom::lossy_from(timeline.span(&TimeRef::Event(slug(id))).unwrap().start)
}

/// No edge runs through a node.
fn assert_no_crossings(g: &Graph) {
    for edge in &g.edges {
        for segment in edge.route.windows(2) {
            let bounds = Rect::around(segment);
            let bounds =
                Rect { x: bounds.x + 0.5, y: bounds.y + 0.5, w: (bounds.w - 1.).max(0.), h: (bounds.h - 1.).max(0.) };
            for n in &g.nodes {
                let inner = Rect { x: n.rect.x + 1., y: n.rect.y + 1., w: n.rect.w - 2., h: n.rect.h - 2. };
                assert!(!bounds.intersects(&inner), "{:?} {segment:?} crosses {}", edge.kind, n.event);
            }
        }
        // Orthogonal.
        assert!(edge.route.windows(2).all(|s| (s[0].x - s[1].x).abs() < 0.01 || (s[0].y - s[1].y).abs() < 0.01), "{:?}", edge.route);
    }
}

/// One thread with events an hour apart, then one a day later: crowded at
/// 100 px an hour.
fn crowded() -> (Graph, Timeline) {
    scaled(
        vec![thread("t", "kind = \"main\"\nevents = [\"a\", \"b\", \"c\", \"d\"]"), thread("u", "")],
        vec![
            event("a", "time = { at = \"1182-01-14T10:00\" }\nleads_to = [\"d\"]"),
            event("b", "time = { at = \"1182-01-14T11:00\" }"),
            event("c", "time = { at = \"1182-01-14T12:00\" }\nthreads = [\"u\"]"),
            event("d", "time = { at = \"1182-01-15T10:00\" }"),
            event("e", "time = { at = \"1182-01-14T13:00\" }\nthreads = [\"u\"]\nleads_to = [\"b\"]"),
        ],
        100. / HOUR,
    )
}

#[test]
fn a_node_starts_at_its_events_start() {
    let (g, timeline) = crowded();
    assert!(matches!(g.spacing, Spacing::Scale(_)));
    let axis = g.axis.as_ref().unwrap();
    for id in ["a", "b", "c", "d"] {
        assert_eq!(node(&g, id, 0).rect.x, axis.x_of(start(&timeline, id)), "{id}");
    }
    let (a, b) = (node(&g, "a", 0).rect.x, node(&g, "b", 0).rect.x);
    assert!((b - a - 100.).abs() < 0.01, "an hour is 100 px: {a} {b}");
    // The same event in two lanes, at the same x.
    assert_eq!(node(&g, "c", 0).rect.x, node(&g, "c", 1).rect.x);
}

#[test]
fn crowded_nodes_stack_in_sub_rows() {
    let (g, _) = crowded();
    let rows: Vec<usize> = ["a", "b", "c", "d"].iter().map(|id| node(&g, id, 0).row).collect();
    assert_eq!(rows, [0, 1, 2, 0]);
    assert_eq!(g.lanes[0].rows, 3);
    assert!(g.lanes[0].height > LANE_H);
    assert_eq!(g.lanes[1].top, g.lanes[0].bottom());
    assert_eq!(g.lanes[1].rows, 2, "c and e are an hour apart, 100 px: not enough room");
    // Nodes in a row keep the usual gap; rows don't overlap.
    for lane in 0..g.lanes.len() {
        let mut nodes: Vec<&Node> = g.nodes.iter().filter(|n| n.lane == lane).collect();
        nodes.sort_by(|a, b| (a.row, a.rect.x).partial_cmp(&(b.row, b.rect.x)).unwrap());
        for pair in nodes.windows(2) {
            if pair[0].row == pair[1].row {
                assert!(pair[1].rect.x >= pair[0].rect.right() + COL_GAP);
            } else {
                assert!(pair[1].rect.y >= pair[0].rect.bottom() + ROW_GAP);
            }
        }
    }
    // Left to right in the lane: by start, then row.
    assert_eq!(lanes_of(&g)[0], "t: a b c d");
    assert_no_crossings(&g);
}

#[test]
fn a_fuzzy_time_is_a_bar_as_long_as_it_lasts() {
    let (g, _) = scaled(
        vec![thread("t", "")],
        vec![
            event("month", "time = { at = \"1182-03\" }\nthreads = [\"t\"]"),
            event("later", "time = { at = \"1182-03-10\" }\nthreads = [\"t\"]"),
        ],
        100. / DAY,
    );
    let month = node(&g, "month", 0);
    assert!((month.rect.w - 3100.).abs() < 0.5, "March is 31 days: {}", month.rect.w);
    // An event during it can't share its row.
    assert_eq!(node(&g, "later", 0).row, 1);
    assert_no_crossings(&g);
}

#[test]
fn a_long_gap_is_a_break_on_the_axis() {
    let (g, timeline) = scaled(
        vec![thread("t", "events = [\"prologue\", \"one\", \"two\"]")],
        vec![
            event("prologue", "time = { at = \"1157-06-01\" }"),
            event("one", "time = { at = \"1182-01-14\" }"),
            event("two", "time = { at = \"1182-01-15\" }"),
        ],
        300. / DAY,
    );
    let axis = g.axis.as_ref().unwrap();
    assert_eq!(axis.breaks.len(), 1);
    let (prologue, one) = (node(&g, "prologue", 0).rect, node(&g, "one", 0).rect);
    assert_eq!(one.x - prologue.right(), axis::BREAK_W);
    let span = |id: &str| timeline.span(&TimeRef::Event(slug(id))).unwrap();
    assert_eq!((axis.breaks[0].from, axis.breaks[0].to), (span("prologue").end, span("one").start));
    // The thread runs straight on across the break.
    let edge = g.edges.iter().find(|e| e.kind == EdgeKind::Thread).unwrap();
    assert!(!edge.is_routed());
    // Each date is a whole day, 300 px: the prologue, the break, the day
    // from one to two and two itself, and the padding.
    assert_eq!(g.width, PAD_X + 300. + axis::BREAK_W + 300. + 300. + PAD_X);
}

#[test]
fn undated_events_come_after_the_dated_ones_a_column_each() {
    let (g, _) = crowded();
    assert_eq!(g.undated_divider(), None);
    let (g, _) = scaled(
        vec![thread("t", "")],
        vec![
            event("a", "time = { at = \"1182\" }\nthreads = [\"t\"]"),
            event("x", "threads = [\"t\"]"),
            event("y", "threads = [\"t\"]"),
        ],
        1e-6,
    );
    let (a, x, y) = (node(&g, "a", 0).rect, node(&g, "x", 0).rect, node(&g, "y", 0).rect);
    let divider = g.undated_divider().unwrap();
    assert!(a.right() < divider && divider < x.x);
    assert_eq!(y.x - x.x, NODE_W + COL_GAP);
    assert_eq!(node(&g, "y", 0).row, 0);
}

#[test]
fn edges_go_round_nodes_in_the_way() {
    // x is in lanes a and c; y, at the same time, sits between them in b,
    // so x's shared line can't go straight down.
    let (g, _) = scaled(
        vec![thread("a", "kind = \"main\""), thread("b", ""), thread("c", "kind = \"arc\"")],
        vec![
            event("x", "time = { at = \"1182-01-14\" }\nthreads = [\"a\", \"c\"]\nleads_to = [\"z\"]"),
            event("y", "time = { at = \"1182-01-14\" }\nthreads = [\"b\"]"),
            event("z", "time = { at = \"1182-01-20\" }\nthreads = [\"c\"]"),
        ],
        100. / DAY,
    );
    let shared = g.edges.iter().find(|e| e.kind == EdgeKind::Shared).unwrap();
    assert!(shared.is_routed());
    assert_no_crossings(&g);

    // Nothing in the way: straight down.
    let (g, _) = crowded();
    let shared = g.edges.iter().find(|e| e.kind == EdgeKind::Shared).unwrap();
    assert_eq!(shared.route.len(), 2);
    assert_eq!(shared.route[0].x, shared.route[1].x);
}

#[test]
fn moves_go_through_sub_rows() {
    let (g, _) = crowded();
    let n = |event: &str, lane: usize| Selection::Node(g.find(&slug(event), g.lanes[lane].thread.as_ref()).unwrap());
    assert_eq!(g.step(n("a", 0), Step::Right), n("b", 0), "by start, whatever the row");
    assert_eq!(g.step(n("a", 0), Step::Down), n("b", 0), "the row below, in the same lane");
    assert_eq!(g.step(n("b", 0), Step::Down), n("c", 0));
    assert_eq!(g.step(n("c", 0), Step::Down), n("c", 1), "then the next lane");
    assert_eq!(g.step(n("c", 1), Step::Up), n("c", 0), "the lane's last row");
    assert_eq!(g.step(n("d", 0), Step::Down), n("b", 0), "the nearest by x");
}

#[test]
fn the_sample_lays_out_at_any_zoom_without_crossings() {
    let scales = [axis::MIN_SCALE, 1e-7, 1e-5, 1e-3, 0.01, axis::MAX_SCALE];
    for scale in scales {
        let threads: BTreeMap<Slug, Thread> = [
            thread("inheritance", "kind = \"main\"\nevents = [\"affair\", \"born\", \"arrives\", \"audience\"]"),
            thread("smuggling", "events = [\"borrows\"]"),
        ]
        .into_iter()
        .collect();
        let events: BTreeMap<Slug, Event> = [
            event("affair", "time = { at = \"1157-06\" }\nleads_to = [\"born\"]"),
            event("born", "time = { at = \"1158-11-02\" }"),
            event("arrives", "time = { at = \"1182-01-14\" }\nthreads = [\"smuggling\"]\nleads_to = [\"audience\"]"),
            event("audience", "time = { at = \"1182-01-16\" }"),
            event("borrows", "time = { at = \"1181\" }\nleads_to = [\"teeth\"]"),
            event("supper", "time = { at = \"1182-01-14T21:00\" }\nthreads = [\"smuggling\"]"),
            event("teeth", "threads = [\"smuggling\"]"),
        ]
        .into_iter()
        .collect();
        let timeline = Timeline::build(&Calendars::default(), &events, &[], &[]);
        let inputs = Inputs::new(&threads, &events, &timeline);
        let scale = axis::clamp(&inputs.sorted_spans(), scale, PAD_X, NODE_W);
        let g = inputs.layout(Spacing::Scale(scale));
        assert_eq!(g.nodes.len(), 8, "at {scale}");
        assert_no_crossings(&g);
        assert!(g.width <= axis::MAX_WIDTH + 1000., "at {scale}: {}", g.width);
        assert!(g.nodes.iter().all(|n| n.rect.right() <= g.width && n.rect.bottom() <= g.height));
    }
}
