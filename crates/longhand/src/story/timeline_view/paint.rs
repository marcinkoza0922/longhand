//! What the timeline draws across rows, over the list: fuzzy times' bars,
//! the lanes' lines and markers, and the Both layout's lines joining each
//! scene's place in story order to its place in reading order.
//!
//! A [`UniformListDecoration`] gets the list's scrolled origin and row
//! height, so it finds every row without measuring; it paints only what
//! crosses the visible part.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::*;
use longhand_core::num::LossyFrom as _;

use super::model::{Data, Lanes, Mark, Order, Row};
use super::{BARS_PAD, CONTENT, Colors, Geometry, MARGIN, SLOT_W, STRIP};

pub(super) struct Overlay {
    pub data: Rc<Data>,
    pub order: Order,
    pub lanes: Lanes,
    pub geometry: Geometry,
    pub lane_colors: Rc<Vec<Hsla>>,
    /// The selected entry.
    pub selected: Option<usize>,
    pub colors: Colors,
}

/// Where rows are on screen.
#[derive(Clone, Copy)]
struct Frame {
    origin: Point<Pixels>,
    width: f32,
    row_h: f32,
    /// The visible part, in window coordinates.
    top: f32,
    bottom: f32,
}

impl Frame {
    fn content_top(&self, row: usize) -> f32 {
        f32::from(self.origin.y) + f32::lossy_from(row) * self.row_h + STRIP
    }

    fn center_y(&self, row: usize) -> f32 {
        self.content_top(row) + CONTENT / 2.
    }

    fn x(&self, x: f32) -> Pixels {
        self.origin.x + px(x)
    }

    fn visible(&self, from: f32, to: f32) -> bool {
        to >= self.top && from <= self.bottom
    }
}

impl UniformListDecoration for Overlay {
    fn compute(
        &self,
        _visible_range: Range<usize>,
        bounds: Bounds<Pixels>,
        scroll_offset: Point<Pixels>,
        item_height: Pixels,
        _item_count: usize,
        _window: &mut Window,
        _cx: &mut App,
    ) -> AnyElement {
        let top = f32::from(bounds.origin.y - scroll_offset.y);
        let frame = Frame {
            origin: bounds.origin,
            width: f32::from(bounds.size.width),
            row_h: f32::from(item_height).max(1.),
            top,
            bottom: top + f32::from(bounds.size.height),
        };
        let overlay = Overlay {
            data: self.data.clone(),
            order: self.order,
            lanes: self.lanes,
            geometry: self.geometry,
            lane_colors: self.lane_colors.clone(),
            selected: self.selected,
            colors: self.colors,
        };
        canvas(|_, _, _| (), move |_, (), window, _| overlay.paint(frame, window)).size_full().into_any_element()
    }
}

impl Overlay {
    fn paint(&self, frame: Frame, window: &mut Window) {
        match self.order {
            Order::Both => self.paint_pairs(frame, window),
            Order::Story => {
                self.paint_bars(frame, window);
                self.paint_lanes(frame, window);
            }
            Order::Reading => self.paint_lanes(frame, window),
        }
    }

    /// Each fuzzy time's bar, in its slot, from its first row to its last.
    fn paint_bars(&self, frame: Frame, window: &mut Window) {
        let layout = self.data.layout(Order::Story);
        for bar in &layout.bars {
            let selected = self.selected == Some(bar.entry);
            let (from, to) = (frame.content_top(bar.first_row) + 4., frame.content_top(bar.last_row) + CONTENT - 4.);
            if !frame.visible(from, to) {
                continue;
            }
            let width = if selected { 5. } else { 4. };
            let x = self.geometry.bars_x() + BARS_PAD / 2. + f32::lossy_from(bar.slot) * SLOT_W + (SLOT_W - width) / 2.;
            let color = if selected { self.colors.bar_selected } else { self.colors.bar };
            let bounds = Bounds::new(point(frame.x(x), px(from)), size(px(width), px(to - from)));
            window.paint_quad(quad(bounds, px(width / 2.), color, px(0.), transparent_black(), BorderStyle::Solid));
        }
    }

    /// Each lane's line, from marker to marker within a section, and its
    /// markers: filled for a member (the POV, a thread's scene or event),
    /// a ring for an event the POV character takes part in.
    fn paint_lanes(&self, frame: Frame, window: &mut Window) {
        let lanes = self.data.lanes(self.lanes).len();
        if lanes == 0 {
            return;
        }
        let layout = self.data.layout(self.order);
        for lane in 0..lanes {
            let color = self.lane_colors.get(lane).copied().unwrap_or(self.colors.muted);
            let x = self.geometry.lane_center(lane);
            let mut marks: Vec<(usize, Mark)> = Vec::new();
            let mut last: Option<usize> = None;
            for (row, item) in layout.rows.iter().enumerate() {
                match *item {
                    Row::Header { .. } => last = None,
                    Row::Item { entry, .. } => {
                        if let Some(mark) = self.data.mark(entry, self.lanes, lane) {
                            if let Some(previous) = last {
                                let (from, to) = (frame.center_y(previous), frame.center_y(row));
                                if frame.visible(from, to) {
                                    let bounds =
                                        Bounds::new(point(frame.x(x - 1.), px(from)), size(px(2.), px(to - from)));
                                    window.paint_quad(fill(bounds, color.opacity(0.35)));
                                }
                            }
                            last = Some(row);
                            marks.push((row, mark));
                        }
                    }
                    Row::Pair { .. } => {}
                }
            }
            for (row, mark) in marks {
                let y = frame.center_y(row);
                if !frame.visible(y - 6., y + 6.) {
                    continue;
                }
                let d = 10.;
                let bounds = Bounds::new(point(frame.x(x - d / 2.), px(y - d / 2.)), size(px(d), px(d)));
                let marker = match mark {
                    Mark::Member => quad(bounds, px(d / 2.), color, px(0.), transparent_black(), BorderStyle::Solid),
                    Mark::Participant => {
                        quad(bounds, px(d / 2.), self.colors.background, px(2.), color, BorderStyle::Solid)
                    }
                };
                window.paint_quad(marker);
            }
        }
    }

    /// Both: a line from each scene's row in story order (left) to its row
    /// in reading order (right). Scenes told out of sequence are drawn
    /// stronger, and the selected one strongest, on top.
    fn paint_pairs(&self, frame: Frame, window: &mut Window) {
        let layout = self.data.layout(Order::Both);
        let mut rows: HashMap<usize, (Option<usize>, Option<usize>)> = HashMap::new();
        for (row, item) in layout.rows.iter().enumerate() {
            if let Row::Pair { story, reading, .. } = *item {
                rows.entry(story).or_default().0 = Some(row);
                rows.entry(reading).or_default().1 = Some(row);
            }
        }
        let gutter = self.geometry.gutter();
        let half = (frame.width - gutter) / 2.;
        let (ax, bx) = (half - MARGIN + 2., half + gutter + MARGIN - 2.);
        let mut lines: Vec<(usize, usize, usize)> =
            rows.into_iter().filter_map(|(entry, (left, right))| Some((entry, left?, right?))).collect();
        // Plain lines first, then shifted ones, then the selected one.
        let shifted = |entry: usize| self.data.entries.get(entry).is_some_and(|e| e.shift.is_some());
        let rank = |entry: usize| match (self.selected == Some(entry), shifted(entry)) {
            (true, _) => 2,
            (false, true) => 1,
            (false, false) => 0,
        };
        lines.sort_by_key(|&(entry, left, _)| (rank(entry), left));
        for (entry, left, right) in lines {
            let (ay, by) = (frame.center_y(left), frame.center_y(right));
            if !frame.visible(ay.min(by), ay.max(by)) {
                continue;
            }
            let (color, width) = match rank(entry) {
                2 => (self.colors.bar_selected, 2.5),
                1 => (self.colors.shift.opacity(0.85), 1.75),
                _ => (self.colors.line, 1.25),
            };
            let a = point(frame.x(ax), px(ay));
            let b = point(frame.x(bx), px(by));
            let pull = gutter * 0.45;
            let mut path = PathBuilder::stroke(px(width));
            path.move_to(a);
            path.cubic_bezier_to(b, point(frame.x(ax + pull), px(ay)), point(frame.x(bx - pull), px(by)));
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
            for end in [a, b] {
                let d = 5.;
                let bounds = Bounds::new(point(end.x - px(d / 2.), end.y - px(d / 2.)), size(px(d), px(d)));
                window.paint_quad(quad(bounds, px(d / 2.), color, px(0.), transparent_black(), BorderStyle::Solid));
            }
        }
    }
}
