//! Hit testing uses the same positions as drawing. A drag never changes
//! manuscript order. Dropping on another lane only adds a direct tag.

use gpui_kit::*;

use super::layout::{Pt, Selection};
use super::preferences::Detail;
use super::{ThreadGraph, ThreadMode};

#[derive(Clone, Copy)]
pub(super) enum Gesture {
    Resize,
    Lane(usize),
    Scene(usize),
    Empty(usize, usize),
    Map(f32),
}

impl ThreadGraph {
    fn local(&self, pos: Point<Pixels>) -> Pt {
        let origin = self.viewport.get().origin;
        Pt { x: f32::from(pos.x - origin.x) - self.gutter(), y: f32::from(pos.y - origin.y) - self.header_height() }
    }

    fn lane_at(&self, pos: Point<Pixels>) -> Option<usize> {
        let p = self.local(pos);
        if p.y < 0. || p.y >= self.area_size()?.1 {
            return None;
        }
        let y = p.y + self.scroll.y;
        self.model.graph.lanes.iter().position(|lane| lane.top <= y && y < lane.bottom())
    }

    fn cell(&self, pos: Point<Pixels>) -> Option<(usize, usize)> {
        let lane = self.lane_at(pos)?;
        let p = self.local(pos);
        if p.x < 0. || self.mode != ThreadMode::Manuscript {
            return None;
        }
        let x = p.x + self.scroll.x;
        let column = self.model.columns.partition_point(|col| col.left + col.width <= x);
        self.model.columns.get(column).filter(|col| col.matches)?;
        Some((lane, column))
    }

    fn hit(&self, pos: Point<Pixels>) -> Option<Gesture> {
        let local = self.local(pos);
        let graph = &self.model.graph;
        if local.x.abs() < 4. {
            return Some(Gesture::Resize);
        }
        if local.x < 0. {
            let l = self.lane_at(pos)?;
            self.lane_id(l)?;
            return Some(Gesture::Lane(l));
        }
        if local.y >= self.area_size()?.1 && self.has_map() {
            let (thumb, width) = self.thumb();
            let offset = if local.x >= thumb && local.x <= thumb + width { local.x - thumb } else { width / 2. };
            return Some(Gesture::Map(offset));
        }
        let (l, col) = self.cell(pos)?;
        let lane = graph.lanes.get(l)?;
        if let Some(n) = lane.nodes.iter().find(|n| graph.nodes.get(**n).is_some_and(|node| node.column == col)) {
            return Some(Gesture::Scene(*n));
        }
        lane.thread.as_ref()?;
        Some(Gesture::Empty(l, col))
    }

    pub(super) fn start_gesture(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        self.gesture = self.hit(pos);
        if let Some(Gesture::Map(offset)) = self.gesture {
            self.pan_map(self.local(pos).x - offset);
            cx.notify();
        }
    }

    pub(super) fn hover(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let next = match self.hit(pos) {
            Some(Gesture::Empty(l, col)) => Some((l, col)),
            _ => None,
        };
        if next != self.hover_cell {
            self.hover_cell = next;
            cx.notify();
        }
    }

    pub(super) fn update_gesture(&mut self, pos: Point<Pixels>, pan: Pt, cx: &mut Context<Self>) {
        self.hover_cell = None;
        match self.gesture {
            Some(Gesture::Resize) => {
                self.prefs.gutter = ((self.local(pos).x + self.gutter()) / self.unit).clamp(136., 420.);
                self.size_changed();
            }
            Some(Gesture::Map(offset)) => self.pan_map(self.local(pos).x - offset),
            Some(Gesture::Scene(n)) => {
                if let Some(node) = self.model.graph.nodes.get(n)
                    && let Some(l) = self.lane_at(pos)
                    && l != node.lane
                    && self.lane_id(l).is_some()
                {
                    self.hover_cell = Some((l, node.column));
                }
            }
            Some(Gesture::Lane(from)) => {
                if let Some(to) = self.lane_at(pos)
                    && self.lane_id(to).is_some()
                    && self.pinned(from) == self.pinned(to)
                    && from != to
                {
                    self.hover_cell = Some((to, 0));
                }
            }
            Some(Gesture::Empty(..)) | None => self.scroll = pan,
        }
        self.clamp_scroll();
        cx.notify();
    }

    pub(super) fn release(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let moved = self.drag.is_some_and(|drag| drag.moved);
        let gesture = self.gesture.take();
        if gesture.is_none() && self.hover_cell.is_none() {
            return;
        }
        self.hover_cell = None;
        cx.notify();
        if !self.viewport.get().contains(&event.position) {
            return;
        }
        match gesture {
            Some(Gesture::Lane(from)) if moved => {
                if let Some(to) = self.lane_at(event.position)
                    && let (Some(a), Some(b)) = (self.lane_id(from), self.lane_id(to))
                    && from != to
                    && self.pinned(from) == self.pinned(to)
                {
                    self.select(Some(Selection::Lane(from)), cx);
                    self.move_to(&a, &b, cx);
                }
            }
            Some(Gesture::Scene(n)) if moved => {
                if let Some(to) = self.lane_at(event.position)
                    && let Some(node) = self.model.graph.nodes.get(n)
                    && node.lane != to
                    && let Some(thread) = self.lane_id(to)
                {
                    self.membership(&node.event, &thread, true, cx);
                }
            }
            Some(Gesture::Scene(n)) if !moved => {
                // In Overview a mark can be much narrower than a fingertip.
                if let Some(node) = self.model.graph.nodes.get(n)
                    && self.cell(event.position) == Some((node.lane, node.column))
                    && self.selected != Some(Selection::Node(n))
                {
                    self.select(Some(Selection::Node(n)), cx);
                }
            }
            Some(Gesture::Empty(l, col)) if !moved && self.cell(event.position) == Some((l, col)) => {
                if let Some(id) = self.model.graph.columns.get(col)
                    && let Some(thread) = self.lane_id(l)
                {
                    self.membership(id, &thread, true, cx);
                }
            }
            _ => {}
        }
    }

    pub(super) fn drop_target(&self, c: super::Colors) -> Option<AnyElement> {
        let (l, ix) = self.hover_cell?;
        let lane = self.model.graph.lanes.get(l)?;
        let base = div()
            .absolute()
            .top(px(self.header_height() + lane.top - self.scroll.y))
            .h(px(lane.height))
            .border_1()
            .border_color(c.ring)
            .rounded_sm()
            .bg(c.ring.opacity(0.08));
        if matches!(self.gesture, Some(Gesture::Lane(_))) {
            return Some(base.left_0().w_full().into_any_element());
        }
        let col = self.model.columns.get(ix)?;
        let label = if col.width < 14. {
            String::new()
        } else if self.prefs.detail == Detail::Overview || col.width < 85. * self.unit {
            "+".into()
        } else {
            "＋ Add".into()
        };
        Some(
            base.left(px(self.gutter() + col.left - self.scroll.x))
                .w(px(col.width))
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(c.foreground)
                .child(div().bg(c.background).rounded_sm().px_1().child(label))
                .into_any_element(),
        )
    }
}
