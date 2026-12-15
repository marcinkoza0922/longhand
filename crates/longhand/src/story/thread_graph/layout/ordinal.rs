//! The graph by order: one column per event, all the same width, so nodes
//! sit on a grid and every route runs only through the free space between
//! them — the gaps between columns (vertical runs), the padding above and
//! below a lane's nodes (arcs within a lane) and the channel between two
//! lanes (runs from lane to lane).

use std::collections::{HashMap, HashSet};

use longhand_core::Slug;
use longhand_core::num::LossyFrom as _;

use super::{
    COL_GAP, Edge, EdgeKind, Graph, LANE_H, Lane, LaneSpec, NODE_H, NODE_W, Node, PAD_X, Pt, Rect, Runs, Spacing,
    columns, distinct_links, level, pt,
};

/// How far the levels of arcs above or below a lane's nodes are from the
/// nodes, nearest first.
const ARC_LEVELS: [f32; 3] = [8., 13., 18.];
/// Offsets of the levels of runs in the channel between two lanes.
const CHANNEL_LEVELS: [f32; 5] = [0., -6., 6., -12., 12.];
/// How far above or below a node's middle a link to another lane leaves
/// or arrives.
const LINK_OFFSET: f32 = 8.;
/// How far from a node's centre an arc above or below it starts or ends,
/// so one leaving and one arriving don't overlap.
const ARC_INSET: f32 = 14.;

/// Lay out lanes of events by order. `story` is every event in story
/// order, the first `dated` of them dated; `leads_to` the causal links.
pub fn layout(specs: &[LaneSpec], story: &[Slug], dated: usize, leads_to: &[(Slug, Slug)]) -> Graph {
    let (columns, dated_columns) = columns(specs, story, dated);
    let column_of: HashMap<&Slug, usize> = columns.iter().enumerate().map(|(i, id)| (id, i)).collect();
    let mut graph = Graph { columns: columns.clone(), dated_columns, ..Graph::default() };
    graph.spacing = Spacing::Order;
    graph.undated_start = (dated_columns < columns.len()).then(|| graph.column_x(dated_columns));

    // Nodes.
    let mut node_of: HashMap<(usize, &Slug), usize> = HashMap::new();
    for (l, spec) in specs.iter().enumerate() {
        let top = f32::lossy_from(l) * LANE_H;
        // (column, node), to sort by column.
        let mut nodes = Vec::new();
        for id in &spec.members {
            // Every member has a column: they were all added above.
            let Some(&column) = column_of.get(id) else { continue };
            if node_of.contains_key(&(l, id)) {
                continue;
            }
            let rect = Rect { x: graph.column_x(column), y: top + (LANE_H - NODE_H) / 2., w: NODE_W, h: NODE_H };
            node_of.insert((l, id), graph.nodes.len());
            nodes.push((column, graph.nodes.len()));
            let dated = column < dated_columns;
            graph.nodes.push(Node { event: id.clone(), lane: l, row: 0, column, dated, rect });
        }
        nodes.sort_by_key(|&(column, _)| column);
        let nodes = nodes.into_iter().map(|(_, n)| n).collect();
        graph.lanes.push(Lane { thread: spec.thread.clone(), top, height: LANE_H, rows: 1, nodes });
    }
    graph.width = columns.len().checked_sub(1).map_or(2. * PAD_X, |last| graph.column_x(last) + NODE_W + PAD_X);
    graph.height = f32::lossy_from(specs.len()) * LANE_H;

    let mut tracks = Tracks::default();

    // Thread edges: consecutive members, in thread order. The Unthreaded
    // lane isn't a thread, so its events aren't joined.
    for (l, spec) in specs.iter().enumerate().filter(|(_, spec)| spec.thread.is_some()) {
        let members: Vec<usize> = spec.members.iter().filter_map(|id| node_of.get(&(l, id)).copied()).collect();
        let mut seen = HashSet::new();
        let members: Vec<usize> = members.into_iter().filter(|n| seen.insert(*n)).collect();
        let lane_nodes = graph.lanes.get(l).map_or(&[][..], |lane| &lane.nodes);
        for pair in members.windows(2) {
            let &[from, to] = pair else { continue };
            let (Some(a), Some(b)) = (graph.nodes.get(from), graph.nodes.get(to)) else { continue };
            let between = lane_nodes.iter().filter_map(|&n| graph.nodes.get(n)).any(|node| {
                let c = node.column;
                c > a.column.min(b.column) && c < a.column.max(b.column)
            });
            let route = if b.column > a.column && !between {
                vec![pt(a.rect.right(), a.rect.center_y()), pt(b.rect.x, b.rect.center_y())]
            } else {
                arc(a, b, Side::Below, &mut tracks)
            };
            graph.edges.push(Edge { kind: EdgeKind::Thread, from, to, route });
        }
    }

    // The same event in several lanes: a line from each node to the next
    // one down.
    for id in &columns {
        let nodes: Vec<usize> = (0..specs.len()).filter_map(|l| node_of.get(&(l, id)).copied()).collect();
        for pair in nodes.windows(2) {
            let &[from, to] = pair else { continue };
            let (Some(a), Some(b)) = (graph.nodes.get(from), graph.nodes.get(to)) else { continue };
            let route = vec![pt(a.rect.center_x(), a.rect.bottom()), pt(b.rect.center_x(), b.rect.y)];
            graph.edges.push(Edge { kind: EdgeKind::Shared, from, to, route });
        }
    }

    // `leads_to`: between the closest pair of nodes of the two events.
    for (from, to) in distinct_links(leads_to) {
        let nodes_of = |id: &Slug| (0..specs.len()).filter_map(|l| node_of.get(&(l, id)).copied()).collect::<Vec<_>>();
        let Some((a, b)) = closest_pair(&graph, &nodes_of(from), &nodes_of(to)) else { continue };
        let (Some(na), Some(nb)) = (graph.nodes.get(a), graph.nodes.get(b)) else { continue };
        let route = link_route(na, nb, &mut tracks);
        graph.edges.push(Edge { kind: EdgeKind::LeadsTo, from: a, to: b, route });
    }
    graph
}

/// The pair of a source's and a target's nodes in the closest lanes (the
/// upper one on a tie).
pub(super) fn closest_pair(graph: &Graph, sources: &[usize], targets: &[usize]) -> Option<(usize, usize)> {
    let lane = |n: usize| graph.nodes.get(n).map_or(usize::MAX, |node| node.lane);
    sources
        .iter()
        .flat_map(|&a| targets.iter().map(move |&b| (a, b)))
        .min_by_key(|&(a, b)| (lane(a).abs_diff(lane(b)), lane(a)))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Side {
    Above,
    Below,
}

/// Which runs already use each level of each track (a lane's space above
/// or below its nodes, or the channel under a lane), so overlapping runs
/// get different levels.
#[derive(Default)]
struct Tracks {
    used: HashMap<(usize, Side), Runs>,
    channels: HashMap<usize, Runs>,
}

/// A route from `a` to `b` in the same lane, through the space above or
/// below the lane's nodes.
fn arc(a: &Node, b: &Node, side: Side, tracks: &mut Tracks) -> Vec<Pt> {
    let dir = if b.column >= a.column { 1. } else { -1. };
    let (x0, x1) = (a.rect.center_x() + dir * ARC_INSET, b.rect.center_x() - dir * ARC_INSET);
    let used = tracks.used.entry((a.lane, side)).or_default();
    let offset = level(used, x0, x1, &ARC_LEVELS);
    let (edge_a, edge_b, y) = match side {
        Side::Above => (a.rect.y, b.rect.y, a.rect.y - offset),
        Side::Below => (a.rect.bottom(), b.rect.bottom(), a.rect.bottom() + offset),
    };
    vec![pt(x0, edge_a), pt(x0, y), pt(x1, y), pt(x1, edge_b)]
}

/// The route of a `leads_to` link from node `na` to node `nb`.
fn link_route(na: &Node, nb: &Node, tracks: &mut Tracks) -> Vec<Pt> {
    if na.lane == nb.lane {
        return arc(na, nb, Side::Above, tracks);
    }
    let forward = nb.column > na.column;
    // Off the nodes' middles, towards each other, so the link doesn't
    // meet a thread edge at the node.
    let towards = if nb.lane > na.lane { LINK_OFFSET } else { -LINK_OFFSET };
    let (ya, yb) = (na.rect.center_y() + towards, nb.rect.center_y() - towards);
    let (start, end) = if forward {
        (pt(na.rect.right(), ya), pt(nb.rect.x, yb))
    } else {
        (pt(na.rect.x, ya), pt(nb.rect.right(), yb))
    };
    if na.column.abs_diff(nb.column) == 1 {
        // Adjacent columns: straight down (or up) the gap between them.
        let x = (start.x + end.x) / 2.;
        return vec![start, pt(x, start.y), pt(x, end.y), end];
    }
    // Out into the gap beside the source, along the channel between its
    // lane and the next one towards the target, and down (or up) the gap
    // beside the target.
    let half = COL_GAP / 2.;
    let (xa, xb) = if forward { (start.x + half, end.x - half) } else { (start.x - half, end.x + half) };
    let channel = if nb.lane > na.lane { na.lane + 1 } else { na.lane };
    let used = tracks.channels.entry(channel).or_default();
    let y = f32::lossy_from(channel) * LANE_H + level(used, xa, xb, &CHANNEL_LEVELS);
    vec![start, pt(xa, start.y), pt(xa, y), pt(xb, y), pt(xb, end.y), end]
}
