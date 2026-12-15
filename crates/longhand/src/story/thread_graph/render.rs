//! Drawing the thread graph: the canvas with lanes and edges, the nodes in
//! sight over it, the axis and the lane titles, with the view's keyboard
//! actions and mouse handlers.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::layout::{NODE_W, Rect, Selection};
use super::model::EventInfo;
use super::paint::paint_graph;
use super::{CONTEXT, Colors, GUTTER_W, HEADER_H, ThreadGraph, ticks};
use crate::story::colors::thread_color;

impl Render for ThreadGraph {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.reveal_pending && self.area_size().is_some() {
            self.reveal();
        }
        let c = Colors::of(cx);
        let focused = self.focus.contains_focused(window, cx);
        let keys = div()
            .id("thread_graph")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_select_left))
            .on_action(cx.listener(Self::on_select_right))
            .on_action(cx.listener(Self::on_select_up))
            .on_action(cx.listener(Self::on_select_down))
            .on_action(cx.listener(Self::on_select_lane_start))
            .on_action(cx.listener(Self::on_select_lane_end))
            .on_action(cx.listener(Self::on_open_selected))
            .on_action(cx.listener(Self::on_open_thread))
            .on_action(cx.listener(Self::on_toggle_spacing))
            .on_action(cx.listener(Self::on_zoom_in))
            .on_action(cx.listener(Self::on_zoom_out))
            .on_action(cx.listener(Self::on_zoom_fit))
            .flex_1()
            .min_h_0();
        // The keys are the graph's, not the header's: its dropdown is typed in.
        let toolbar = self.render_toolbar(c, window, cx);
        let root = |area: Stateful<Div>| {
            v_flex().size_full().overflow_hidden().bg(c.background).child(toolbar).child(keys.child(area))
        };
        let area = div().id("thread_graph_area").size_full().relative().overflow_hidden();
        let graph = self.model.graph.clone();
        if graph.lanes.is_empty() {
            return root(
                area.flex()
                    .items_center()
                    .justify_center()
                    .text_color(c.muted)
                    .child("No threads or events yet. New thread and New event in the command palette add them."),
            );
        }

        let lane_colors: Vec<Hsla> = (self.model.lanes.iter())
            .map(|lane| lane.color.as_ref().map_or(c.muted, |(key, index)| thread_color(key.as_deref(), *index, cx)))
            .collect();
        let scroll = self.scroll;
        // What's in sight, in content coordinates (everything until the
        // view's size is known).
        let visible = match self.area_size() {
            Some((w, h)) => Rect { x: scroll.x, y: scroll.y, w, h },
            None => Rect { x: 0., y: 0., w: graph.width, h: graph.height },
        };
        let selected_node = match self.selected {
            Some(Selection::Node(n)) => Some(n),
            _ => None,
        };

        let nodes = (graph.nodes.iter().enumerate())
            .filter(|(_, node)| node.rect.intersects(&visible))
            .map(|(n, node)| {
                let info = self.model.events.get(&node.event);
                let selected = selected_node == Some(n);
                let color = lane_colors.get(node.lane).copied().unwrap_or(c.muted);
                // A node wider than usual (a fuzzy time to scale) keeps its
                // title in sight while it is scrolled through.
                let inset = (visible.x - node.rect.x).clamp(0., (node.rect.w - NODE_W).max(0.));
                self.render_node(n, node.rect, inset, info, color, selected, focused, c, cx)
            })
            .collect::<Vec<_>>();

        let ticks = graph.axis.as_ref().map_or_else(Vec::new, |axis| {
            ticks::ticks(axis, &self.model.calendars, visible.x - visible.w, visible.x + visible.w)
        });
        let tick_xs: Vec<f32> = ticks.iter().map(|tick| tick.x).collect();
        let canvas = {
            let graph = graph.clone();
            let viewport = self.viewport.clone();
            let entity = cx.entity().downgrade();
            let lane_colors = lane_colors.clone();
            canvas(
                move |bounds, _, cx| {
                    if viewport.replace(bounds).size != bounds.size {
                        cx.defer(move |cx| {
                            // The view may have closed since it was drawn.
                            entity
                                .update(cx, |this, cx| {
                                    this.size_changed();
                                    this.clamp_scroll();
                                    if this.reveal_pending {
                                        this.reveal();
                                    }
                                    cx.notify();
                                })
                                .ok();
                        });
                    }
                },
                move |bounds, _, window, _| {
                    paint_graph(&graph, bounds, scroll, &lane_colors, &tick_xs, selected_node, c, window);
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        };

        root(
            area.on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                .on_mouse_move(cx.listener(Self::on_mouse_move))
                .on_scroll(cx.listener(Self::on_scroll))
                .child(canvas)
                .children(nodes)
                .child(self.render_axis(&graph, scroll, visible, &ticks, c))
                .child(self.render_gutter(&graph, scroll, &lane_colors, focused, c, cx)),
        )
    }
}

impl ThreadGraph {
    #[expect(clippy::too_many_arguments, reason = "a render helper: colors and the GPUI context take two of the slots")]
    fn render_node(
        &self,
        n: usize,
        rect: Rect,
        inset: f32,
        info: Option<&EventInfo>,
        color: Hsla,
        selected: bool,
        focused: bool,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let title = info.map_or(SharedString::default(), |i| i.title.clone());
        let date = info.and_then(|i| i.date.clone());
        let stale = info.is_some_and(|i| i.stale);
        let tooltip = info.map_or(SharedString::default(), |i| i.tooltip.clone());
        let (border, bg) = match (selected, focused) {
            (true, true) => (c.ring, c.selected_bg),
            (true, false) => (c.muted, c.selected_bg.opacity(0.6)),
            _ if stale => (c.warning, c.background),
            _ => (color.opacity(0.7), c.background),
        };
        let undated = date.is_none();
        div()
            .id(("node", n))
            .absolute()
            .left(px(GUTTER_W + rect.x - self.scroll.x))
            .top(px(HEADER_H + rect.y - self.scroll.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .overflow_hidden()
            .rounded(px(4.))
            .border_1()
            .when(selected, |d| d.border_2())
            .border_color(border)
            .bg(bg)
            .child(div().flex_none().w(px(4.)).h_full().bg(color))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .px_2()
                    .pl(px(8. + inset))
                    .justify_center()
                    .child(
                        h_flex()
                            .gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .text_color(c.foreground)
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(title),
                            )
                            .when(stale, |d| d.child(Icon::new(IconName::CircleAlert).xsmall().text_color(c.warning))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c.muted)
                            .when(undated, |d| d.italic())
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .child(date.unwrap_or_else(|| "Undated".into())),
                    ),
            )
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| this.on_click(Selection::Node(n), event, cx)))
            .into_any_element()
    }
}
