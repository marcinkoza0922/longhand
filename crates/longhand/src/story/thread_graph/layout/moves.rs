//! Moving the thread graph's selection with the keyboard: what is selected
//! first, and where each step goes from a node or a lane's title.

use longhand_core::num::LossyFrom as _;

use super::{Graph, Node, Spacing};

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

impl Graph {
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
    /// the lane's title; up and down go to the nearest node (by column, or
    /// by x to scale) in the row above or below (a sub-row of the same
    /// lane, or the next lane's nearest row), or the lane's title if it has
    /// no nodes. A selection
    /// not in this graph stays as it is.
    pub fn step(&self, from: Selection, step: Step) -> Selection {
        match from {
            Selection::Node(n) => {
                let Some(node) = self.nodes.get(n) else { return from };
                let Some(lane) = self.lanes.get(node.lane) else { return from };
                let at = lane.nodes.iter().position(|&m| m == n).unwrap_or(0);
                let in_lane = |i: Option<usize>| Selection::Node(*i.and_then(|i| lane.nodes.get(i)).unwrap_or(&n));
                match step {
                    Step::Left if at == 0 => Selection::Lane(node.lane),
                    Step::Left => in_lane(at.checked_sub(1)),
                    Step::Right => in_lane(at.checked_add(1)),
                    Step::LaneStart => in_lane(Some(0)),
                    Step::LaneEnd => in_lane(lane.nodes.len().checked_sub(1)),
                    Step::Up | Step::Down => {
                        let Some((next, row)) = self.next_row(node.lane, node.row, step) else { return from };
                        let Some(next_lane) = self.lanes.get(next) else { return from };
                        let at = self.nav_x(node);
                        let key = |m: usize| self.nodes.get(m).map_or((f32::MAX, f32::MAX), |other| {
                            let x = self.nav_x(other);
                            ((x - at).abs(), x)
                        });
                        let nearest = (next_lane.nodes.iter().copied())
                            .filter(|&m| self.nodes.get(m).is_some_and(|other| other.row == row))
                            .min_by(|&a, &b| {
                                let (ka, kb) = (key(a), key(b));
                                ka.0.total_cmp(&kb.0).then(ka.1.total_cmp(&kb.1))
                            });
                        nearest.map_or(Selection::Lane(next), Selection::Node)
                    }
                }
            }
            Selection::Lane(l) => {
                let Some(lane) = self.lanes.get(l) else { return from };
                match step {
                    Step::Right | Step::LaneStart => lane.nodes.first().map_or(from, |&n| Selection::Node(n)),
                    Step::LaneEnd => lane.nodes.last().map_or(from, |&n| Selection::Node(n)),
                    Step::Left => from,
                    Step::Up | Step::Down => self.next_lane(l, step).map_or(from, Selection::Lane),
                }
            }
        }
    }

    /// The lane above (`Step::Up`) or below (`Step::Down`) `lane`, if
    /// there is one; `None` for other steps.
    fn next_lane(&self, lane: usize, step: Step) -> Option<usize> {
        match step {
            Step::Up => lane.checked_sub(1),
            Step::Down => lane.checked_add(1).filter(|&l| l < self.lanes.len()),
            Step::Left | Step::Right | Step::LaneStart | Step::LaneEnd => None,
        }
    }

    /// The row above or below a lane's `row`: in the same lane if it has
    /// one, else the nearest row of the lane above or below.
    fn next_row(&self, lane: usize, row: usize, step: Step) -> Option<(usize, usize)> {
        let rows = self.lanes.get(lane)?.rows;
        match step {
            Step::Up if row > 0 => Some((lane, row - 1)),
            Step::Down if row + 1 < rows => Some((lane, row + 1)),
            Step::Up => self.next_lane(lane, step).map(|l| (l, self.lanes.get(l).map_or(0, |l| l.rows.saturating_sub(1)))),
            Step::Down => self.next_lane(lane, step).map(|l| (l, 0)),
            Step::Left | Step::Right | Step::LaneStart | Step::LaneEnd => None,
        }
    }

    /// Where a node is along x for moving up and down: its column by
    /// order, its left edge to scale.
    fn nav_x(&self, node: &Node) -> f32 {
        match self.spacing {
            Spacing::Order => f32::lossy_from(node.column),
            Spacing::Scale(_) => node.rect.x,
        }
    }
}
