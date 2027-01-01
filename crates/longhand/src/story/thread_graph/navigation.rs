//! Moving around the thread graph: scrolling (to the selection, with the
//! wheel, by dragging), clicks on nodes and lane titles, and the keyboard
//! actions that move the selection and open it.

use gpui_kit::*;

use super::layout::{Pt, Selection, Step};
use super::{
    DRAG_SLOP, Drag, OpenSelected, OpenThread, REVEAL_MARGIN, SelectDown, SelectLaneEnd, SelectLaneStart, SelectLeft,
    SelectRight, SelectUp, ThreadGraph,
};

impl ThreadGraph {
    pub(super) fn gutter(&self) -> f32 {
        self.gutter_at(self.visible_width())
    }

    pub(super) fn visible_width(&self) -> f32 {
        f32::from(self.viewport.get().size.width + self.reflow.remaining)
    }

    pub(super) fn gutter_at(&self, width: f32) -> f32 {
        let wanted = self.prefs.gutter * self.unit;
        if width > 0. { wanted.min((width * 0.48).max(80.)) } else { wanted }
    }

    /// The part of the view the content scrolls in.
    pub(super) fn area_size(&self) -> Option<(f32, f32)> {
        let size = self.viewport.get().size;
        (size.width > px(0.)).then(|| {
            (
                (self.visible_width() - self.gutter()).max(1.),
                (f32::from(size.height) - self.header_height() - self.map_height()).max(1.),
            )
        })
    }

    pub(super) fn clamp_scroll(&mut self) {
        let Some((w, h)) = self.area_size() else { return };
        let graph = &self.model.graph;
        self.scroll.x = self.scroll.x.min(graph.width - w).max(0.);
        self.scroll.y = self.scroll.y.min(graph.height - h).max(0.);
    }

    /// Scroll so the selection is in sight (a node, and its whole lane
    /// where it fits).
    pub(super) fn reveal(&mut self) {
        let Some((w, h)) = self.area_size() else {
            self.reveal_pending = true;
            return;
        };
        self.reveal_pending = false;
        let graph = &self.model.graph;
        let (x_range, lane) = match self.selected {
            Some(Selection::Node(n)) => {
                let Some(node) = graph.nodes.get(n) else { return };
                (Some((node.rect.x, node.rect.right())), node.lane)
            }
            Some(Selection::Lane(l)) => (None, l),
            None => return,
        };
        let Some((top, bottom)) = graph.lanes.get(lane).map(|lane| (lane.top, lane.bottom())) else { return };
        let scroll_to = |scroll: &mut f32, start: f32, end: f32, size: f32| {
            if end + REVEAL_MARGIN > *scroll + size {
                *scroll = end + REVEAL_MARGIN - size;
            }
            if start - REVEAL_MARGIN < *scroll {
                *scroll = start - REVEAL_MARGIN;
            }
        };
        if let Some((x0, x1)) = x_range {
            // A node wider than the view (a long fuzzy time to scale): its
            // start.
            scroll_to(&mut self.scroll.x, x0, x1.min(x0 + w - 2. * REVEAL_MARGIN), w);
        }
        // The node's row, and the whole lane where it fits.
        if let Some(Selection::Node(n)) = self.selected
            && let Some(node) = graph.nodes.get(n)
        {
            scroll_to(&mut self.scroll.y, node.rect.y, node.rect.bottom(), h);
        }
        if bottom - top <= h {
            scroll_to(&mut self.scroll.y, top + REVEAL_MARGIN, bottom - REVEAL_MARGIN, h);
        }
        self.clamp_scroll();
    }

    pub(super) fn on_scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.modifiers.control {
            self.wheel_zoom(event, cx);
            return;
        }
        let delta = event.delta.pixel_delta(window.line_height());
        let (mut dx, mut dy) = (f32::from(delta.x), f32::from(delta.y));
        if event.modifiers.shift && dx == 0. {
            (dx, dy) = (dy, 0.);
        }
        self.hover_cell = None;
        self.scroll.x -= dx;
        self.scroll.y -= dy;
        self.clamp_scroll();
        cx.notify();
    }

    pub(super) fn on_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        self.start_gesture(event.position, cx);
        self.drag = Some(Drag { start: event.position, scroll: self.scroll, moved: false });
    }

    pub(super) fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !event.dragging() {
            self.drag = None;
            self.gesture = None;
            return self.hover(event.position, cx);
        }
        let Some(drag) = self.drag.as_mut() else { return };
        let (dx, dy) = (f32::from(event.position.x - drag.start.x), f32::from(event.position.y - drag.start.y));
        if !drag.moved && dx.abs().max(dy.abs()) < DRAG_SLOP {
            return;
        }
        drag.moved = true;
        let pan = Pt { x: drag.scroll.x - dx, y: drag.scroll.y - dy };
        self.update_gesture(event.position, pan, cx);
    }

    /// A click on a node or a lane's title: select it; open it on a double
    /// click. Not at the end of a drag.
    pub(super) fn on_click(&mut self, selection: Selection, event: &ClickEvent, cx: &mut Context<Self>) {
        if self.drag.is_some_and(|drag| drag.moved) {
            return;
        }
        self.select(Some(selection), cx);
        if event.click_count() >= 2 {
            self.open(selection, cx);
        }
    }

    // ---- Actions ------------------------------------------------------------

    pub(super) fn on_select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::Left, cx);
    }

    pub(super) fn on_select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::Right, cx);
    }

    pub(super) fn on_select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::Up, cx);
    }

    pub(super) fn on_select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::Down, cx);
    }

    pub(super) fn on_select_lane_start(&mut self, _: &SelectLaneStart, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::LaneStart, cx);
    }

    pub(super) fn on_select_lane_end(&mut self, _: &SelectLaneEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.step(Step::LaneEnd, cx);
    }

    pub(super) fn on_open_selected(&mut self, _: &OpenSelected, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(selection) = self.selected {
            self.open(selection, cx);
        }
    }

    pub(super) fn on_open_thread(&mut self, _: &OpenThread, _: &mut Window, cx: &mut Context<Self>) {
        let lane = match self.selected {
            Some(Selection::Node(n)) => match self.model.graph.nodes.get(n) {
                Some(node) => node.lane,
                None => return,
            },
            Some(Selection::Lane(l)) => l,
            None => return,
        };
        self.open(Selection::Lane(lane), cx);
    }
}
