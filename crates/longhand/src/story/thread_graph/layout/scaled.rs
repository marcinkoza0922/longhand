//! The graph to scale: each node's left edge at its event's start on the
//! [`Axis`], as wide as its span if that is wider than a node; undated
//! events after the dated ones, a column each. Nodes in a lane that would
//! overlap, or come closer than [`COL_GAP`], are stacked in sub-rows: each
//! goes in the first row it fits in, from the left. Edges are routed by
//! [`Router`].

use std::collections::{HashMap, HashSet};

use longhand_core::Slug;
use longhand_core::num::LossyFrom as _;

use super::ordinal::closest_pair;
use super::route::Router;
use super::{
    Axis, COL_GAP, Edge, EdgeKind, Graph, Inputs, Lane, NODE_H, NODE_W, Node, PAD_X, Rect, Spacing, UNDATED_GAP,
    columns, distinct_links, lane_height,
};

pub fn layout(inputs: &Inputs, scale: f64) -> Graph {
    let specs = &inputs.lanes;
    let (columns, dated_columns) = columns(specs, &inputs.story, inputs.dated);
    let axis = Axis::new(&inputs.sorted_spans(), scale, PAD_X, NODE_W);
    let undated_x0 = if dated_columns == 0 { PAD_X } else { axis.end + COL_GAP + UNDATED_GAP };
    let slot = |i: usize| undated_x0 + f32::lossy_from(i) * (NODE_W + COL_GAP);
    // Each column's x and width.
    let places: Vec<(f32, f32)> = (columns.iter().enumerate())
        .map(|(column, id)| match inputs.spans.get(id).filter(|_| column < dated_columns) {
            Some(&(start, end)) => (axis.x_of(f64::lossy_from(start)), axis.node_width((start, end), NODE_W)),
            None => (slot(column.saturating_sub(dated_columns)), NODE_W),
        })
        .collect();
    let column_of: HashMap<&Slug, usize> = columns.iter().enumerate().map(|(i, id)| (id, i)).collect();
    let mut graph = Graph {
        spacing: Spacing::Scale(axis.scale),
        columns: columns.clone(),
        dated_columns,
        undated_start: (dated_columns < columns.len()).then_some(undated_x0),
        ..Graph::default()
    };

    // Nodes, row by row within each lane.
    let mut node_of: HashMap<(usize, &Slug), usize> = HashMap::new();
    let mut top = 0.;
    for (l, spec) in specs.iter().enumerate() {
        let mut seen = HashSet::new();
        let mut members: Vec<(f32, f32, usize, &Slug)> = (spec.members.iter())
            .filter(|id| seen.insert(*id))
            .filter_map(|id| {
                let column = *column_of.get(id)?;
                let &(x, w) = places.get(column)?;
                Some((x, w, column, id))
            })
            .collect();
        members.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        // Each row's right end so far.
        let mut rows: Vec<f32> = Vec::new();
        let mut placed = Vec::new();
        for (x, w, column, id) in members {
            let row = match rows.iter().position(|&right| right + COL_GAP <= x) {
                Some(row) => row,
                None => {
                    rows.push(f32::MIN);
                    rows.len() - 1
                }
            };
            if let Some(right) = rows.get_mut(row) {
                *right = x + w;
            }
            placed.push((x, w, row, column, id));
        }
        let lane = Lane {
            thread: spec.thread.clone(),
            top,
            height: lane_height(rows.len()),
            rows: rows.len().max(1),
            nodes: Vec::new(),
        };
        top += lane.height;
        graph.lanes.push(lane);
        let mut nodes = Vec::new();
        for (x, w, row, column, id) in placed {
            let rect = Rect { x, y: graph.row_top(l, row), w, h: NODE_H };
            node_of.insert((l, id), graph.nodes.len());
            nodes.push(graph.nodes.len());
            let dated = column < dated_columns;
            graph.nodes.push(Node { event: id.clone(), lane: l, row, column, dated, rect });
        }
        // Left to right, then top to bottom: already sorted by x, and a
        // row's nodes don't share an x.
        let key = |n: &usize| graph.nodes.get(*n).map_or((f32::MAX, 0), |node| (node.rect.x, node.row));
        nodes.sort_by(|a, b| key(a).0.total_cmp(&key(b).0).then(key(a).1.cmp(&key(b).1)));
        if let Some(lane) = graph.lanes.get_mut(l) {
            lane.nodes = nodes;
        }
    }
    let right = graph.nodes.iter().map(|n| n.rect.right()).fold(PAD_X, f32::max);
    graph.width = right + PAD_X;
    graph.height = top;
    graph.axis = Some(axis);

    let mut edges = Vec::new();
    let mut router = Router::new(&graph);
    // Thread edges: consecutive members, in thread order (not Unthreaded).
    for (l, spec) in specs.iter().enumerate().filter(|(_, spec)| spec.thread.is_some()) {
        let mut seen = HashSet::new();
        let members: Vec<usize> =
            (spec.members.iter()).filter_map(|id| node_of.get(&(l, id)).copied()).filter(|n| seen.insert(*n)).collect();
        for pair in members.windows(2) {
            let &[from, to] = pair else { continue };
            edges.push(Edge { kind: EdgeKind::Thread, from, to, route: router.route(from, to, EdgeKind::Thread) });
        }
    }
    // The same event in several lanes: from each node to the next one down.
    let nodes_of = |id: &Slug| (0..specs.len()).filter_map(|l| node_of.get(&(l, id)).copied()).collect::<Vec<_>>();
    for id in &columns {
        for pair in nodes_of(id).windows(2) {
            let &[from, to] = pair else { continue };
            edges.push(Edge { kind: EdgeKind::Shared, from, to, route: router.route(from, to, EdgeKind::Shared) });
        }
    }
    // `leads_to`: between the closest pair of nodes of the two events.
    for (from, to) in distinct_links(&inputs.leads_to) {
        let Some((a, b)) = closest_pair(&graph, &nodes_of(from), &nodes_of(to)) else { continue };
        edges.push(Edge { kind: EdgeKind::LeadsTo, from: a, to: b, route: router.route(a, b, EdgeKind::LeadsTo) });
    }
    graph.edges = edges;
    graph
}
