//! Drawing the timeline as a whole: the toolbar, the column header and the
//! virtualized list of rows with the painted overlay, with the view's
//! keyboard actions; or what shows when there's nothing to list.

use std::rc::Rc;

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::model::Order;
use super::{CONTEXT, Colors, DATE_W, Geometry, PAD_X, PLACE_W, TimelineView, paint};
use crate::empty_state::{Empty, Room};
use crate::story::colors::thread_color;

impl TimelineView {
    pub(super) fn geometry(&self) -> Geometry {
        let mut g = match self.order {
            Order::Both => Geometry { compact: false, order: Order::Both, lanes: 0, slots: 0 },
            order @ (Order::Story | Order::Reading) => Geometry {
                compact: false,
                order,
                lanes: self.data.lanes(self.lanes).len(),
                slots: if order == Order::Story { self.data.story.slots } else { 0 },
            },
        };
        // Reserve at least a title column in each order before adding metadata.
        let title = 230.;
        let full = if self.order == Order::Both {
            super::GUTTER + DATE_W + PLACE_W + 2. * title
        } else {
            g.lanes_x() + g.lanes_w() + PLACE_W + title
        };
        g.compact = self.width < px(full);
        g
    }

    fn lane_colors(&self, cx: &App) -> Vec<Hsla> {
        let lanes = self.data.lanes(self.lanes);
        lanes.iter().map(|lane| thread_color(lane.color.as_deref(), lane.color_index, cx)).collect()
    }

    fn render_column_header(&self, g: Geometry, lane_colors: &[Hsla], c: Colors) -> AnyElement {
        let label = |text: &str| div().truncate().text_xs().font_medium().text_color(c.muted).child(text.to_owned());
        let header = h_flex().flex_none().h(px(24.)).border_b_1().border_color(c.border);
        if g.order == Order::Both {
            return header
                .child(div().flex_1().pl(px(PAD_X)).child(label("STORY ORDER")))
                .child(div().flex_none().w(px(g.gutter())))
                .child(div().flex_1().pl(px(PAD_X)).child(label("READING ORDER")))
                .into_any_element();
        }
        let lanes = self.data.lanes(self.lanes);
        header
            .pl(px(PAD_X))
            .pr(px(PAD_X))
            .when(!g.compact, |h| h.child(div().flex_none().w(px(DATE_W)).child(label("DATE"))))
            .child(div().flex_none().w(px(g.bars_w())))
            .children(lanes.iter().zip(lane_colors).enumerate().map(|(i, (lane, &color))| {
                let name = lane.name.clone();
                h_flex()
                    .id(("lane", i))
                    .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
                    .flex_none()
                    .w(px(g.lane_w()))
                    .px_1()
                    .gap_1()
                    .justify_center()
                    .child(div().flex_none().size(px(8.)).rounded_full().bg(color))
                    .when(!g.compact, |h| h.child(div().min_w_0().truncate().text_xs().font_medium().text_color(c.fg).child(lane.name.clone())))
            }))
            .child(div().flex_1().min_w_0().pl_1().child(label("EVENT OR SCENE")))
            .when(!g.compact, |h| h.child(div().flex_none().w(px(PLACE_W)).pl_2().child(label(&self.data.level.to_uppercase()))))
            .into_any_element()
    }

    /// What is missing, and whether the list still has something to show
    /// under what says so (events and scenes with no time).
    fn empty(&self) -> Option<(Empty, bool)> {
        if self.data.entries.is_empty() {
            return Some((Empty::Timeline, false));
        }
        match self.order {
            Order::Both => self.layout().rows.is_empty().then_some((Empty::NoScenes, false)),
            // A time that doesn't resolve is still one the writer gave.
            Order::Story => self
                .data
                .entries
                .iter()
                .all(|entry| entry.span.is_none() && entry.unresolved.is_none())
                .then_some((Empty::NothingDated, true)),
            Order::Reading => None,
        }
    }
}

impl Render for TimelineView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.reflow.managed() && self.width != self.reflow.width {
            self.width = self.reflow.width;
        }
        let c = Colors::new(cx);
        let g = self.geometry();
        let lane_colors = self.lane_colors(cx);
        let toolbar = self.render_toolbar(c, window, cx);
        let empty = self.empty();
        let above = empty.map(|(empty, _)| empty.render(Room::View, cx));
        let body = match empty {
            Some((_, false)) => v_flex().size_full().children(above).into_any_element(),
            Some((_, true)) | None => {
                let header = self.render_column_header(g, &lane_colors, c);
                let decoration = paint::Overlay {
                    data: self.data.clone(),
                    order: self.order,
                    lanes: self.lanes,
                    geometry: g,
                    lane_colors: Rc::new(lane_colors),
                    selected: self.selected_entry(),
                    colors: c,
                };
                let list = uniform_list("timeline-rows", self.layout().rows.len(), cx.processor(Self::render_rows))
                    .with_decoration(decoration)
                    .track_scroll(&self.scroll)
                    .size_full()
                    .pb_4();
                v_flex()
                    .size_full()
                    .children(above)
                    .child(header)
                    .child(div().relative().flex_1().min_h_0().child(list).vertical_scrollbar(&self.scroll))
                    .into_any_element()
            }
        };
        let keys = div()
            .id("timeline_view")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::on_select_next))
            .on_action(cx.listener(Self::on_select_previous))
            .on_action(cx.listener(Self::on_select_first))
            .on_action(cx.listener(Self::on_select_last))
            .on_action(cx.listener(Self::on_page_down))
            .on_action(cx.listener(Self::on_page_up))
            .on_action(cx.listener(Self::on_open_selected))
            .on_action(cx.listener(Self::on_cycle_order))
            .on_action(cx.listener(Self::on_cycle_lanes))
            .on_action(cx.listener(Self::on_story_column))
            .on_action(cx.listener(Self::on_reading_column))
            .flex_1()
            .min_h_0();
        // The keys are the list's, not the header's: its dropdown is typed in.
        v_flex().size_full().relative().bg(c.background).text_color(c.fg)
            .when(!self.reflow.managed(), |d| d.child(crate::story::measure_width(self.width, cx, |view, width| view.width = width)))
            .child(toolbar).child(keys.child(body))
    }
}
