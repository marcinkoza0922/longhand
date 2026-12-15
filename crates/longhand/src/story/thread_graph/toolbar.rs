//! The thread graph's toolbar: the spacing as chips (by order, to scale)
//! with the key that switches them, the zoom buttons, and how many
//! threads and events there are.

use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::{StyledExt as _, h_flex};
use gpui_kit::*;

use super::{CONTEXT, Colors, TOOLBAR_H, ThreadGraph, ToggleSpacing, ZoomFit, ZoomIn, ZoomOut};
use crate::story::toolbar::{ChipColors, chip, segmented};

impl ThreadGraph {
    pub(super) fn render_toolbar(&self, c: Colors, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let chips = ChipColors::of(cx);
        let to_scale = self.to_scale;
        let spacing: Vec<AnyElement> = [
            (false, "By order", "One column per event, in story order"),
            (true, "To scale", "Spaced out along story time"),
        ]
        .into_iter()
        .map(|(scale, label, tip)| {
            chip(("thread-graph-spacing", usize::from(scale)), label, scale == to_scale, true, chips)
                .debug_selector(move || format!("thread-graph-spacing-{}", if scale { "scale" } else { "order" }))
                .tooltip(crate::keys::tip(crate::keys::tooltip(tip, &ToggleSpacing, cx)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.set_to_scale(scale, cx);
                }))
                .into_any_element()
        })
        .collect();
        let zoom_button = |id: &'static str, label: &'static str, tip: &'static str, action: &dyn Action| {
            chip(id, label, false, to_scale, chips)
                .debug_selector(move || id.to_owned())
                .tooltip(crate::keys::tip(crate::keys::tooltip(tip, action, cx)))
        };
        let zoom = h_flex().flex_none().gap_1().child(div().text_xs().text_color(c.muted).child("Zoom")).child(
            h_flex()
                .p(px(2.))
                .gap(px(2.))
                .rounded_md()
                .border_1()
                .border_color(c.border)
                .child(
                    zoom_button("thread-graph-zoom-out", "−", "Zoom out", &ZoomOut)
                        .on_click(cx.listener(|this, _, _, cx| this.zoom(-1., None, cx))),
                )
                .child(
                    zoom_button("thread-graph-zoom-in", "+", "Zoom in", &ZoomIn)
                        .on_click(cx.listener(|this, _, _, cx| this.zoom(1., None, cx))),
                )
                .child(
                    zoom_button("thread-graph-zoom-fit", "Fit", "Fit the dated events to the view", &ZoomFit)
                        .on_click(cx.listener(|this, _, _, cx| this.zoom_fit(cx))),
                ),
        );
        h_flex()
            .flex_none()
            .h(px(TOOLBAR_H))
            .px_3()
            .gap_3()
            .border_b_1()
            .border_color(c.border)
            .child(div().flex_none().text_sm().font_semibold().child("Thread graph"))
            .child(segmented("Spacing", Kbd::binding_for_action(&ToggleSpacing, Some(CONTEXT), window), spacing, chips))
            .child(zoom)
            .child(div().flex_1().min_w_4())
            .child(div().min_w_0().truncate().text_xs().text_color(c.muted).child(self.summary()))
            .into_any_element()
    }

    /// "3 threads · 12 events · 2 undated".
    fn summary(&self) -> String {
        let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let graph = &self.model.graph;
        let threads = graph.lanes.iter().filter(|lane| lane.thread.is_some()).count();
        let events = graph.columns.len();
        let mut summary = vec![plural(threads, "thread", "threads"), plural(events, "event", "events")];
        let undated = events - graph.dated_columns;
        if undated > 0 {
            summary.push(format!("{undated} undated"));
        }
        summary.join(" · ")
    }
}
