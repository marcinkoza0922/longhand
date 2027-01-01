//! Chapter headings, gap labels and a horizontal navigator that shows the
//! visible fraction of the whole graph.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom as _;

use super::layout::{EdgeKind, Rect};
use super::scenes::distance;
use super::{Colors, HEADER_H, ThreadGraph, ThreadMode};
use crate::manuscript::model::Gap;

impl ThreadGraph {
    pub(super) fn header_height(&self) -> f32 {
        match self.mode {
            ThreadMode::Manuscript => 48. * self.unit,
            ThreadMode::Events => HEADER_H,
        }
    }

    pub(super) fn scene_axis(&self, visible: Rect, c: Colors) -> AnyElement {
        let columns = &self.model.columns;
        let years = &self.model.years;
        let labels = years.iter().enumerate().filter_map(|(ix, (col, name))| {
            let left = columns.get(*col)?.left;
            let right = years
                .get(ix + 1)
                .and_then(|(next, _)| columns.get(*next))
                .map_or(self.model.graph.width, |next| next.left);
            let x = (left - visible.x).max(0.);
            let width = right - visible.x - x;
            if width < 1. || x > visible.w {
                return None;
            }
            let id = self.model.graph.columns.get(*col)?;
            Some(
                div()
                    .absolute()
                    .left(px(x))
                    .w(px(width))
                    .h_full()
                    .id(SharedString::from(format!("chapter-{id}")))
                    .border_l_1()
                    .border_color(c.border)
                    .flex()
                    .items_center()
                    .child(div().pl_2().truncate().child(name.clone()))
                    .tooltip(crate::keys::tip(name.clone())),
            )
        });
        let mut next = -1.;
        let scenes = columns.iter().enumerate().filter_map(|(ix, col)| {
            let scene = self.model.book.scenes.get(ix)?;
            let x = col.left - visible.x;
            let selected = self.selected_node().is_some_and(|node| node.column == ix);
            if x + col.width <= 0. || x > visible.w {
                return None;
            }
            let wide = col.width > 90. * self.unit
                && (self.prefs.detail == super::preferences::Detail::Overview
                    || !col.matches
                    || !self.model.graph.nodes.iter().any(|n| n.column == ix));
            let label = if wide { format!("{}  {}", ix + 1, scene.label) } else { format!("{}", ix + 1) };
            let width = col.width.max(34. * self.unit);
            if x < next {
                return None;
            }
            next = x + width - 0.1;
            Some(
                h_flex()
                    .absolute()
                    .left(px(x))
                    .w(px(width))
                    .h_full()
                    .id(SharedString::from(format!("scene-axis-{}", scene.id())))
                    .when(selected, |el| el.bg(c.selected_bg).text_color(c.foreground))
                    .when(!col.matches, |el| el.opacity(0.55))
                    .border_l_1()
                    .border_color(c.border)
                    .px_1p5()
                    .child(div().truncate().child(label))
                    .tooltip(crate::keys::tip(format!("{} · {}", scene.chapter, scene.label))),
            )
        });
        v_flex()
            .absolute()
            .top_0()
            .left(px(self.gutter()))
            .right_0()
            .h(px(self.header_height()))
            .overflow_hidden()
            .bg(c.background)
            .border_b_1()
            .border_color(c.border)
            .text_xs()
            .text_color(c.muted)
            .child(div().relative().flex_1().text_color(c.foreground).children(labels))
            .child(div().relative().flex_1().children(scenes))
            .into_any_element()
    }

    pub(super) fn document_overlays(&self, visible: Rect, c: Colors) -> Vec<AnyElement> {
        let mut out = Vec::new();
        let graph = &self.model.graph;
        for col in &self.model.columns {
            if !col.matches && col.left < visible.x + visible.w && col.left + col.width > visible.x {
                out.push(
                    div()
                        .absolute()
                        .left(px(self.gutter() + col.left - visible.x))
                        .w(px(col.width))
                        .top(px(self.header_height()))
                        .h(px((graph.height - visible.y).max(0.)))
                        .bg(c.muted.opacity(0.09))
                        .into_any_element(),
                );
            }
        }
        for edge in &graph.edges {
            if edge.kind != EdgeKind::Thread {
                continue;
            }
            let (Some(a), Some(b)) = (graph.nodes.get(edge.from), graph.nodes.get(edge.to)) else { continue };
            if b.column <= a.column + 1 || b.rect.x < visible.x || a.rect.right() > visible.x + visible.w {
                continue;
            }
            let start = a.rect.right().max(visible.x);
            let end = b.rect.x.min(visible.x + visible.w);
            let Some(between) = self.model.book.scenes.get(a.column + 1..b.column) else { continue };
            let gap = Gap { scenes: between.len(), words: between.iter().map(|s| s.words).sum() };
            let hidden = self.filters.active()
                && self.lane_id(a.lane).is_some_and(|id| between.iter().any(|s| s.threads.iter().any(|t| t.id == id)));
            let label = if hidden { "Filtered appearances".into() } else { distance(gap) };
            if end - start < super::headers::label_width(&label) * self.unit {
                continue;
            }
            out.push(
                h_flex()
                    .absolute()
                    .left(px(self.gutter() + start - visible.x))
                    .top(px(self.header_height() + a.rect.center_y() - visible.y - 10. * self.unit))
                    .w(px(end - start))
                    .h(px(20. * self.unit))
                    .justify_center()
                    .child(div().px_1().bg(c.background).text_xs().text_color(c.muted).child(label))
                    .into_any_element(),
            );
        }
        out
    }

    pub(super) fn has_map(&self) -> bool {
        let width = self.visible_width();
        let room = f32::from(self.viewport.get().size.height) - self.header_height();
        width > 0. && room >= 110. * self.unit && self.model.graph.width > width - self.gutter() + 0.5
    }

    pub(super) fn map_height(&self) -> f32 {
        if self.has_map() { 32. * self.unit } else { 0. }
    }

    pub(super) fn thumb(&self) -> (f32, f32) {
        let width = self.area_size().map_or(1., |area| area.0);
        let total = self.model.graph.width.max(width);
        let size = (width * width / total).max(12.).min(width);
        let x = self.scroll.x / (total - width).max(1.) * (width - size);
        (x, size)
    }

    pub(super) fn pan_map(&mut self, x: f32) {
        let width = self.area_size().map_or(1., |area| area.0);
        let (_, thumb) = self.thumb();
        self.scroll.x = x / (width - thumb).max(1.) * (self.model.graph.width - width);
        self.clamp_scroll();
    }

    pub(super) fn navigator(&self, colors: Vec<Hsla>, c: Colors) -> AnyElement {
        let graph = self.model.graph.clone();
        let (x, width) = self.thumb();
        let marks = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let sx = f32::from(bounds.size.width) / graph.width.max(1.);
                let sy = f32::from(bounds.size.height) / f32::lossy_from(graph.lanes.len().max(1));
                for node in &graph.nodes {
                    let start =
                        bounds.origin + point(px(node.rect.x * sx), px((f32::lossy_from(node.lane) + 0.15) * sy));
                    let rect = Bounds::new(start, size(px((node.rect.w * sx).max(1.)), px((sy * 0.7).max(1.))));
                    window.paint_quad(fill(rect, colors.get(node.lane).copied().unwrap_or(c.muted).opacity(0.7)));
                }
            },
        )
        .size_full();
        div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h(px(self.map_height()))
            .bg(c.background)
            .border_t_1()
            .border_color(c.border)
            .child(
                div()
                    .absolute()
                    .left(px(self.gutter()))
                    .right_0()
                    .h_full()
                    .id("thread-map")
                    .debug_selector(|| "thread-map".into())
                    .cursor_grab()
                    .py_1()
                    .child(marks)
                    .child(
                        div()
                            .absolute()
                            .left(px(x))
                            .w(px(width))
                            .top_0()
                            .bottom_0()
                            .bg(c.ring.opacity(0.12))
                            .border_1()
                            .border_color(c.ring)
                            .rounded_sm(),
                    )
                    .tooltip(crate::keys::tip("Drag to scroll the graph")),
            )
            .into_any_element()
    }
}
