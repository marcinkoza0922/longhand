//! Spacing and zoom: switching between by order and to scale, zooming in
//! and out around a point (the selected node, the middle of the view or
//! the pointer), and fitting the dated events to the view's width.

use gpui_kit::*;

use super::layout::axis::{self, ZOOM_STEP};
use super::layout::{NODE_W, PAD_X, Selection, Spacing};
use super::{GUTTER_W, ThreadGraph, ToggleSpacing, ZoomFit, ZoomIn, ZoomOut};

/// The width fitted to before the view's size is known.
const DEFAULT_WIDTH: f32 = 1000.;
/// Pixels of a smooth (touchpad) scroll that zoom by one step.
const PIXELS_PER_STEP: f32 = 50.;

impl ThreadGraph {
    /// How the graph is spaced now: by order, or to scale at the zoom (or
    /// fitted to the view's width).
    pub(super) fn spacing(&self) -> Spacing {
        if !self.to_scale {
            return Spacing::Order;
        }
        let spans = self.model.inputs.sorted_spans();
        let scale = self.scale.unwrap_or_else(|| {
            let width = self.area_size().map_or(DEFAULT_WIDTH, |(w, _)| w);
            axis::fit(&spans, width, PAD_X, NODE_W)
        });
        Spacing::Scale(axis::clamp(&spans, scale, PAD_X, NODE_W))
    }

    /// Lay the graph out again at the current spacing, keeping the
    /// selection.
    pub(super) fn relayout(&mut self) {
        let before = self.selection_key();
        self.model.relayout(self.spacing());
        self.selected = before.as_ref().and_then(|key| self.find(key)).or_else(|| self.model.graph.first_selection());
        self.clamp_scroll();
    }

    /// The view's size changed: a fitted graph is fitted again.
    pub(super) fn size_changed(&mut self) {
        if self.to_scale && self.scale.is_none() {
            self.relayout();
        }
    }

    pub(super) fn set_to_scale(&mut self, to_scale: bool, cx: &mut Context<Self>) {
        if to_scale == self.to_scale {
            return;
        }
        // Keep the selected node where it is on screen, if it can be.
        let offset = self.selected_node().map(|n| n.rect.x - self.scroll.x);
        self.to_scale = to_scale;
        self.relayout();
        if let (Some(offset), Some(node)) = (offset, self.selected_node()) {
            self.scroll.x = node.rect.x - offset;
            self.clamp_scroll();
        }
        self.reveal();
        cx.notify();
    }

    fn selected_node(&self) -> Option<&super::layout::Node> {
        match self.selected? {
            Selection::Node(n) => self.model.graph.nodes.get(n),
            Selection::Lane(_) => None,
        }
    }

    /// Zoom by `steps` (in when positive) around `anchor`, an x in the
    /// part of the view the graph scrolls in: what is under it stays
    /// there. Without one, around the selected node's start if it is dated
    /// and in sight, else the middle of the view.
    pub(super) fn zoom(&mut self, steps: f32, anchor: Option<f32>, cx: &mut Context<Self>) {
        let Some(axis) = self.model.graph.axis.clone() else { return };
        let spans = self.model.inputs.sorted_spans();
        let scale = axis::clamp(&spans, axis.scale * ZOOM_STEP.powf(f64::from(steps)), PAD_X, NODE_W);
        if (scale - axis.scale).abs() <= f64::EPSILON * axis.scale {
            return;
        }
        let width = self.area_size().map_or(DEFAULT_WIDTH, |(w, _)| w);
        let anchor = anchor.unwrap_or_else(|| {
            let start = self.selected_node().filter(|n| n.dated).map(|n| n.rect.x - self.scroll.x);
            start.filter(|x| (0. ..=width).contains(x)).unwrap_or(width / 2.)
        });
        let tick = axis.tick_at(self.scroll.x + anchor);
        self.scale = Some(scale);
        self.relayout();
        if let Some(axis) = &self.model.graph.axis {
            self.scroll.x = axis.x_of(tick) - anchor;
        }
        self.clamp_scroll();
        cx.notify();
    }

    /// Fit the dated events to the view's width, from the start.
    pub(super) fn zoom_fit(&mut self, cx: &mut Context<Self>) {
        if !self.to_scale {
            return;
        }
        self.scale = None;
        self.relayout();
        self.scroll.x = 0.;
        cx.notify();
    }

    /// `Ctrl` with the wheel, to scale: zoom around the pointer.
    pub(super) fn wheel_zoom(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        if !self.to_scale {
            return;
        }
        let steps = match event.delta {
            ScrollDelta::Lines(lines) => lines.y,
            ScrollDelta::Pixels(pixels) => f32::from(pixels.y) / PIXELS_PER_STEP,
        };
        let origin = self.viewport.get().origin;
        let anchor = f32::from(event.position.x - origin.x) - GUTTER_W;
        self.zoom(steps, Some(anchor), cx);
    }

    // ---- Actions ------------------------------------------------------------

    pub(super) fn on_toggle_spacing(&mut self, _: &ToggleSpacing, _: &mut Window, cx: &mut Context<Self>) {
        self.set_to_scale(!self.to_scale, cx);
    }

    pub(super) fn on_zoom_in(&mut self, _: &ZoomIn, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom(1., None, cx);
    }

    pub(super) fn on_zoom_out(&mut self, _: &ZoomOut, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom(-1., None, cx);
    }

    pub(super) fn on_zoom_fit(&mut self, _: &ZoomFit, _: &mut Window, cx: &mut Context<Self>) {
        self.zoom_fit(cx);
    }
}
