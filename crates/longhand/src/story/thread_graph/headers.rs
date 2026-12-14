//! The parts of the thread graph that stay put while it scrolls: the axis
//! along the top, with the years and where the undated events start, and
//! the lane titles on the left.

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::layout::{Graph, LANE_H, Pt, Rect, Selection};
use super::{Colors, GUTTER_W, HEADER_H, PINNED_YEAR_W, ThreadGraph};

impl ThreadGraph {
    /// The axis along the top: the year where it changes, and where the
    /// undated events start.
    pub(super) fn render_axis(&self, graph: &Graph, scroll: Pt, visible: Rect, c: Colors) -> AnyElement {
        let label = |x: f32, text: SharedString, italic: bool| {
            div()
                .absolute()
                .left(px(x - scroll.x))
                .top_0()
                .h_full()
                .pl_1()
                .flex()
                .items_center()
                .border_l_1()
                .border_color(c.border)
                .text_xs()
                .text_color(c.muted)
                .whitespace_nowrap()
                .when(italic, |d| d.italic())
                .child(text)
        };
        let in_sight = |x: f32| x + 200. > visible.x && x < visible.x + visible.w;
        // The year scrolled past stays at the left edge until the next one
        // pushes it out.
        let years: Vec<(f32, SharedString)> =
            self.model.years.iter().map(|(column, year)| (graph.column_x(*column), year.clone())).collect();
        let current = years.iter().rposition(|(x, _)| *x < visible.x);
        let years = years.iter().enumerate().filter_map(|(i, (x, year))| {
            if Some(i) == current {
                let next = years.get(i + 1).map_or(f32::MAX, |(x, _)| *x);
                return Some(label(visible.x.min(next - PINNED_YEAR_W), year.clone(), false));
            }
            in_sight(*x).then(|| label(*x, year.clone(), false))
        });
        let undated = graph.undated_divider().or((graph.dated_columns == 0).then_some(graph.column_x(0)));
        div()
            .absolute()
            .top_0()
            .left(px(GUTTER_W))
            .right_0()
            .h(px(HEADER_H))
            .overflow_hidden()
            .bg(c.background)
            .border_b_1()
            .border_color(c.border)
            .children(years)
            .children(undated.filter(|x| in_sight(*x)).map(|x| label(x, "Undated".into(), true)))
            .into_any_element()
    }

    /// The lane titles on the left, which stay in place when the graph
    /// scrolls sideways.
    pub(super) fn render_gutter(
        &self,
        graph: &Graph,
        scroll: Pt,
        lane_colors: &[Hsla],
        focused: bool,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // The model has a lane's info for each of the graph's lanes, in order.
        let lanes = graph.lanes.iter().zip(&self.model.lanes).enumerate().map(|(l, (lane, info))| {
            let color = lane_colors.get(l).copied().unwrap_or(c.muted);
            let selected = self.selected == Some(Selection::Lane(l));
            let unthreaded = lane.thread.is_none();
            div()
                .id(("lane", l))
                .absolute()
                .left_0()
                .top(px(HEADER_H + lane.top - scroll.y))
                .w(px(GUTTER_W))
                .h(px(LANE_H))
                .p_1()
                .border_b_1()
                .border_color(c.border)
                .child(
                    h_flex()
                        .size_full()
                        .gap_2()
                        .px_2()
                        .rounded(px(4.))
                        .border_1()
                        .border_color(if selected && focused { c.ring } else { transparent_black() })
                        .when(selected, |d| d.bg(if focused { c.selected_bg } else { c.selected_bg.opacity(0.6) }))
                        .child(div().flex_none().w(px(4.)).h(px(LANE_H - 28.)).rounded(px(2.)).bg(color))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if unthreaded { c.muted } else { c.foreground })
                                        .when(unthreaded, |d| d.italic())
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(info.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c.muted)
                                        .whitespace_nowrap()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .child(info.detail.clone()),
                                ),
                        ),
                )
                .tooltip(crate::keys::tip(if unthreaded {
                    "Unthreaded: events in no thread".to_owned()
                } else {
                    format!("{}: double-click to open the thread", info.title)
                }))
                .on_click(
                    cx.listener(move |this, event: &ClickEvent, _, cx| this.on_click(Selection::Lane(l), event, cx)),
                )
        });
        div()
            .absolute()
            .top_0()
            .left_0()
            .bottom_0()
            .w(px(GUTTER_W))
            .overflow_hidden()
            .bg(c.gutter)
            .border_r_1()
            .border_color(c.border)
            .children(lanes)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(HEADER_H))
                    .px_3()
                    .flex()
                    .items_center()
                    .bg(c.gutter)
                    .border_b_1()
                    .border_color(c.border)
                    .text_xs()
                    .text_color(c.muted)
                    .child("Threads · story order →"),
            )
            .into_any_element()
    }
}
