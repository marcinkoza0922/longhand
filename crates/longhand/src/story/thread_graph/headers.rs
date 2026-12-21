//! The parts of the thread graph that stay put while it scrolls: the axis
//! along the top, with the years and where the undated events start, and
//! the lane titles on the left.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, DropdownMenu as _};
use gpui_kit::component::{Icon, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::num::LossyFrom as _;

use super::layout::axis::BREAK_W;
use super::layout::{Graph, Pt, Rect, Selection};
use super::ticks::Tick;
use super::{Colors, HEADER_H, PINNED_YEAR_W, ThreadGraph, ThreadMode};

impl ThreadGraph {
    /// The axis along the top: by order, the year where it changes; to
    /// scale, whole units of the calendar and how long each break is; and
    /// where the undated events start.
    pub(super) fn render_axis(
        &self,
        graph: &Graph,
        scroll: Pt,
        visible: Rect,
        ticks: &[Tick],
        c: Colors,
    ) -> AnyElement {
        if self.mode == ThreadMode::Manuscript {
            return self.scene_axis(visible, c);
        }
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
        // The label scrolled past stays at the left edge until the next one
        // pushes it out. To scale, it says what the left edge is in.
        let labels: Vec<(f32, SharedString)> = match &graph.axis {
            None => self.model.years.iter().map(|(column, year)| (graph.column_x(*column), year.clone())).collect(),
            Some(_) => ticks.iter().map(|tick| (tick.x, tick.label.clone())).collect(),
        };
        let current = labels.iter().rposition(|(x, _)| *x < visible.x);
        let next = labels.iter().find(|(x, _)| *x >= visible.x).map_or(f32::MAX, |(x, _)| *x);
        let pinned = match &graph.axis {
            // To scale: what the left edge is in, unless a label is there.
            Some(axis) if next > visible.x + 1. => super::ticks::current(axis, &self.model.calendars, visible.x)
                .map(|text| (visible.x.min(next - label_width(&text).max(PINNED_YEAR_W)), text)),
            Some(_) => None,
            None => {
                current.and_then(|i| labels.get(i)).map(|(_, text)| (visible.x.min(next - PINNED_YEAR_W), text.clone()))
            }
        };
        let years = (labels.iter().filter(|(x, _)| *x >= visible.x && in_sight(*x)))
            .map(|(x, text)| label(*x, text.clone(), false))
            .chain(pinned.map(|(x, text)| label(x, text, false)));
        let breaks = graph.axis.iter().flat_map(|axis| &axis.breaks).filter(|b| in_sight(b.x)).map(|b| {
            let gap = self.model.calendars.gap(b.from, b.to);
            let gap = gap.strip_suffix(" later").unwrap_or(&gap).to_owned();
            div()
                .absolute()
                .left(px(b.x - scroll.x))
                .top_0()
                .w(px(BREAK_W))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(c.background)
                .text_xs()
                .italic()
                .text_color(c.muted)
                .whitespace_nowrap()
                .child(gap)
        });
        let undated = graph.undated_divider().or((graph.dated_columns == 0).then_some(graph.column_x(0)));
        div()
            .absolute()
            .top_0()
            .left(px(self.gutter()))
            .right_0()
            .h(px(HEADER_H))
            .overflow_hidden()
            .bg(c.background)
            .border_b_1()
            .border_color(c.border)
            .children(years)
            .children(breaks)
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
            let key = lane.thread.as_ref().map_or_else(|| "none".to_owned(), |id| format!("thread-{id}"));
            let selector = format!("lane-{key}");
            let selection = Selection::Lane(l);
            let view = cx.entity().downgrade();
            let menu_view = view.clone();
            let body = h_flex()
                .id(SharedString::from(selector.clone()))
                .debug_selector(move || selector.clone())
                .size_full()
                .px_2()
                .gap_1p5()
                .rounded_sm()
                .border_1()
                .border_color(if selected && focused { c.ring } else { transparent_black() })
                .when(selected, |d| d.bg(if focused { c.selected_bg } else { c.selected_bg.opacity(0.6) }))
                .when(self.dimmed(l), |d| d.opacity(0.65))
                .child(div().flex_none().w_1().h_6().rounded_sm().bg(color))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            h_flex()
                                .gap_1()
                                .child(
                                    div()
                                        .flex_1()
                                        .truncate()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(if unthreaded { c.muted } else { c.foreground })
                                        .when(unthreaded, |el| el.italic())
                                        .child(info.title.clone()),
                                )
                                .when(info.stale, |el| {
                                    el.child(Icon::new(IconName::CircleAlert).xsmall().text_color(c.warning))
                                }),
                        )
                        .child(div().text_xs().text_color(c.muted).truncate().child(if self.pinned(l) {
                            format!("Pinned · {}", info.detail)
                        } else {
                            info.detail.to_string()
                        })),
                )
                .when(!unthreaded, |row| {
                    row.cursor_grab().child(
                        Button::new(SharedString::from(format!("options-{key}")))
                            .xsmall()
                            .ghost()
                            .label("…")
                            .tooltip("Thread actions")
                            .dropdown_menu(move |menu, _, cx| Self::context(menu, menu_view.clone(), selection, cx)),
                    )
                })
                .tooltip(crate::keys::tip(format!("{} · {}", info.title, info.detail)))
                .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| this.on_click(selection, event, cx)));
            div()
                .absolute()
                .left_0()
                .top(px(self.header_height() + lane.top - scroll.y))
                .w(px(self.gutter()))
                .h(px(lane.height))
                .p_1()
                .border_b_1()
                .border_color(c.border)
                .child(if unthreaded {
                    body.into_any_element()
                } else {
                    body.context_menu(move |menu, _, cx| Self::context(menu, view.clone(), selection, cx))
                        .into_any_element()
                })
        });
        div()
            .absolute()
            .top_0()
            .left_0()
            .bottom_0()
            .w(px(self.gutter()))
            .overflow_hidden()
            .bg(c.gutter)
            .border_r_1()
            .border_color(c.border)
            .children(lanes)
            .child(
                h_flex()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(self.header_height()))
                    .px_3()
                    .bg(c.gutter)
                    .border_b_1()
                    .border_color(c.border)
                    .text_xs()
                    .text_color(c.muted)
                    .child(match (self.model.mode, graph.axis.is_some()) {
                        (ThreadMode::Manuscript, _) => "Threads · manuscript →",
                        (ThreadMode::Events, true) => "Threads · story time →",
                        (ThreadMode::Events, false) => "Threads · story order →",
                    }),
            )
            .into_any_element()
    }
}

/// Approximate label width in graph coordinates for tick placement.
pub(super) fn label_width(text: &str) -> f32 {
    f32::lossy_from(text.chars().count()) * 6.5 + 12.
}
