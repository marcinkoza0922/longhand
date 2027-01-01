//! Drawing the thread graph: the canvas with lanes and edges, the nodes in
//! sight over it, the axis and the lane titles, with the view's keyboard
//! actions and mouse handlers.

use gpui_kit::component::menu::ContextMenuExt as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::layout::{NODE_W, Rect, Selection};
use super::model::EventInfo;
use super::paint::paint_graph;
use super::preferences::Detail;
use super::{CONTEXT, Colors, ThreadGraph, ThreadMode, ticks};
use crate::empty_state::{Empty, Room};
use crate::story::colors::thread_color;

impl Render for ThreadGraph {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let frame = self.reflow;
        let mut viewport = self.viewport.get();
        if frame.managed() && viewport.size.width != frame.width {
            viewport.size.width = frame.width;
            self.viewport.set(viewport);
            self.size_changed();
            self.reveal_pending = true;
        }
        if (frame.moving() || self.reveal_pending) && self.area_size().is_some() {
            self.reveal();
        }
        let c = Colors::of(cx);
        let focused = self.focus.contains_focused(window, cx);
        let unit = f32::from(window.rem_size()) / 16.;
        if (unit - self.unit).abs() > f32::EPSILON {
            self.unit = unit;
            self.size_changed();
        }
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
        let keys = self.keys(keys, cx);
        let toolbar = self.reflow.bar(self.render_toolbar(c, cx));
        let bar = if self.mode == ThreadMode::Manuscript {
            self.model.book.filter_bar(crate::manuscript::controls::FilterScope::Threads, &self.focus, cx)
        } else {
            None
        };
        let short = self.height < window.rem_size() * 22.;
        let summary = self.selection_summary(c, cx).map(|summary| {
            if !short {
                return summary;
            }
            div()
                .id("thread-details")
                .flex_none()
                .max_h(rems(2.))
                .overflow_y_scroll()
                .child(summary)
                .into_any_element()
        });
        let measure = crate::page::measure_height(self.height, cx, |view, height| view.height = height);
        let root = |area: Stateful<Div>| {
            v_flex()
                .size_full()
                .relative()
                .child(measure)
                .overflow_hidden()
                .bg(c.background)
                .child(toolbar)
                .children(bar)
                .child(keys.child(area))
                .children(summary)
        };
        let area = div().id("thread_graph_area").size_full().relative().overflow_hidden();
        let graph = self.model.graph.clone();
        if self.model.threads.is_empty() && (self.mode == ThreadMode::Manuscript || graph.lanes.is_empty()) {
            return root(area.child(Empty::Threads.render(Room::View, cx)));
        }
        if self.prefs.only.is_none()
            && !self.prefs.collapsed.is_empty()
            && graph.lanes.iter().all(|l| l.thread.is_none())
        {
            return root(area.child(self.hidden_threads(cx)));
        }
        let lane_colors: Vec<Hsla> = (self.model.lanes.iter())
            .enumerate()
            .map(|(ix, lane)| {
                let color =
                    lane.color.as_ref().map_or(c.muted, |(key, index)| thread_color(key.as_deref(), *index, cx));
                if self.dimmed(ix) { color.opacity(0.36) } else { color }
            })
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
        let header = self.header_height();
        let gutter = self.gutter();
        let canvas = {
            let graph = graph.clone();
            let viewport = self.viewport.clone();
            let entity = cx.entity().downgrade();
            let lane_colors = lane_colors.clone();
            canvas(
                move |bounds, _, cx| {
                    let mut bounds = bounds;
                    if frame.managed() {
                        bounds.size.width = frame.width;
                    }
                    let previous = viewport.replace(bounds).size;
                    if previous != bounds.size {
                        cx.defer(move |cx| {
                            // The view may have closed since it was drawn.
                            entity
                                .update(cx, |this, cx| {
                                    if previous.width != bounds.size.width {
                                        this.size_changed();
                                    }
                                    this.clamp_scroll();
                                    this.reveal();
                                    cx.notify();
                                })
                                .ok();
                        });
                    }
                },
                move |bounds, _, window, _| {
                    paint_graph(
                        &graph,
                        bounds,
                        gutter,
                        header,
                        scroll,
                        &lane_colors,
                        &tick_xs,
                        selected_node,
                        c,
                        window,
                    );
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
                .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
                .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release))
                .on_scroll(cx.listener(Self::on_scroll))
                .child(canvas)
                .when(self.mode == ThreadMode::Manuscript, |el| el.children(self.document_overlays(visible, c)))
                .children(nodes)
                .children(self.drop_target(c))
                .child(self.render_axis(&graph, scroll, visible, &ticks, c))
                .child(self.render_gutter(&graph, scroll, &lane_colors, focused, c, cx))
                .child(
                    div()
                        .absolute()
                        .left(px(gutter - 3.))
                        .top_0()
                        .bottom_0()
                        .w(px(6.))
                        .id("lane-resize")
                        .cursor(CursorStyle::ResizeLeftRight)
                        .hover(|el| el.bg(c.ring.opacity(0.5))),
                )
                .when(self.has_map(), |el| el.child(self.navigator(lane_colors, c))),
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
        let Some(node) = self.model.graph.nodes.get(n) else { return div().into_any_element() };
        let thread = self.lane_id(node.lane);
        let inherited = self.inherited(node);
        let overview = self.mode == ThreadMode::Manuscript && self.prefs.detail == Detail::Overview;
        let compact = self.mode == ThreadMode::Manuscript && self.prefs.detail == Detail::Compact;
        let key = format!("thread-node-{}-{}", thread.as_ref().map_or("", |t| t.as_str()), node.event);
        let view = cx.entity().downgrade();
        let body = h_flex()
            .id(SharedString::from(key.clone()))
            .debug_selector(move || key.clone())
            .size_full()
            .overflow_hidden()
            .border_1()
            .border_color(border)
            .when(selected, |d| d.border_2())
            .when(self.dimmed(node.lane), |d| d.opacity(0.55))
            .when(self.mode == ThreadMode::Manuscript, |d| d.cursor_grab())
            .when(overview, |d| {
                d.rounded_full().bg(if inherited { c.background } else { color }).border_2().border_color(if selected {
                    c.foreground
                } else {
                    color
                })
            })
            .when(!overview, |d| {
                d.rounded_sm()
                    .bg(bg)
                    .when(inherited, |d| d.border_dashed())
                    .child(div().flex_none().w_1().h_full().bg(color))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .px_2()
                            .when(inset > 0., |d| d.pl(px(8. + inset)))
                            .justify_center()
                            .line_height(relative(1.4))
                            .child(
                                h_flex()
                                    .gap_1()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_sm()
                                            .text_color(c.foreground)
                                            .truncate()
                                            .child(title),
                                    )
                                    .when(stale, |d| {
                                        d.child(Icon::new(IconName::CircleAlert).xsmall().text_color(c.warning))
                                    }),
                            )
                            .when(!compact, |d| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(c.muted)
                                        .when(undated, |d| d.italic())
                                        .truncate()
                                        .child(date.unwrap_or_else(|| "Undated".into())),
                                )
                            }),
                    )
            })
            .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| this.on_click(Selection::Node(n), event, cx)))
            .context_menu(move |menu, _, cx| Self::context(menu, view.clone(), Selection::Node(n), cx));
        div()
            .absolute()
            .left(px(self.gutter() + rect.x - self.scroll.x))
            .top(px(self.header_height() + rect.y - self.scroll.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .child(body)
            .into_any_element()
    }

    pub(super) fn inherited(&self, node: &super::layout::Node) -> bool {
        self.mode == ThreadMode::Manuscript
            && self.lane_id(node.lane).is_some_and(|id| {
                self.model.book.scenes.get(node.column).is_some_and(|row| !row.meta.threads.contains(&id))
            })
    }
}
