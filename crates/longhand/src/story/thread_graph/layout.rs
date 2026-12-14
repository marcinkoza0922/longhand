//! The thread graph's layout: threads, events and story order in; lanes,
//! node rectangles and edge routes out. Pure, so it is tested without a
//! window. Also the keyboard moves between nodes.
//!
//! Every event gets one **column**, by story order (dated events first,
//! then the undated ones, so a lane's undated members come after its last
//! dated one), so the x axis is shared by all lanes. Each thread is a
//! **lane**; an event has a node in each lane it belongs to. Events in no
//! thread go in an **Unthreaded** lane at the bottom.
//!
//! Edges are drawn as orthogonal routes, so they never cross a node:
//! nodes sit on a grid, and every route runs only through the free space
//! between them — the gaps between columns (vertical runs), the padding
//! above and below a lane's nodes (arcs within a lane) and the channel
//! between two lanes (runs from lane to lane).

use std::collections::{BTreeMap, HashMap, HashSet};

use longhand_core::Slug;
use longhand_core::story::records::ThreadKind;
use longhand_core::story::time::TimeRef;
use longhand_core::story::timeline::{Timeline, thread_members};
use longhand_core::story::{Event, Thread};

/// Node width.
pub const NODE_W: f32 = 184.;
/// Node height.
pub const NODE_H: f32 = 44.;
/// The space between two columns.
pub const COL_GAP: f32 = 36.;
/// A lane's height; its nodes are centred in it.
pub const LANE_H: f32 = 88.;
/// Space before the first column and after the last.
pub const PAD_X: f32 = 28.;
/// Extra space between the last dated column and the first undated one,
/// for the divider.
pub const UNDATED_GAP: f32 = 28.;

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

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

pub fn pt(x: f32, y: f32) -> Pt {
    Pt { x, y }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center_x(&self) -> f32 {
        self.x + self.w / 2.
    }

    pub fn center_y(&self) -> f32 {
        self.y + self.h / 2.
    }

    pub fn intersects(&self, other: &Rect) -> bool {
        self.x < other.right() && other.x < self.right() && self.y < other.bottom() && other.y < self.bottom()
    }

    /// The smallest rectangle holding all the points.
    pub fn around(points: &[Pt]) -> Rect {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in points {
            (x0, y0, x1, y1) = (x0.min(p.x), y0.min(p.y), x1.max(p.x), y1.max(p.y));
        }
        if points.is_empty() { Rect::default() } else { Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 } }
    }
}

/// A lane: a thread, or the events in no thread.
#[derive(Debug, Clone, PartialEq)]
pub struct LaneSpec {
    /// `None` for the Unthreaded lane.
    pub thread: Option<Slug>,
    /// Its events in thread order (the Unthreaded lane's in story order).
    pub members: Vec<Slug>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    pub thread: Option<Slug>,
    /// Its top, in content coordinates.
    pub top: f32,
    /// Its nodes, left to right.
    pub nodes: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub event: Slug,
    pub lane: usize,
    pub column: usize,
    pub dated: bool,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    /// Consecutive members of a thread, in thread order.
    Thread,
    /// The same event in two lanes.
    Shared,
    /// A `leads_to` link.
    LeadsTo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub kind: EdgeKind,
    pub from: usize,
    pub to: usize,
    /// The points of the route, an orthogonal polyline from `from` to `to`.
    pub route: Vec<Pt>,
}

impl Edge {
    /// Whether the route is more than a straight line, for an arrowhead on
    /// a thread edge that doesn't simply run left to right.
    pub fn is_routed(&self) -> bool {
        self.route.len() > 2
    }
}

/// The laid-out graph, in content coordinates (from the top left of the
/// first lane's first column's padding).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Graph {
    pub lanes: Vec<Lane>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// The event in each column, left to right.
    pub columns: Vec<Slug>,
    /// How many columns hold dated events (they come first).
    pub dated_columns: usize,
    pub width: f32,
    pub height: f32,
}

/// The lanes of a project: its threads (main plots, then subplots, then
/// arcs, each by title), each with its members in thread order, then
/// Unthreaded if any event is in no thread.
pub fn lanes(threads: &BTreeMap<Slug, Thread>, events: &BTreeMap<Slug, Event>, timeline: &Timeline) -> Vec<LaneSpec> {
    let mut sorted: Vec<&Thread> = threads.values().collect();
    let kind_rank = |kind: ThreadKind| ThreadKind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
    sorted.sort_by(|a, b| {
        (kind_rank(a.kind), a.title.to_lowercase(), &a.id).cmp(&(kind_rank(b.kind), b.title.to_lowercase(), &b.id))
    });
    let mut lanes: Vec<LaneSpec> = sorted
        .into_iter()
        .map(|thread| LaneSpec { thread: Some(thread.id.clone()), members: thread_members(thread, events, timeline) })
        .collect();
    let threaded: HashSet<&Slug> = lanes.iter().flat_map(|lane| &lane.members).collect();
    let unthreaded: Vec<Slug> =
        story_order(events, timeline).0.into_iter().filter(|id| !threaded.contains(id)).collect();
    if !unthreaded.is_empty() {
        lanes.push(LaneSpec { thread: None, members: unthreaded });
    }
    lanes
}

/// Every event in story order, and how many of them are dated (they come
/// first).
pub fn story_order(events: &BTreeMap<Slug, Event>, timeline: &Timeline) -> (Vec<Slug>, usize) {
    let mut dated = Vec::new();
    let mut undated = Vec::new();
    for item in &timeline.story {
        if let TimeRef::Event(id) = &item.item
            && events.contains_key(id)
        {
            if item.span.is_some() { dated.push(id.clone()) } else { undated.push(id.clone()) }
        }
    }
    // Events the timeline was built without, if any.
    let seen: HashSet<Slug> = dated.iter().chain(&undated).cloned().collect();
    undated.extend(events.keys().filter(|id| !seen.contains(*id)).cloned());
    let count = dated.len();
    dated.extend(undated);
    (dated, count)
}

/// The graph of a project's threads and events.
pub fn build(threads: &BTreeMap<Slug, Thread>, events: &BTreeMap<Slug, Event>, timeline: &Timeline) -> Graph {
    let lanes = lanes(threads, events, timeline);
    let (story, dated) = story_order(events, timeline);
    let leads_to: Vec<(Slug, Slug)> =
        events.values().flat_map(|e| e.leads_to.iter().map(|to| (e.id.clone(), to.clone()))).collect();
    layout(&lanes, &story, dated, &leads_to)
}

/// Lay out lanes of events. `story` is every event in story order, the
/// first `dated` of them dated; `leads_to` the causal links.
pub fn layout(specs: &[LaneSpec], story: &[Slug], dated: usize, leads_to: &[(Slug, Slug)]) -> Graph {
    let present: HashSet<&Slug> = specs.iter().flat_map(|lane| &lane.members).collect();
    let mut columns: Vec<Slug> = Vec::new();
    let mut dated_columns = 0;
    for (i, id) in story.iter().enumerate() {
        if present.contains(id) && !columns.contains(id) {
            columns.push(id.clone());
            if i < dated {
                dated_columns += 1;
            }
        }
    }
    // Members not in `story` (shouldn't happen) go at the end.
    for lane in specs {
        for id in &lane.members {
            if !columns.contains(id) {
                columns.push(id.clone());
            }
        }
    }
    let column_of: HashMap<&Slug, usize> = columns.iter().enumerate().map(|(i, id)| (id, i)).collect();
    let mut graph = Graph { columns: columns.clone(), dated_columns, ..Graph::default() };

    // Nodes.
    let mut node_of: HashMap<(usize, &Slug), usize> = HashMap::new();
    for (l, spec) in specs.iter().enumerate() {
        let top = l as f32 * LANE_H;
        let mut nodes = Vec::new();
        for id in &spec.members {
            if node_of.contains_key(&(l, id)) {
                continue;
            }
            let column = column_of[id];
            let rect = Rect { x: graph.column_x(column), y: top + (LANE_H - NODE_H) / 2., w: NODE_W, h: NODE_H };
            node_of.insert((l, id), graph.nodes.len());
            nodes.push(graph.nodes.len());
            graph.nodes.push(Node { event: id.clone(), lane: l, column, dated: column < dated_columns, rect });
        }
        nodes.sort_by_key(|&n| graph.nodes[n].column);
        graph.lanes.push(Lane { thread: spec.thread.clone(), top, nodes });
    }
    graph.width = columns.len().checked_sub(1).map_or(2. * PAD_X, |last| graph.column_x(last) + NODE_W + PAD_X);
    graph.height = specs.len() as f32 * LANE_H;

    let mut tracks = Tracks::default();

    // Thread edges: consecutive members, in thread order. The Unthreaded
    // lane isn't a thread, so its events aren't joined.
    for (l, spec) in specs.iter().enumerate().filter(|(_, spec)| spec.thread.is_some()) {
        let members: Vec<usize> = spec.members.iter().map(|id| node_of[&(l, id)]).collect();
        let mut seen = HashSet::new();
        let members: Vec<usize> = members.into_iter().filter(|n| seen.insert(*n)).collect();
        for pair in members.windows(2) {
            let (a, b) = (&graph.nodes[pair[0]], &graph.nodes[pair[1]]);
            let between = graph.lanes[l].nodes.iter().any(|&n| {
                let c = graph.nodes[n].column;
                c > a.column.min(b.column) && c < a.column.max(b.column)
            });
            let route = if b.column > a.column && !between {
                vec![pt(a.rect.right(), a.rect.center_y()), pt(b.rect.x, b.rect.center_y())]
            } else {
                arc(a, b, Side::Below, &mut tracks)
            };
            graph.edges.push(Edge { kind: EdgeKind::Thread, from: pair[0], to: pair[1], route });
        }
    }

    // The same event in several lanes: a line from each node to the next
    // one down.
    for id in &columns {
        let nodes: Vec<usize> = (0..specs.len()).filter_map(|l| node_of.get(&(l, id)).copied()).collect();
        for pair in nodes.windows(2) {
            let (a, b) = (&graph.nodes[pair[0]].rect, &graph.nodes[pair[1]].rect);
            let route = vec![pt(a.center_x(), a.bottom()), pt(b.center_x(), b.y)];
            graph.edges.push(Edge { kind: EdgeKind::Shared, from: pair[0], to: pair[1], route });
        }
    }

    // `leads_to`: between the closest pair of nodes of the two events.
    let mut seen = HashSet::new();
    for (from, to) in leads_to {
        if from == to || !seen.insert((from, to)) {
            continue;
        }
        let nodes_of = |id: &Slug| (0..specs.len()).filter_map(|l| node_of.get(&(l, id)).copied()).collect::<Vec<_>>();
        let (sources, targets) = (nodes_of(from), nodes_of(to));
        let pair = sources
            .iter()
            .flat_map(|&a| targets.iter().map(move |&b| (a, b)))
            .min_by_key(|&(a, b)| (graph.nodes[a].lane.abs_diff(graph.nodes[b].lane), graph.nodes[a].lane));
        let Some((a, b)) = pair else { continue };
        let route = graph.link_route(a, b, &mut tracks);
        graph.edges.push(Edge { kind: EdgeKind::LeadsTo, from: a, to: b, route });
    }
    graph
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

/// Runs along a track: (from x, to x, level).
type Runs = Vec<(f32, f32, usize)>;

/// The lowest level whose runs don't overlap `x0..x1`, capped at `max`.
fn level(used: &mut Runs, x0: f32, x1: f32, max: usize) -> usize {
    let (x0, x1) = (x0.min(x1), x0.max(x1));
    let level = (0..max)
        .find(|&level| !used.iter().any(|&(a, b, l)| l == level && a < x1 + 4. && x0 < b + 4.))
        .unwrap_or(max - 1);
    used.push((x0, x1, level));
    level
}

/// A route from `a` to `b` in the same lane, through the space above or
/// below the lane's nodes.
fn arc(a: &Node, b: &Node, side: Side, tracks: &mut Tracks) -> Vec<Pt> {
    let dir = if b.column >= a.column { 1. } else { -1. };
    let (x0, x1) = (a.rect.center_x() + dir * ARC_INSET, b.rect.center_x() - dir * ARC_INSET);
    let used = tracks.used.entry((a.lane, side)).or_default();
    let offset = ARC_LEVELS[level(used, x0, x1, ARC_LEVELS.len())];
    let (edge_a, edge_b, y) = match side {
        Side::Above => (a.rect.y, b.rect.y, a.rect.y - offset),
        Side::Below => (a.rect.bottom(), b.rect.bottom(), a.rect.bottom() + offset),
    };
    vec![pt(x0, edge_a), pt(x0, y), pt(x1, y), pt(x1, edge_b)]
}

impl Graph {
    /// A column's left edge.
    pub fn column_x(&self, column: usize) -> f32 {
        let undated = self.dated_columns > 0 && column >= self.dated_columns;
        PAD_X + column as f32 * (NODE_W + COL_GAP) + if undated { UNDATED_GAP } else { 0. }
    }

    /// Where the divider between dated and undated columns is, if there
    /// are both.
    pub fn undated_divider(&self) -> Option<f32> {
        (self.dated_columns > 0 && self.dated_columns < self.columns.len())
            .then(|| self.column_x(self.dated_columns) - (COL_GAP + UNDATED_GAP) / 2.)
    }

    /// The route of a `leads_to` link from node `a` to node `b`.
    fn link_route(&self, a: usize, b: usize, tracks: &mut Tracks) -> Vec<Pt> {
        let (na, nb) = (&self.nodes[a], &self.nodes[b]);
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
        let y = channel as f32 * LANE_H + CHANNEL_LEVELS[level(used, xa, xb, CHANNEL_LEVELS.len())];
        vec![start, pt(xa, start.y), pt(xa, y), pt(xb, y), pt(xb, end.y), end]
    }

    /// The node of an event in a lane (`thread`), or else in any lane.
    pub fn find(&self, event: &Slug, thread: Option<&Slug>) -> Option<usize> {
        let in_lane = self.nodes.iter().position(|n| &n.event == event && self.lanes[n.lane].thread.as_ref() == thread);
        in_lane.or_else(|| self.nodes.iter().position(|n| &n.event == event))
    }

    /// The lane of a thread (`None`: Unthreaded).
    pub fn lane_of(&self, thread: Option<&Slug>) -> Option<usize> {
        self.lanes.iter().position(|lane| lane.thread.as_ref() == thread)
    }

    /// What to select first: the first lane's first node, or its title if
    /// it has none.
    pub fn first_selection(&self) -> Option<Selection> {
        let lane = self.lanes.first()?;
        Some(lane.nodes.first().map_or(Selection::Lane(0), |&n| Selection::Node(n)))
    }

    /// Whether a selection still points at something in this graph.
    pub fn contains(&self, selection: Selection) -> bool {
        match selection {
            Selection::Node(n) => n < self.nodes.len(),
            Selection::Lane(l) => l < self.lanes.len(),
        }
    }

    /// The selection after a move. Left from a lane's first node selects
    /// the lane's title; up and down go to the nearest node (by column) in
    /// the lane above or below, or its title if it has none.
    pub fn step(&self, from: Selection, step: Step) -> Selection {
        match from {
            Selection::Node(n) => {
                let node = &self.nodes[n];
                let lane = &self.lanes[node.lane];
                let at = lane.nodes.iter().position(|&m| m == n).unwrap_or(0);
                match step {
                    Step::Left if at == 0 => Selection::Lane(node.lane),
                    Step::Left => Selection::Node(lane.nodes[at - 1]),
                    Step::Right => Selection::Node(*lane.nodes.get(at + 1).unwrap_or(&n)),
                    Step::LaneStart => Selection::Node(lane.nodes[0]),
                    Step::LaneEnd => Selection::Node(*lane.nodes.last().unwrap_or(&n)),
                    Step::Up | Step::Down => {
                        let Some(next) = self.next_lane(node.lane, step) else { return from };
                        let nearest = (self.lanes[next].nodes.iter())
                            .min_by_key(|&&m| (self.nodes[m].column.abs_diff(node.column), self.nodes[m].column));
                        nearest.map_or(Selection::Lane(next), |&m| Selection::Node(m))
                    }
                }
            }
            Selection::Lane(l) => match step {
                Step::Right | Step::LaneStart => self.lanes[l].nodes.first().map_or(from, |&n| Selection::Node(n)),
                Step::LaneEnd => self.lanes[l].nodes.last().map_or(from, |&n| Selection::Node(n)),
                Step::Left => from,
                Step::Up | Step::Down => self.next_lane(l, step).map_or(from, Selection::Lane),
            },
        }
    }

    fn next_lane(&self, lane: usize, step: Step) -> Option<usize> {
        match step {
            Step::Up => lane.checked_sub(1),
            _ => Some(lane + 1).filter(|&l| l < self.lanes.len()),
        }
    }
}

/// What is selected: a node, or a lane's title.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    Node(usize),
    Lane(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Left,
    Right,
    Up,
    Down,
    LaneStart,
    LaneEnd,
}

#[cfg(test)]
mod tests;
