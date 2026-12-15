//! Painting under the thread graph's nodes: the lanes' bands, the axis's
//! tick lines and breaks (to scale), the divider before the undated
//! events, and the edges as orthogonal routes with rounded corners and
//! arrowheads.

use gpui_kit::*;

use super::layout::axis::BREAK_W;
use super::layout::{Edge, EdgeKind, Graph, Pt, Rect};
use super::{Colors, GUTTER_W, HEADER_H};

/// Paint the lanes' bands, the tick lines at `ticks` (content x) and the
/// breaks, the divider before the undated events and the edges, under the
/// nodes.
#[expect(clippy::too_many_arguments, reason = "a paint helper: what to paint, where, and the window")]
pub(super) fn paint_graph(
    graph: &Graph,
    bounds: Bounds<Pixels>,
    scroll: Pt,
    lane_colors: &[Hsla],
    ticks: &[f32],
    selected: Option<usize>,
    c: Colors,
    window: &mut Window,
) {
    let area = Bounds::from_corners(
        point(bounds.origin.x + px(GUTTER_W), bounds.origin.y + px(HEADER_H)),
        bounds.bottom_right(),
    );
    let origin = point(area.origin.x - px(scroll.x), area.origin.y - px(scroll.y));
    let at = |p: Pt| point(origin.x + px(p.x), origin.y + px(p.y));
    let visible = Rect { x: scroll.x, y: scroll.y, w: f32::from(area.size.width), h: f32::from(area.size.height) };
    window.with_content_mask(Some(ContentMask { bounds: area }), |window| {
        let lane_color = |l: usize| lane_colors.get(l).copied().unwrap_or(c.muted);
        for (l, lane) in graph.lanes.iter().enumerate() {
            let top = origin.y + px(lane.top);
            let band = Bounds::new(point(area.origin.x, top), size(area.size.width, px(lane.height)));
            window.paint_quad(fill(band, lane_color(l).opacity(0.05)));
            let line = Bounds::new(point(area.origin.x, top + px(lane.height - 1.)), size(area.size.width, px(1.)));
            window.paint_quad(fill(line, c.border));
        }
        let bottom = origin.y + px(graph.height);
        for &x in ticks {
            let line = Bounds::new(point(origin.x + px(x), area.origin.y), size(px(1.), bottom - area.origin.y));
            window.paint_quad(fill(line, c.border.opacity(0.5)));
        }
        for b in graph.axis.iter().flat_map(|axis| &axis.breaks) {
            if b.x + BREAK_W < visible.x || b.x > visible.x + visible.w {
                continue;
            }
            // The break hides what's under it, with two slanted lines.
            let left = origin.x + px(b.x);
            let band = Bounds::new(point(left, area.origin.y), size(px(BREAK_W), bottom - area.origin.y));
            window.paint_quad(fill(band, c.background));
            let middle = b.x + BREAK_W / 2.;
            for dx in [-4., 4.] {
                let mut path = PathBuilder::stroke(px(1.));
                path.move_to(point(origin.x + px(middle + dx - 5.), bottom));
                path.line_to(point(origin.x + px(middle + dx + 5.), area.origin.y));
                if let Ok(path) = path.build() {
                    window.paint_path(path, c.muted.opacity(0.6));
                }
            }
        }
        if let Some(x) = graph.undated_divider() {
            let mut path = PathBuilder::stroke(px(1.)).dash_array(&[px(4.), px(4.)]);
            path.move_to(point(origin.x + px(x), area.origin.y));
            path.line_to(point(origin.x + px(x), origin.y + px(graph.height)));
            if let Ok(path) = path.build() {
                window.paint_path(path, c.muted.opacity(0.6));
            }
        }
        // Thread edges first, then the shared-event lines, then the links on
        // top; the selected node's own edges last.
        let touches = |edge: &Edge| selected.is_some_and(|n| edge.from == n || edge.to == n);
        let mut order: Vec<&Edge> = graph.edges.iter().collect();
        order.sort_by_key(|edge| (touches(edge), edge.kind != EdgeKind::Thread, edge.kind == EdgeKind::LeadsTo));
        for edge in order {
            if !Rect::around(&edge.route).intersects(&Rect {
                x: visible.x - 2.,
                y: visible.y - 2.,
                w: visible.w + 4.,
                h: visible.h + 4.,
            }) {
                continue;
            }
            let highlight = touches(edge);
            let (color, width, dashed, arrow) = match edge.kind {
                EdgeKind::Thread => {
                    let lane = graph.nodes.get(edge.from).map_or(usize::MAX, |node| node.lane);
                    (lane_color(lane), 2., false, edge.is_routed())
                }
                EdgeKind::Shared => (if highlight { c.ring } else { c.muted }, 1., false, false),
                EdgeKind::LeadsTo => (
                    if highlight { c.ring } else { c.foreground.opacity(0.6) },
                    if highlight { 1.5 } else { 1.2 },
                    true,
                    true,
                ),
            };
            paint_route(&edge.route, at, width, dashed, color, window);
            if arrow {
                paint_arrowhead(&edge.route, at, color, window);
            }
        }
    });
}

/// An orthogonal route with rounded corners.
fn paint_route(
    route: &[Pt],
    at: impl Fn(Pt) -> Point<Pixels>,
    width: f32,
    dashed: bool,
    color: Hsla,
    window: &mut Window,
) {
    const RADIUS: f32 = 6.;
    let (Some(&first), Some(&last)) = (route.first(), route.last()) else { return };
    let mut path = PathBuilder::stroke(px(width));
    if dashed {
        path = path.dash_array(&[px(5.), px(3.)]);
    }
    path.move_to(at(first));
    for w in route.windows(3) {
        let &[prev, corner, next] = w else { continue };
        let r = RADIUS.min(distance(prev, corner) / 2.).min(distance(corner, next) / 2.);
        path.line_to(at(toward(corner, prev, r)));
        path.curve_to(at(toward(corner, next, r)), at(corner));
    }
    path.line_to(at(last));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// An arrowhead at the end of a route, pointing along its last segment.
fn paint_arrowhead(route: &[Pt], at: impl Fn(Pt) -> Point<Pixels>, color: Hsla, window: &mut Window) {
    const LENGTH: f32 = 7.;
    const HALF_WIDTH: f32 = 3.5;
    let [.., prev, tip] = route else { return };
    let len = distance(*prev, *tip);
    if len == 0. {
        return;
    }
    let (dx, dy) = ((tip.x - prev.x) / len, (tip.y - prev.y) / len);
    let base = Pt { x: tip.x - dx * LENGTH, y: tip.y - dy * LENGTH };
    let mut path = PathBuilder::fill();
    path.add_polygon(
        &[
            at(*tip),
            at(Pt { x: base.x - dy * HALF_WIDTH, y: base.y + dx * HALF_WIDTH }),
            at(Pt { x: base.x + dy * HALF_WIDTH, y: base.y - dx * HALF_WIDTH }),
        ],
        true,
    );
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn distance(a: Pt, b: Pt) -> f32 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt()
}

/// The point `d` from `from` towards `to`.
fn toward(from: Pt, to: Pt, d: f32) -> Pt {
    let len = distance(from, to);
    if len == 0. {
        return from;
    }
    Pt { x: from.x + (to.x - from.x) / len * d, y: from.y + (to.y - from.y) / len * d }
}
