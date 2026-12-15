//! The thread graph's layout: threads, events and story order in; lanes,
//! node rectangles and edge routes out. Pure, so it is tested without a
//! window.
//!
//! Each thread is a **lane**; an event has a node in each lane it belongs
//! to. Events in no thread go in an **Unthreaded** lane at the bottom.
//! Every event also gets a **column**, its place in story order (dated
//! events first, then the undated ones), shared by all lanes.
//!
//! There are two spacings. **By order** ([`ordinal`]) gives each column the
//! same width, so the x axis is ordinal. **To scale** ([`scaled`]) places a
//! node at its event's start on an [`axis`] of story time, with long empty
//! stretches cut down to breaks, and stacks nodes that would overlap in
//! **sub-rows** of their lane. Either way edges are orthogonal routes
//! through the free space between nodes, so they never cross one. The
//! keyboard moves between nodes are in [`moves`].

use std::collections::{BTreeMap, HashMap, HashSet};

use longhand_core::Slug;
use longhand_core::num::LossyFrom as _;
use longhand_core::story::records::ThreadKind;
use longhand_core::story::time::TimeRef;
use longhand_core::story::timeline::{Timeline, thread_members};
use longhand_core::story::{Event, Thread};

pub use self::axis::Axis;
pub use self::moves::{Selection, Step};

pub mod axis;
mod moves;
mod ordinal;
mod route;
mod scaled;

/// Node width.
pub const NODE_W: f32 = 184.;
/// Node height.
pub const NODE_H: f32 = 44.;
/// The space between two columns, and the least space between two nodes in
/// a row to scale.
pub const COL_GAP: f32 = 36.;
/// A lane's height with one row; its nodes are centred in it.
pub const LANE_H: f32 = 88.;
/// The space above a lane's first row and below its last.
pub const LANE_PAD: f32 = (LANE_H - NODE_H) / 2.;
/// The space between two sub-rows of a lane.
pub const ROW_GAP: f32 = 28.;
/// Space before the first column and after the last.
pub const PAD_X: f32 = 28.;
/// Extra space between the last dated column and the first undated one,
/// for the divider.
pub const UNDATED_GAP: f32 = 28.;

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

/// How the graph is spaced out along x.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spacing {
    /// One column per event, all the same width.
    Order,
    /// Along story time, at this many pixels per second.
    Scale(f64),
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
    pub height: f32,
    /// How many rows of nodes it has (at least one).
    pub rows: usize,
    /// Its nodes, left to right (by x, then row).
    pub nodes: Vec<usize>,
}

impl Lane {
    pub fn bottom(&self) -> f32 {
        self.top + self.height
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub event: Slug,
    pub lane: usize,
    /// Its row in the lane, from the top.
    pub row: usize,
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
#[derive(Debug, Clone, PartialEq)]
pub struct Graph {
    pub spacing: Spacing,
    pub lanes: Vec<Lane>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// The event in each column, in story order.
    pub columns: Vec<Slug>,
    /// How many columns hold dated events (they come first).
    pub dated_columns: usize,
    /// To scale: where story time is on the x axis.
    pub axis: Option<Axis>,
    /// The left edge of the first undated column, if there is one.
    pub undated_start: Option<f32>,
    pub width: f32,
    pub height: f32,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            spacing: Spacing::Order,
            lanes: Vec::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
            columns: Vec::new(),
            dated_columns: 0,
            axis: None,
            undated_start: None,
            width: 0.,
            height: 0.,
        }
    }
}

/// What a graph is laid out from, kept so it can be laid out again (at
/// another zoom) without the project.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Inputs {
    pub lanes: Vec<LaneSpec>,
    /// Every event in story order, the first `dated` of them dated.
    pub story: Vec<Slug>,
    pub dated: usize,
    /// The dated events' spans, in ticks (seconds): `[start, end)`.
    pub spans: HashMap<Slug, (i64, i64)>,
    /// The causal links, `(from, to)`.
    pub leads_to: Vec<(Slug, Slug)>,
}

impl Inputs {
    pub fn new(threads: &BTreeMap<Slug, Thread>, events: &BTreeMap<Slug, Event>, timeline: &Timeline) -> Self {
        let (story, dated) = story_order(events, timeline);
        let spans = (story.iter().take(dated))
            .filter_map(|id| Some((id.clone(), timeline.span(&TimeRef::Event(id.clone()))?)))
            .map(|(id, span)| (id, (span.start, span.end.max(span.start))))
            .collect();
        let leads_to = events.values().flat_map(|e| e.leads_to.iter().map(|to| (e.id.clone(), to.clone()))).collect();
        Self { lanes: lanes(threads, events, timeline), story, dated, spans, leads_to }
    }

    pub fn layout(&self, spacing: Spacing) -> Graph {
        match spacing {
            Spacing::Order => ordinal::layout(&self.lanes, &self.story, self.dated, &self.leads_to),
            Spacing::Scale(scale) => scaled::layout(self, scale),
        }
    }

    /// The dated events' spans, by start.
    pub fn sorted_spans(&self) -> Vec<(i64, i64)> {
        let mut spans: Vec<(i64, i64)> = self.spans.values().copied().collect();
        spans.sort_unstable();
        spans
    }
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

/// The graph of a project's threads and events, by order.
#[cfg(test)]
pub fn build(threads: &BTreeMap<Slug, Thread>, events: &BTreeMap<Slug, Event>, timeline: &Timeline) -> Graph {
    Inputs::new(threads, events, timeline).layout(Spacing::Order)
}

/// The columns: the events with a node, in story order, and how many of
/// them are dated (they come first).
fn columns(specs: &[LaneSpec], story: &[Slug], dated: usize) -> (Vec<Slug>, usize) {
    let present: HashSet<&Slug> = specs.iter().flat_map(|lane| &lane.members).collect();
    let mut columns: Vec<Slug> = Vec::new();
    let mut seen = HashSet::new();
    let mut dated_columns = 0;
    for (i, id) in story.iter().enumerate() {
        if present.contains(id) && seen.insert(id) {
            columns.push(id.clone());
            if i < dated {
                dated_columns += 1;
            }
        }
    }
    // Members not in `story` (shouldn't happen) go at the end.
    for lane in specs {
        for id in &lane.members {
            if seen.insert(id) {
                columns.push(id.clone());
            }
        }
    }
    (columns, dated_columns)
}

/// The `leads_to` links worth drawing: no links to itself, each once.
fn distinct_links(leads_to: &[(Slug, Slug)]) -> Vec<&(Slug, Slug)> {
    let mut seen = HashSet::new();
    leads_to.iter().filter(|(from, to)| from != to && seen.insert((from, to))).collect()
}

/// Runs along a track: (from x, to x, level).
type Runs = Vec<(f32, f32, usize)>;

/// The offset of the lowest of `levels` whose runs don't overlap `x0..x1`,
/// or of the last level if they all do.
fn level(used: &mut Runs, x0: f32, x1: f32, levels: &[f32]) -> f32 {
    let (x0, x1) = (x0.min(x1), x0.max(x1));
    let level = (0..levels.len())
        .find(|&level| !used.iter().any(|&(a, b, l)| l == level && a < x1 + 4. && x0 < b + 4.))
        .unwrap_or(levels.len().saturating_sub(1));
    used.push((x0, x1, level));
    levels.get(level).copied().unwrap_or(0.)
}

impl Graph {
    /// A column's left edge, by order.
    pub fn column_x(&self, column: usize) -> f32 {
        let undated = self.dated_columns > 0 && column >= self.dated_columns;
        PAD_X + f32::lossy_from(column) * (NODE_W + COL_GAP)
            + if undated { UNDATED_GAP } else { 0. }
    }

    /// Where the divider between dated and undated columns is, if there
    /// are both.
    pub fn undated_divider(&self) -> Option<f32> {
        (self.dated_columns > 0).then_some(self.undated_start?).map(|x| x - (COL_GAP + UNDATED_GAP) / 2.)
    }

    /// The node of an event in a lane (`thread`), or else in any lane.
    pub fn find(&self, event: &Slug, thread: Option<&Slug>) -> Option<usize> {
        let in_thread = |n: &Node| self.lanes.get(n.lane).is_some_and(|lane| lane.thread.as_ref() == thread);
        let in_lane = self.nodes.iter().position(|n| &n.event == event && in_thread(n));
        in_lane.or_else(|| self.nodes.iter().position(|n| &n.event == event))
    }

    /// The lane of a thread (`None`: Unthreaded).
    pub fn lane_of(&self, thread: Option<&Slug>) -> Option<usize> {
        self.lanes.iter().position(|lane| lane.thread.as_ref() == thread)
    }

    /// The top of a row of a lane.
    pub fn row_top(&self, lane: usize, row: usize) -> f32 {
        let top = self.lanes.get(lane).map_or(0., |lane| lane.top);
        top + LANE_PAD + f32::lossy_from(row) * (NODE_H + ROW_GAP)
    }
}

/// A lane's height with `rows` rows.
fn lane_height(rows: usize) -> f32 {
    let rows = f32::lossy_from(rows.max(1));
    2. * LANE_PAD + rows * NODE_H + (rows - 1.) * ROW_GAP
}

#[cfg(test)]
mod tests;
