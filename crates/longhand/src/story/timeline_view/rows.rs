//! The timeline's rows, as the virtualized list asks for them: section
//! headers, an entry's row in story or reading order, and a pair of
//! scenes in Both, each under the strip with the gap from the row above.

use std::ops::Range;

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::cells::{date_cell, place_cell, title_cell};
use super::model::{Entry, Row, Side};
use super::{
    BOTH_DATE_W, BOTH_PLACE_W, CONTENT, Colors, DATE_W, Geometry, MARGIN, PAD_X, PLACE_W, ROW_H, STRIP,
    TimelineView,
};

impl TimelineView {
    pub(super) fn render_rows(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let c = Colors::new(cx);
        let g = self.geometry();
        let focused = self.focus.contains_focused(window, cx);
        let selected_row = self.selected_row();
        let selected_entry = self.selected_entry();
        let data = self.data.clone();
        let layout = data.layout(self.order);
        range
            .filter_map(|ix| {
                let row = layout.rows.get(ix)?;
                Some(match row {
                    Row::Header { title, count } => section_header(title, *count, c),
                    Row::Item { entry, gap } => {
                        let selected = selected_row == Some(ix);
                        let entry = data.entries.get(*entry)?;
                        let content = self.item_content(entry, g, c);
                        let strip = if g.compact {
                            metadata(entry, gap.as_deref(), None, g.lanes_x() + g.lanes_w(), c)
                        } else {
                            gap_label(gap.as_deref(), c)
                        };
                        let arrival = self.arrival.overlay(&entry.item, cx);
                        item_row(ix, strip, content, selected, focused, c, arrival)
                            .on_click(cx.listener(move |this, event, window, cx| {
                                this.on_row_click(ix, this.side, event, window, cx)
                            }))
                            .into_any_element()
                    }
                    Row::Pair { story, reading, story_gap, reading_gap } => {
                        let cell = |entry: usize, side: Side, cx: &mut Context<Self>| {
                            let is_selected = selected_entry == Some(entry);
                            let state = match (is_selected, side == self.side) {
                                (true, true) => CellState::Selected,
                                (true, false) => CellState::Partner,
                                _ => CellState::Plain,
                            };
                            let item = data.entries.get(entry)?;
                            let content = if g.compact {
                                title_cell(item, false, c).size_full().into_any_element()
                            } else {
                                self.pair_content(item, side, c)
                            };
                            let cell = cell_box(("timeline-cell", ix * 2 + side.index()), state, focused, c)
                                .debug_selector(move || format!("timeline-cell-{ix}-{}", side.index()))
                                .children(self.arrival.overlay(&item.item, cx).filter(|_| side == self.side))
                                .child(content)
                                .on_click(cx.listener(move |this, event, window, cx| {
                                    this.on_row_click(ix, side, event, window, cx)
                                }));
                            Some(cell)
                        };
                        let strip = |entry: &Entry, gap: Option<&str>, side| {
                            let row = if g.compact {
                                metadata(entry, gap, Some(side), PAD_X, c)
                            } else {
                                gap_label(gap, c)
                            };
                            row.flex_1().min_w_0()
                        };
                        let left = cell(*story, Side::Story, cx)?;
                        let right = cell(*reading, Side::Reading, cx)?;
                        v_flex()
                            .id(("timeline-row", ix))
                            .w_full()
                            .h(px(ROW_H))
                            .child(
                                h_flex()
                                    .h(px(STRIP))
                                    .child(strip(data.entries.get(*story)?, story_gap.as_deref(), Side::Story))
                                    .child(div().flex_none().w(px(g.gutter())))
                                    .child(strip(data.entries.get(*reading)?, reading_gap.as_deref(), Side::Reading)),
                            )
                            .child(
                                h_flex()
                                    .h(px(CONTENT))
                                    .child(div().flex_1().min_w_0().h_full().px(px(MARGIN)).child(left))
                                    .child(div().flex_none().w(px(g.gutter())))
                                    .child(div().flex_1().min_w_0().h_full().px(px(MARGIN)).child(right)),
                            )
                            .into_any_element()
                    }
                })
            })
            .collect()
    }

    /// An entry's row in story or reading order, after the margin.
    fn item_content(&self, entry: &Entry, g: Geometry, c: Colors) -> AnyElement {
        h_flex()
            .size_full()
            .when(!g.compact, |r| r.child(div().flex_none().w(px(DATE_W)).pr_2().child(date_cell(entry, c))))
            .child(div().flex_none().w(px(g.bars_w() + g.lanes_w())))
            .child(title_cell(entry, true, c).flex_1().min_w_0().overflow_hidden().pl_1())
            .when(!g.compact, |r| r.child(place_cell(entry, c).w(px(PLACE_W)).pl_2()))
            .into_any_element()
    }

    /// One side of a Both row.
    fn pair_content(&self, entry: &Entry, side: Side, c: Colors) -> AnyElement {
        let row = h_flex().size_full();
        match side {
            Side::Story => row
                .child(div().flex_none().w(px(BOTH_DATE_W)).pr_2().child(date_cell(entry, c)))
                .child(title_cell(entry, false, c).flex_1()),
            Side::Reading => {
                row.child(place_cell(entry, c).w(px(BOTH_PLACE_W))).child(title_cell(entry, true, c).flex_1())
            }
        }
        .into_any_element()
    }
}

fn section_header(title: &str, count: usize, c: Colors) -> AnyElement {
    v_flex()
        .w_full()
        .h(px(ROW_H))
        .justify_end()
        .px(px(PAD_X))
        .pb_1()
        .child(
            h_flex()
                .gap_1p5()
                .border_b_1()
                .border_color(c.border)
                .pb_0p5()
                .text_xs()
                .font_semibold()
                .text_color(c.muted)
                .child(title.to_uppercase())
                .child(div().font_normal().child(count.to_string())),
        )
        .into_any_element()
}

/// A row in story or reading order: the gap strip, then the content.
fn item_row(
    ix: usize,
    strip: Div,
    content: AnyElement,
    selected: bool,
    focused: bool,
    c: Colors,
    arrival: Option<Div>,
) -> Stateful<Div> {
    v_flex()
        .id(("timeline-row", ix))
        .debug_selector(move || format!("timeline-row-{ix}"))
        .w_full()
        .h(px(ROW_H))
        .child(strip)
        .child(
            div()
                .relative()
                .h(px(CONTENT))
                .mx(px(MARGIN))
                .px(px(PAD_X - MARGIN - 1.))
                .rounded_sm()
                .border_1()
                .border_color(transparent_black())
                .cursor_pointer()
                .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
                .when(selected, |this| this.bg(c.selected).when(focused, |this| this.border_color(c.selected_border)))
                .children(arrival)
                .child(content),
        )
}

#[derive(Clone, Copy, PartialEq)]
enum CellState {
    Plain,
    Selected,
    /// The same scene, selected in the other column.
    Partner,
}

fn cell_box(id: impl Into<ElementId>, state: CellState, focused: bool, c: Colors) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .size_full()
        .px(px(PAD_X - MARGIN - 1.))
        .rounded_sm()
        .border_1()
        .border_color(transparent_black())
        .cursor_pointer()
        .when(state == CellState::Plain, |this| this.hover(|s| s.bg(c.hover)))
        .when(state == CellState::Selected, |this| {
            this.bg(c.selected).when(focused, |this| this.border_color(c.selected_border))
        })
        .when(state == CellState::Partner, |this| this.bg(c.partner).border_color(c.selected.opacity(0.9)))
}

/// Keep the fixed row height used by the virtual list and painted connectors.
fn metadata(entry: &Entry, gap: Option<&str>, side: Option<Side>, inset: f32, c: Colors) -> Div {
    let date = entry.date.as_deref().unwrap_or(if entry.unresolved.is_some() { "Unresolved" } else { "Undated" });
    let details = [Some(date), entry.date_detail.as_deref(), gap].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let row = h_flex().h(px(STRIP)).pl(px(inset)).pr_4().gap_1().text_xs().text_color(c.muted);
    let content = if side == Some(Side::Reading) {
        // Keep the reading position and flashback cue clear of the scene title.
        row.child(place_cell(entry, c))
            .when_some(entry.shift, |row, shift| {
                row.child(div().min_w_0().truncate().text_color(c.shift).child(shift.label()))
            })
    } else {
        row.child(div().min_w_0().truncate().child(date.to_owned()))
            .when_some(gap, |row, gap| row.child(div().min_w_0().truncate().italic().child(gap.to_owned())))
            .child(div().flex_1())
            .when(side.is_none() && entry.is_document(), |row| row.child(place_cell(entry, c)))
    };
    div().child(
        div().id(("timeline-meta", side.map_or(2, Side::index)))
            .child(content)
            .tooltip(move |window, cx| Tooltip::new(details.clone()).build(window, cx)),
    )
}

/// The gap from the row above: a short connector, then the words.
fn gap_label(gap: Option<&str>, c: Colors) -> Div {
    h_flex().h(px(STRIP)).min_w_0().pl(px(PAD_X + 6.)).when_some(gap, |this, gap| {
        this.child(div().flex_none().w(px(1.)).h_full().bg(c.border))
            .child(div().ml_2().min_w_0().truncate().text_xs().italic().text_color(c.muted).child(gap.to_owned()))
    })
}
