//! Routing edges to scale, where nodes don't sit on a grid. The graph is a
//! stack of **rows** (every lane's sub-rows, top to bottom) with a free
//! **channel** above each row and below the last. A route leaves its node
//! from the bottom (or the top, towards a row above), runs along the
//! channel next to it, crosses the rows in between where none of them has
//! a node, and runs along the channel next to the other node into it.
//! Between two nodes side by side in a row, or straight down when nothing
//! is in the way, it is a straight line.

use std::collections::HashMap;
use std::ops::Range;

use super::{EdgeKind, Graph, NODE_H, NODE_W, PAD_X, Pt, Runs, level, pt};

/// Offsets from a channel's middle of the levels runs along it take.
const LEVELS: [f32; 5] = [0., -5., 5., -9., 9.];
/// How far from a node's middle (or from the middle of its end nearest the
/// other node, for a wide one) a route leaves or arrives.
const INSET: f32 = 14.;
/// The least space between a node and a route crossing its row.
const CLEAR: f32 = 8.;
/// The least space between two routes crossing the same rows.
const CROSSING_SPACE: f32 = 6.;

/// A row of nodes: its top and bottom, and its nodes' x extents.
struct Row {
    top: f32,
    bottom: f32,
    spans: Vec<(f32, f32)>,
}

pub(super) struct Router<'g> {
    graph: &'g Graph,
    /// Each lane's first row.
    base: Vec<usize>,
    rows: Vec<Row>,
    /// Runs along each channel (by the row it is above).
    channels: HashMap<usize, Runs>,
    /// Routes crossing rows so far: (x, top, bottom).
    crossings: Vec<(f32, f32, f32)>,
}

impl<'g> Router<'g> {
    pub(super) fn new(graph: &'g Graph) -> Self {
        let mut base = Vec::new();
        let mut rows = Vec::new();
        for (l, lane) in graph.lanes.iter().enumerate() {
            base.push(rows.len());
            for row in 0..lane.rows {
                let top = graph.row_top(l, row);
                let spans = (lane.nodes.iter())
                    .filter_map(|&n| graph.nodes.get(n))
                    .filter(|node| node.row == row)
                    .map(|node| (node.rect.x, node.rect.right()))
                    .collect();
                rows.push(Row { top, bottom: top + NODE_H, spans });
            }
        }
        Self { graph, base, rows, channels: HashMap::new(), crossings: Vec::new() }
    }

    /// The row a node is in.
    fn row_of(&self, n: usize) -> usize {
        let Some(node) = self.graph.nodes.get(n) else { return 0 };
        self.base.get(node.lane).copied().unwrap_or(0) + node.row
    }

    /// The middle of the channel above row `k` (below the last row for
    /// `k == rows`).
    fn channel_y(&self, k: usize) -> f32 {
        let above = k.checked_sub(1).and_then(|k| self.rows.get(k)).map_or(0., |row| row.bottom);
        let below = self.rows.get(k).map_or(self.graph.height, |row| row.top);
        (above + below) / 2.
    }

    /// Whether a row has a node reaching into `x0..x1`.
    fn blocked(&self, row: usize, x0: f32, x1: f32) -> bool {
        self.rows.get(row).is_some_and(|row| row.spans.iter().any(|&(a, b)| a < x1 && x0 < b))
    }

    /// The route from node `a` to node `b`.
    pub(super) fn route(&mut self, a: usize, b: usize, kind: EdgeKind) -> Vec<Pt> {
        let (Some(na), Some(nb)) = (self.graph.nodes.get(a), self.graph.nodes.get(b)) else { return Vec::new() };
        let (ra, rb) = (self.row_of(a), self.row_of(b));
        let (a_rect, b_rect) = (na.rect, nb.rect);

        // Side by side in a row, with nothing in between.
        if ra == rb && kind == EdgeKind::Thread && b_rect.x >= a_rect.right() {
            let blocked = self.blocked(ra, a_rect.right() + 0.5, b_rect.x - 0.5);
            if !blocked {
                return vec![pt(a_rect.right(), a_rect.center_y()), pt(b_rect.x, b_rect.center_y())];
            }
        }

        // Where the route leaves `a` and arrives at `b`.
        let (xa, xb) = if kind == EdgeKind::Shared {
            (a_rect.center_x(), b_rect.center_x())
        } else if b_rect.center_x() >= a_rect.center_x() {
            (a_rect.right().min(a_rect.x + NODE_W) - NODE_W / 2. + INSET, b_rect.x + NODE_W / 2. - INSET)
        } else {
            (a_rect.x.max(a_rect.right() - NODE_W) + NODE_W / 2. - INSET, b_rect.right() - NODE_W / 2. + INSET)
        };
        let xa = xa.clamp(a_rect.x + 1., a_rect.right() - 1.);
        let xb = xb.clamp(b_rect.x + 1., b_rect.right() - 1.);
        // The channels next to each node it runs along, and the y it
        // leaves and arrives at.
        let (ka, kb, ya, yb) = if rb > ra {
            (ra + 1, rb, a_rect.bottom(), b_rect.y)
        } else if rb < ra {
            (ra, rb + 1, a_rect.y, b_rect.bottom())
        } else if kind == EdgeKind::LeadsTo {
            (ra, ra, a_rect.y, b_rect.y)
        } else {
            (ra + 1, ra + 1, a_rect.bottom(), b_rect.bottom())
        };
        let between = if ka <= kb { ka..kb } else { kb..ka };

        // Straight down (or up) when nothing is in the way.
        if (xa - xb).abs() < 0.5 && ra != rb && !between.clone().any(|row| self.blocked(row, xa - 1., xa + 1.)) {
            return vec![pt(xa, ya), pt(xb, yb)];
        }
        let route = if ka == kb {
            let y = self.channel_y(ka) + self.level(ka, xa, xb);
            vec![pt(xa, ya), pt(xa, y), pt(xb, y), pt(xb, yb)]
        } else {
            let (y0, y1) = (self.channel_y(ka), self.channel_y(kb));
            let xc = self.crossing(between, xa, xb, y0, y1);
            let ya_run = y0 + self.level(ka, xa, xc);
            let yb_run = y1 + self.level(kb, xc, xb);
            self.crossings.push((xc, ya_run.min(yb_run), ya_run.max(yb_run)));
            vec![pt(xa, ya), pt(xa, ya_run), pt(xc, ya_run), pt(xc, yb_run), pt(xb, yb_run), pt(xb, yb)]
        };
        simplify(route)
    }

    /// The level offset for a run along channel `k` from `x0` to `x1`.
    fn level(&mut self, k: usize, x0: f32, x1: f32) -> f32 {
        level(self.channels.entry(k).or_default(), x0, x1, &LEVELS)
    }

    /// An x at which a route can cross `rows` (from y `y0` to `y1`)
    /// without meeting a node or another crossing: the nearest one to the
    /// middle of `xa` and `xb`.
    fn crossing(&self, rows: Range<usize>, xa: f32, xb: f32, y0: f32, y1: f32) -> f32 {
        let (top, bottom) = (y0.min(y1), y0.max(y1));
        let mut blocked: Vec<(f32, f32)> = (self.rows.get(rows).unwrap_or(&[]).iter())
            .flat_map(|row| row.spans.iter().map(|&(a, b)| (a - CLEAR, b + CLEAR)))
            .collect();
        blocked.extend(
            (self.crossings.iter())
                .filter(|&&(_, t, b)| t < bottom && top < b)
                .map(|&(x, _, _)| (x - CROSSING_SPACE, x + CROSSING_SPACE)),
        );
        blocked.sort_by(|a, b| a.0.total_cmp(&b.0));
        let middle = (xa + xb) / 2.;
        let mut best: Option<f32> = None;
        let mut consider = |from: f32, to: f32| {
            if to - from < 1. {
                return;
            }
            let x = middle.clamp(from + 0.5, to - 0.5);
            if best.is_none_or(|b| (x - middle).abs() < (b - middle).abs()) {
                best = Some(x);
            }
        };
        let mut free_from = 0.;
        for (a, b) in blocked {
            if a > free_from {
                consider(free_from, a);
            }
            free_from = f32::max(free_from, b);
        }
        consider(free_from, self.graph.width.max(free_from + PAD_X));
        best.unwrap_or(self.graph.width)
    }
}

/// A route without repeated points or points in the middle of a straight
/// run.
fn simplify(route: Vec<Pt>) -> Vec<Pt> {
    let mut out: Vec<Pt> = Vec::with_capacity(route.len());
    for p in route {
        if out.last().is_some_and(|last| (last.x - p.x).abs() < 0.01 && (last.y - p.y).abs() < 0.01) {
            continue;
        }
        if let [.., a, b] = out.as_slice() {
            let same_x = (a.x - b.x).abs() < 0.01 && (b.x - p.x).abs() < 0.01;
            let same_y = (a.y - b.y).abs() < 0.01 && (b.y - p.y).abs() < 0.01;
            if same_x || same_y {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}
