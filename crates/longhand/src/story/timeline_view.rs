//! The timeline view (`docs/design.md` §8, "In the app (milestone 6)"):
//! time runs down the page, one row per event or dated scene, in story or
//! reading order, with lanes by POV or thread, gaps between rows, fuzzy
//! times as bars, and the "Both" layout that joins each scene's place in
//! story order to its place in reading order.
//!
//! [`model`] works out the rows from the project; this module draws them
//! in a virtualized list, and [`paint`] draws what crosses rows (bars, lane
//! lines and markers, the Both layout's lines) over it.
//!
//! Keyboard: Up and Down (`j`/`k`) select, Home and End, Page Up and Page
//! Down; Enter opens the selected event or scene; `o` switches the order
//! (story, reading, both), `l` the lanes (none, POV, thread); in Both, Left
//! and Right choose the column Up and Down move in.

mod model;
mod paint;
#[cfg(test)]
mod tests;

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::kbd::Kbd;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme as _, Icon, IconName, Sizable as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use longhand_core::Project;
use longhand_core::story::time::TimeRef;

pub use self::model::{Data, Entry, Lanes, Order, Row, Shift, Side};
use super::StoryEvent;
use super::colors::thread_color;
use crate::binder::BinderRef;

pub const CONTEXT: &str = "TimelineView";

actions!(
    timeline_view,
    [
        /// Select the next row.
        SelectNext,
        /// Select the previous row.
        SelectPrevious,
        SelectFirst,
        SelectLast,
        /// Select a page further down.
        SelectPageDown,
        /// Select a page further up.
        SelectPageUp,
        /// Open the selected event or scene.
        OpenSelected,
        /// Switch between story order, reading order and both side by side.
        CycleOrder,
        /// Switch lanes: none, by POV, by thread.
        CycleLanes,
        /// In Both: move through the story-order column.
        SelectStoryColumn,
        /// In Both: move through the reading-order column.
        SelectReadingColumn,
    ]
);

// ---- Geometry ---------------------------------------------------------------
//
// Rows are all the same height (a strip for the gap above, then the row's
// content), and the columns left of the title have fixed widths, so the
// painted overlay can find every row and lane without measuring.

/// The strip above a row's content that holds the gap from the row above.
const STRIP: f32 = 16.;
/// A row's content.
const CONTENT: f32 = 24.;
const ROW_H: f32 = STRIP + CONTENT;
/// From the list's left edge to a row's first column: the content's
/// margin, border and padding.
const MARGIN: f32 = 4.;
const PAD_X: f32 = MARGIN + 1. + 4.;
const DATE_W: f32 = 176.;
/// One fuzzy-time bar's slot, and the space around the bars.
const SLOT_W: f32 = 7.;
const BARS_PAD: f32 = 10.;
/// A lane's width: wider when there are few, so their names fit.
const LANE_W: [f32; 3] = [100., 84., 64.];
const PLACE_W: f32 = 76.;
/// Both: the space between the columns, where the lines run.
const GUTTER: f32 = 104.;
const BOTH_DATE_W: f32 = 172.;
const BOTH_PLACE_W: f32 = 76.;

/// Where the columns are, for the rows, the column header and the overlay.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Geometry {
    order: Order,
    lanes: usize,
    slots: usize,
}

impl Geometry {
    fn bars_x(&self) -> f32 {
        PAD_X + DATE_W
    }

    fn bars_w(&self) -> f32 {
        if self.slots == 0 { 0. } else { self.slots as f32 * SLOT_W + BARS_PAD }
    }

    fn lanes_x(&self) -> f32 {
        self.bars_x() + self.bars_w()
    }

    fn lane_center(&self, lane: usize) -> f32 {
        self.lanes_x() + lane as f32 * self.lane_w() + self.lane_w() / 2.
    }

    fn lane_w(&self) -> f32 {
        match self.lanes {
            0..=2 => LANE_W[0],
            3..=4 => LANE_W[1],
            _ => LANE_W[2],
        }
    }

    fn lanes_w(&self) -> f32 {
        self.lanes as f32 * self.lane_w()
    }
}

/// Theme colors used while rendering and painting, copied out so `cx`
/// stays free.
#[derive(Clone, Copy)]
struct Colors {
    fg: Hsla,
    muted: Hsla,
    border: Hsla,
    hover: Hsla,
    selected: Hsla,
    selected_border: Hsla,
    /// The partner of the selected scene in Both.
    partner: Hsla,
    warning: Hsla,
    shift: Hsla,
    bar: Hsla,
    bar_selected: Hsla,
    line: Hsla,
    background: Hsla,
}

impl Colors {
    fn new(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            fg: theme.foreground,
            muted: theme.muted_foreground,
            border: theme.border,
            hover: theme.list_hover,
            selected: theme.list_active,
            selected_border: theme.list_active_border,
            partner: theme.list_active.opacity(0.45),
            warning: theme.warning,
            shift: theme.info,
            bar: theme.muted_foreground.opacity(0.55),
            bar_selected: theme.list_active_border,
            line: theme.muted_foreground.opacity(0.45),
            background: theme.background,
        }
    }
}

// ---- The view ---------------------------------------------------------------

pub struct TimelineView {
    focus: FocusHandle,
    data: Rc<Data>,
    order: Order,
    lanes: Lanes,
    /// The selected event or scene, kept across orders and changes.
    selected: Option<TimeRef>,
    /// In Both, the column Up and Down move in.
    side: Side,
    scroll: UniformListScrollHandle,
}

impl EventEmitter<StoryEvent> for TimelineView {}

impl TimelineView {
    pub fn new(project: &Project, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let _ = window;
        let mut view = Self {
            focus: cx.focus_handle(),
            data: Rc::new(Data::build(project)),
            order: Order::default(),
            lanes: Lanes::default(),
            selected: None,
            side: Side::default(),
            scroll: UniformListScrollHandle::new(),
        };
        view.selected = view.first_selectable().and_then(|row| view.item_at(row));
        view
    }

    /// The project changed (a record, a scene, the bible, an external
    /// change): show it as it is now, keeping the selection if it still
    /// exists.
    pub fn project_changed(&mut self, project: &Project, cx: &mut Context<Self>) {
        let row = self.selected_row();
        self.data = Rc::new(Data::build(project));
        if self.selected_row().is_none() {
            // Gone: select what's at its place now.
            let rows = self.layout().selectable().collect::<Vec<_>>();
            let near = row.and_then(|row| rows.iter().copied().find(|&r| r >= row).or(rows.last().copied()));
            let item = near.or(rows.first().copied()).and_then(|row| self.item_at(row));
            self.set_selected(item, cx);
        }
        cx.notify();
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus.focus(window, cx);
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    /// The selected event or scene, for the inspector.
    pub fn selected(&self) -> Option<BinderRef> {
        let entry = self.data.find(self.selected.as_ref()?)?;
        Some(self.data.entries[entry].binder_ref())
    }

    pub fn order(&self) -> Order {
        self.order
    }

    pub fn lanes(&self) -> Lanes {
        self.lanes
    }

    /// Modes to remember between sessions (kept in UI state).
    pub fn view_state(&self) -> toml::Table {
        let mut state = toml::Table::new();
        state.insert("order".into(), self.order.key().into());
        state.insert("lanes".into(), self.lanes.key().into());
        state
    }

    /// Restore what [`Self::view_state`] saved; unknown or stale values
    /// are ignored.
    pub fn restore_view_state(&mut self, state: &toml::Table, cx: &mut Context<Self>) {
        let value = |key: &str| state.get(key).and_then(|v| v.as_str());
        if let Some(order) = value("order").and_then(Order::from_key) {
            self.order = order;
        }
        if let Some(lanes) = value("lanes").and_then(Lanes::from_key) {
            self.lanes = lanes;
        }
        // Restored as the view opens: start at the top of its order.
        self.selected = self.first_selectable().and_then(|row| self.item_at(row));
        cx.notify();
    }

    pub fn set_order(&mut self, order: Order, cx: &mut Context<Self>) {
        if self.order == order {
            return;
        }
        self.order = order;
        if self.selected_row().is_none() {
            // An event isn't in Both: select the scene that first depicts it.
            let reading =
                self.selected.as_ref().and_then(|item| self.data.find(item)).and_then(|e| self.data.entries[e].reading);
            let scene = (self.data.entries.iter())
                .find(|e| e.is_scene() && e.reading.is_some() && e.reading == reading)
                .map(|e| e.item.clone())
                .filter(|item| self.data.find(item).is_some_and(|e| self.layout().row_of(e, self.side).is_some()));
            let item = scene.or_else(|| self.first_selectable().and_then(|row| self.item_at(row)));
            self.set_selected(item, cx);
        }
        self.scroll_to_selection();
        cx.emit(StoryEvent::StateChanged);
        cx.notify();
    }

    pub fn set_lanes(&mut self, lanes: Lanes, cx: &mut Context<Self>) {
        if self.lanes != lanes {
            self.lanes = lanes;
            cx.emit(StoryEvent::StateChanged);
            cx.notify();
        }
    }

    // ---- Selection ------------------------------------------------------------

    fn layout(&self) -> &model::Layout {
        self.data.layout(self.order)
    }

    /// The row showing the selection.
    fn selected_row(&self) -> Option<usize> {
        let entry = self.data.find(self.selected.as_ref()?)?;
        self.layout().row_of(entry, self.side).or_else(|| {
            let other = if self.side == Side::Story { Side::Reading } else { Side::Story };
            self.layout().row_of(entry, other)
        })
    }

    fn selected_entry(&self) -> Option<usize> {
        self.data.find(self.selected.as_ref()?)
    }

    fn first_selectable(&self) -> Option<usize> {
        self.layout().selectable().next()
    }

    fn item_at(&self, row: usize) -> Option<TimeRef> {
        let entry = self.layout().entry_at(row, self.side)?;
        Some(self.data.entries[entry].item.clone())
    }

    fn set_selected(&mut self, item: Option<TimeRef>, cx: &mut Context<Self>) {
        if self.selected != item {
            self.selected = item;
            cx.emit(StoryEvent::Selected(self.selected()));
        }
    }

    /// Select what a row shows (on `side`, in Both) and keep it in sight.
    fn select_row(&mut self, row: usize, side: Side, cx: &mut Context<Self>) {
        self.side = side;
        if let Some(item) = self.item_at(row) {
            self.set_selected(Some(item), cx);
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    fn scroll_to_selection(&self) {
        if let Some(row) = self.selected_row() {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
    }

    /// Move the selection `by` selectable rows (clamped at the ends).
    fn move_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        let rows: Vec<usize> = self.layout().selectable().collect();
        if rows.is_empty() {
            return;
        }
        let target = match self.selected_row().and_then(|row| rows.iter().position(|&r| r == row)) {
            Some(at) => (at as isize + by).clamp(0, rows.len() as isize - 1) as usize,
            None if by < 0 => rows.len() - 1,
            None => 0,
        };
        self.select_row(rows[target], self.side, cx);
    }

    /// How many rows fit in the list.
    fn page(&self) -> isize {
        let height = self.scroll.0.borrow().base_handle.bounds().size.height;
        ((f32::from(height) / ROW_H).floor() as isize - 1).max(1)
    }

    fn open_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(item) = self.selected() {
            cx.emit(StoryEvent::Open(item));
        }
    }

    // ---- Actions --------------------------------------------------------------

    fn on_select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(1, cx);
    }

    fn on_select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-1, cx);
    }

    fn on_select_first(&mut self, _: &SelectFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(isize::MIN / 2, cx);
    }

    fn on_select_last(&mut self, _: &SelectLast, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(isize::MAX / 2, cx);
    }

    fn on_page_down(&mut self, _: &SelectPageDown, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(self.page(), cx);
    }

    fn on_page_up(&mut self, _: &SelectPageUp, _: &mut Window, cx: &mut Context<Self>) {
        self.move_selection(-self.page(), cx);
    }

    fn on_open_selected(&mut self, _: &OpenSelected, _: &mut Window, cx: &mut Context<Self>) {
        self.open_selected(cx);
    }

    fn on_cycle_order(&mut self, _: &CycleOrder, _: &mut Window, cx: &mut Context<Self>) {
        self.set_order(self.order.next(), cx);
    }

    fn on_cycle_lanes(&mut self, _: &CycleLanes, _: &mut Window, cx: &mut Context<Self>) {
        self.set_lanes(self.lanes.next(), cx);
    }

    fn on_story_column(&mut self, _: &SelectStoryColumn, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_side(Side::Story, cx);
    }

    fn on_reading_column(&mut self, _: &SelectReadingColumn, _: &mut Window, cx: &mut Context<Self>) {
        self.switch_side(Side::Reading, cx);
    }

    /// In Both, move in the other column, keeping the same scene selected.
    fn switch_side(&mut self, side: Side, cx: &mut Context<Self>) {
        if self.order == Order::Both && self.side != side {
            self.side = side;
            self.scroll_to_selection();
            cx.notify();
        }
    }

    /// A click on a row (on `side`): select it; a double click opens it.
    fn on_row_click(
        &mut self,
        row: usize,
        side: Side,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window, cx);
        self.select_row(row, side, cx);
        if event.click_count() >= 2 {
            self.open_selected(cx);
        }
    }
}

impl Focusable for TimelineView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

// ---- Rendering --------------------------------------------------------------

impl TimelineView {
    fn geometry(&self) -> Geometry {
        match self.order {
            Order::Both => Geometry { order: Order::Both, lanes: 0, slots: 0 },
            order => Geometry {
                order,
                lanes: self.data.lanes(self.lanes).len(),
                slots: if order == Order::Story { self.data.story.slots } else { 0 },
            },
        }
    }

    fn lane_colors(&self, cx: &App) -> Vec<Hsla> {
        let lanes = self.data.lanes(self.lanes);
        lanes.iter().map(|lane| thread_color(lane.color.as_deref(), lane.color_index, cx)).collect()
    }

    fn render_toolbar(&self, c: Colors, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let entries = &self.data.entries;
        let events = entries.iter().filter(|e| !e.is_scene()).count();
        let scenes = entries.len() - events;
        let undated = entries.iter().filter(|e| e.span.is_none() && e.unresolved.is_none()).count();
        let unresolved = entries.iter().filter(|e| e.unresolved.is_some()).count();
        let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let mut summary = vec![plural(events, "event", "events"), plural(scenes, "scene", "scenes")];
        if undated > 0 {
            summary.push(format!("{undated} undated"));
        }
        let order = self.order;
        let lanes = self.lanes;
        let order_chips = Order::ALL.map(|o| {
            chip(("timeline-order", o as usize), o.label(), o == order, true, c)
                .debug_selector(move || format!("timeline-order-{}", o.key()))
                .tooltip(crate::keys::tip(crate::keys::tooltip(o.tooltip(), &CycleOrder, cx)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.set_order(o, cx);
                }))
                .into_any_element()
        });
        let lane_chips = Lanes::ALL.map(|l| {
            chip(("timeline-lanes", l as usize), l.label(), l == lanes, order != Order::Both, c)
                .debug_selector(move || format!("timeline-lanes-{}", l.key()))
                .tooltip(crate::keys::tip(crate::keys::tooltip(l.tooltip(), &CycleLanes, cx)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.focus.focus(window, cx);
                    this.set_lanes(l, cx);
                }))
                .into_any_element()
        });
        h_flex()
            .flex_none()
            .h(px(36.))
            .px_3()
            .gap_3()
            .border_b_1()
            .border_color(c.border)
            .child(div().flex_none().text_sm().font_semibold().child("Timeline"))
            .child(segmented("Order", Kbd::binding_for_action(&CycleOrder, Some(CONTEXT), window), order_chips, c))
            .child(segmented("Lanes", Kbd::binding_for_action(&CycleLanes, Some(CONTEXT), window), lane_chips, c))
            .child(div().flex_1().min_w_4())
            .when(unresolved > 0, |this| {
                this.child(
                    h_flex()
                        .gap_1()
                        .text_xs()
                        .text_color(c.warning)
                        .child(Icon::new(IconName::TriangleAlert).xsmall())
                        .child(format!("{unresolved} unresolved")),
                )
            })
            .child(div().min_w_0().truncate().text_xs().text_color(c.muted).child(summary.join(" · ")))
            .into_any_element()
    }

    fn render_column_header(&self, g: Geometry, lane_colors: &[Hsla], c: Colors) -> AnyElement {
        let label = |text: &'static str| div().truncate().text_xs().font_medium().text_color(c.muted).child(text);
        let header = h_flex().flex_none().h(px(24.)).border_b_1().border_color(c.border);
        if g.order == Order::Both {
            return header
                .child(div().flex_1().pl(px(PAD_X)).child(label("STORY ORDER")))
                .child(div().w(px(GUTTER)))
                .child(div().flex_1().pl(px(PAD_X)).child(label("READING ORDER")))
                .into_any_element();
        }
        let lanes = self.data.lanes(self.lanes);
        header
            .pl(px(PAD_X))
            .pr(px(PAD_X))
            .child(div().flex_none().w(px(DATE_W)).child(label("DATE")))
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
                    .child(div().min_w_0().truncate().text_xs().font_medium().text_color(c.fg).child(lane.name.clone()))
            }))
            .child(div().flex_1().min_w_0().pl_1().child(label("EVENT OR SCENE")))
            .child(div().flex_none().w(px(PLACE_W)).pl_2().child(label("CHAPTER")))
            .into_any_element()
    }

    fn render_rows(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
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
                        let content = self.item_content(&data.entries[*entry], g, c);
                        item_row(ix, gap.as_deref(), content, selected, focused, c)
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
                            let content = self.pair_content(&data.entries[entry], side, c);
                            cell_box(("timeline-cell", ix * 2 + side as usize), state, focused, c)
                                .debug_selector(move || format!("timeline-cell-{ix}-{}", side as usize))
                                .child(content)
                                .on_click(cx.listener(move |this, event, window, cx| {
                                    this.on_row_click(ix, side, event, window, cx)
                                }))
                        };
                        let left = cell(*story, Side::Story, cx);
                        let right = cell(*reading, Side::Reading, cx);
                        v_flex()
                            .id(("timeline-row", ix))
                            .w_full()
                            .h(px(ROW_H))
                            .child(
                                h_flex()
                                    .h(px(STRIP))
                                    .child(gap_label(story_gap.as_deref(), c).flex_1())
                                    .child(div().w(px(GUTTER)))
                                    .child(gap_label(reading_gap.as_deref(), c).flex_1()),
                            )
                            .child(
                                h_flex()
                                    .h(px(CONTENT))
                                    .child(div().flex_1().min_w_0().h_full().px(px(MARGIN)).child(left))
                                    .child(div().flex_none().w(px(GUTTER)))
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
            .child(div().flex_none().w(px(DATE_W)).pr_2().child(date_cell(entry, c)))
            .child(div().flex_none().w(px(g.bars_w() + g.lanes_w())))
            .child(title_cell(entry, true, c).flex_1().pl_1())
            .child(place_cell(entry, c).w(px(PLACE_W)).pl_2())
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

    fn empty_message(&self) -> Option<&'static str> {
        if self.data.entries.is_empty() {
            return Some(
                "Nothing on the timeline yet. Give a scene a time (time: in its frontmatter) or add an event, \
                 and it shows here.",
            );
        }
        (self.order == Order::Both && self.layout().rows.is_empty())
            .then_some("No scenes yet: Both sets scenes in story order beside the same scenes in reading order.")
    }
}

impl Render for TimelineView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = Colors::new(cx);
        let g = self.geometry();
        let lane_colors = self.lane_colors(cx);
        let toolbar = self.render_toolbar(c, window, cx);
        let body = match self.empty_message() {
            Some(message) => div().p_4().text_sm().text_color(c.muted).child(message).into_any_element(),
            None => {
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
                    .child(header)
                    .child(div().relative().flex_1().min_h_0().child(list).vertical_scrollbar(&self.scroll))
                    .into_any_element()
            }
        };
        v_flex()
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
            .size_full()
            .bg(c.background)
            .text_color(c.fg)
            .child(toolbar)
            .child(div().flex_1().min_h_0().child(body))
    }
}

// ---- Pieces -----------------------------------------------------------------

/// A labelled group of chips, with the key that cycles through them.
fn segmented(label: &'static str, key: Option<Kbd>, chips: [AnyElement; 3], c: Colors) -> AnyElement {
    h_flex()
        .flex_none()
        .gap_1()
        .child(div().text_xs().text_color(c.muted).child(label))
        .child(h_flex().p(px(2.)).gap(px(2.)).rounded_md().border_1().border_color(c.border).children(chips))
        .children(key.map(|key| key.outline()))
        .into_any_element()
}

fn chip(id: impl Into<ElementId>, label: &'static str, active: bool, enabled: bool, c: Colors) -> Stateful<Div> {
    div()
        .id(id)
        .px_2()
        .h(px(20.))
        .flex()
        .items_center()
        .rounded_sm()
        .text_xs()
        .cursor_pointer()
        .text_color(if active && enabled { c.fg } else { c.muted })
        .when(active, |this| this.bg(c.selected).font_medium())
        .when(!active, |this| this.hover(|s| s.bg(c.hover)))
        .when(!enabled, |this| this.opacity(0.6))
        .child(label)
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
    gap: Option<&str>,
    content: AnyElement,
    selected: bool,
    focused: bool,
    c: Colors,
) -> Stateful<Div> {
    v_flex()
        .id(("timeline-row", ix))
        .debug_selector(move || format!("timeline-row-{ix}"))
        .w_full()
        .h(px(ROW_H))
        .child(gap_label(gap, c))
        .child(
            div()
                .h(px(CONTENT))
                .mx(px(MARGIN))
                .px(px(PAD_X - MARGIN - 1.))
                .rounded_sm()
                .border_1()
                .border_color(transparent_black())
                .cursor_pointer()
                .when(!selected, |this| this.hover(|s| s.bg(c.hover)))
                .when(selected, |this| this.bg(c.selected).when(focused, |this| this.border_color(c.selected_border)))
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

/// The gap from the row above: a short connector, then the words.
fn gap_label(gap: Option<&str>, c: Colors) -> Div {
    h_flex().h(px(STRIP)).min_w_0().pl(px(PAD_X + 6.)).when_some(gap, |this, gap| {
        this.child(div().flex_none().w(px(1.)).h_full().bg(c.border))
            .child(div().ml_2().min_w_0().truncate().text_xs().italic().text_color(c.muted).child(gap.to_owned()))
    })
}

/// The date as displayed; undated or unresolved, said so.
fn date_cell(entry: &Entry, c: Colors) -> AnyElement {
    match (&entry.date, &entry.unresolved) {
        (Some(date), _) => div()
            .id("date")
            .text_sm()
            .truncate()
            .child(date.clone())
            .when_some(entry.date_detail.clone(), |this, detail| {
                this.italic().tooltip(move |window, cx| Tooltip::new(detail.clone()).build(window, cx))
            })
            .into_any_element(),
        (None, Some(_)) => h_flex()
            .gap_1()
            .text_xs()
            .text_color(c.warning)
            .child(Icon::new(IconName::TriangleAlert).xsmall())
            .child("Unresolved")
            .into_any_element(),
        (None, None) => div().text_sm().text_color(c.muted).child("—").into_any_element(),
    }
}

/// Kind, title, whether it's told out of sequence (if `shift`), and
/// what's wrong with it.
fn title_cell(entry: &Entry, shift: bool, c: Colors) -> Div {
    let icon = if entry.is_scene() { IconName::FileText } else { IconName::Calendar };
    h_flex()
        .min_w_0()
        .gap_1p5()
        .child(Icon::new(icon).xsmall().text_color(c.muted).flex_none())
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_sm()
                .when(entry.is_scene(), |this| this.font_medium())
                .child(entry.title.clone()),
        )
        .when(shift, |this| this.child(shift_badge(entry, c)))
        .when(entry.stale, |this| {
            this.child(
                h_flex()
                    .flex_none()
                    .gap_0p5()
                    .px_1()
                    .rounded_sm()
                    .border_1()
                    .border_color(c.warning.opacity(0.6))
                    .text_xs()
                    .text_color(c.warning)
                    .child(Icon::new(IconName::CircleAlert).xsmall())
                    .child("stale"),
            )
        })
        .when_some(entry.unresolved.clone(), |this, why| {
            let tip = why.clone();
            this.child(
                div()
                    .id("why")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(c.warning)
                    .child(why)
                    .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)),
            )
        })
}

/// A scene's chapter and number (the chapter's title on hover).
fn place_cell(entry: &Entry, c: Colors) -> Stateful<Div> {
    let cell = div().id("place").flex_none().text_xs().text_color(c.muted).truncate();
    match (&entry.place, entry.is_scene()) {
        (Some(place), _) => {
            let full = format!("Chapter {} ({}), scene {}", place.chapter, place.chapter_title, place.scene);
            cell.child(place.short()).tooltip(move |window, cx| Tooltip::new(full.clone()).build(window, cx))
        }
        (None, true) => cell.child("unplaced"),
        (None, false) => cell,
    }
}

fn shift_badge(entry: &Entry, c: Colors) -> AnyElement {
    let Some(shift) = entry.shift else { return div().into_any_element() };
    let icon = match shift {
        Shift::Flashback => IconName::Undo2,
        Shift::FlashForward => IconName::Redo2,
    };
    h_flex()
        .flex_none()
        .gap_1()
        .px_1()
        .rounded_sm()
        .border_1()
        .border_color(c.shift.opacity(0.6))
        .text_xs()
        .text_color(c.shift)
        .child(Icon::new(icon).xsmall())
        .child(shift.label())
        .into_any_element()
}
